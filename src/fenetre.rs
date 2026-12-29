//! La 3D dans une seule fenêtre (Linux, X11).
//!
//! La puce mélange toujours tout l'écran. On lui donne donc le bureau en double : la même image pour
//! les deux yeux partout (donc plate), sauf dans la fenêtre choisie, où chaque œil reçoit sa moitié.
//! Autre usage, le bureau en couches : toutes les fenêtres restent plates, mais chacune a sa profondeur.
//! Une fenêtre transparente aux clics couvre l'écran et redessine les autres à chaque image.
use std::collections::HashMap;
use std::ffi::{c_int, c_uint, c_ulong, c_void, CStr, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use std::{mem, ptr, slice};

use x11_dl::{glx, xfixes, xlib, xrandr};

use crate::reglages::Veille;
use crate::texte;

pub type Erreur = Box<dyn std::error::Error + Send + Sync>;
type Resultat<T> = Result<T, Erreur>;

/// Nom de l'écran dans ses données d'identité (EDID).
const NOM_ECRAN: &[u8] = b"ZLFD27001M";

/// Numéro réservé au fond d'écran : aucune fenêtre ne porte le 0.
const FOND: c_ulong = 0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cadre {
    pub x: f32,
    pub y: f32,
    pub l: f32,
    pub h: f32,
}

impl Cadre {
    pub fn touche(&self, autre: &Cadre) -> bool {
        self.x < autre.x + autre.l && autre.x < self.x + self.l && self.y < autre.y + autre.h && autre.y < self.y + self.h
    }
    /// La moitié gauche (œil 0) ou droite (œil 1) d'une image côte à côte.
    pub fn moitie(&self, oeil: usize) -> Cadre {
        Cadre { x: self.x + oeil as f32 * self.l / 2.0, l: self.l / 2.0, ..*self }
    }
    /// Place vue par un œil quand l'objet est `recul` pixels derrière l'écran (devant si négatif).
    pub fn vu_par(&self, oeil: usize, recul: f32) -> Cadre {
        Cadre { x: self.x + if oeil == 0 { -recul } else { recul } / 2.0, ..*self }
    }
    /// Partie commune à deux cadres qui se touchent.
    pub fn commun(&self, autre: &Cadre) -> Cadre {
        let (x, y) = (self.x.max(autre.x), self.y.max(autre.y));
        let (droite, bas) = ((self.x + self.l).min(autre.x + autre.l), (self.y + self.h).min(autre.y + autre.h));
        Cadre { x, y, l: droite - x, h: bas - y }
    }
    fn elargi(&self, marge: f32) -> Cadre {
        Cadre { x: self.x - marge, l: self.l + 2.0 * marge, ..*self }
    }
}

/// Ce qu'on met en relief.
#[derive(Debug, Clone, Copy)]
pub enum Relief {
    /// L'intérieur d'une seule fenêtre, qui montre une image côte à côte (sans numéro : la fenêtre active).
    Fenetre(Option<c_ulong>),
    /// Tout le bureau, chaque fenêtre à sa profondeur. 1 = force normale.
    Couches(f32),
}

/// Écart entre les deux yeux, en pixels de l'écran 4K. 38 pixels font 0,5° à 65 cm : confortable.
const RECUL_DEVANT: f32 = -14.0;
const RECUL_PAR_COUCHE: f32 = 16.0;
const RECUL_FOND: f32 = 38.0;
/// Durée du glissement quand une fenêtre change de couche, en secondes.
const GLISSEMENT: f32 = 0.12;

/// Recul de la fenêtre de rang `rang` (0 = tout devant). Elle reste toujours devant le fond d'écran.
pub fn recul(rang: usize) -> f32 {
    (RECUL_DEVANT + RECUL_PAR_COUCHE * rang as f32).min(RECUL_FOND - 8.0)
}

// Quelques fonctions absentes de x11-dl, prises dans les bibliothèques du système.
type NommerPixmap = unsafe extern "C" fn(*mut xlib::Display, c_ulong) -> c_ulong;
type LierImage = unsafe extern "C" fn(*mut xlib::Display, c_ulong, c_int, *const c_int);
type LibererImage = unsafe extern "C" fn(*mut xlib::Display, c_ulong, c_int);
type Intervalle = unsafe extern "C" fn(*mut xlib::Display, c_ulong, c_int);

const GLX_BIND_TO_TEXTURE_RGB: c_int = 0x20D0;
const GLX_BIND_TO_TEXTURE_RGBA: c_int = 0x20D1;
const GLX_BIND_TO_TEXTURE_TARGETS: c_int = 0x20D3;
const GLX_Y_INVERTED: c_int = 0x20D4;
const GLX_TEXTURE_FORMAT: c_int = 0x20D5;
const GLX_TEXTURE_TARGET: c_int = 0x20D6;
const GLX_TEXTURE_FORMAT_RGB: c_int = 0x20D9;
const GLX_TEXTURE_FORMAT_RGBA: c_int = 0x20DA;
const GLX_TEXTURE_2D_BIT: c_int = 0x2;
const GLX_TEXTURE_2D: c_int = 0x20DC;
const GLX_FRONT_LEFT: c_int = 0x20DE;

const GL_TEXTURE_2D: c_uint = 0x0DE1;
const GL_BLEND: c_uint = 0x0BE2;
const GL_QUADS: c_uint = 7;
const GL_BGRA: c_uint = 0x80E1;

macro_rules! gl {
    ($($nom:ident($($t:ty),*);)*) => {
        #[allow(non_snake_case)]
        struct Gl { $($nom: unsafe extern "system" fn($($t),*),)* }
        impl Gl {
            unsafe fn charger(g: &glx::Glx) -> Resultat<Self> {
                Ok(Self { $($nom: {
                    let nom = CString::new(stringify!($nom))?;
                    let f = (g.glXGetProcAddressARB)(nom.as_ptr().cast()).ok_or(concat!("OpenGL sans ", stringify!($nom)))?;
                    mem::transmute::<unsafe extern "C" fn(), unsafe extern "system" fn($($t),*)>(f)
                },)* })
            }
        }
    };
}
gl! {
    glViewport(c_int, c_int, c_int, c_int);
    glClearColor(f32, f32, f32, f32);
    glClear(c_uint);
    glEnable(c_uint);
    glDisable(c_uint);
    glBlendFunc(c_uint, c_uint);
    glLoadIdentity();
    glOrtho(f64, f64, f64, f64, f64, f64);
    glGenTextures(c_int, *mut c_uint);
    glDeleteTextures(c_int, *const c_uint);
    glBindTexture(c_uint, c_uint);
    glTexParameteri(c_uint, c_uint, c_int);
    glTexImage2D(c_uint, c_int, c_int, c_int, c_int, c_int, c_uint, c_uint, *const c_void);
    glBegin(c_uint);
    glEnd();
    glTexCoord2f(f32, f32);
    glVertex2f(f32, f32);
}

/// Une fenêtre peut disparaître entre deux questions : ce n'est pas une panne.
unsafe extern "C" fn ignorer(_: *mut xlib::Display, _: *mut xlib::XErrorEvent) -> c_int {
    0
}

struct Image {
    /// L'image tenue par le bureau, puis notre copie : NVIDIA ne lie une image qu'une fois.
    pixmap: c_ulong,
    copie: c_ulong,
    gc: xlib::GC,
    glx: c_ulong,
    texture: c_uint,
    inversee: bool,
    alpha: bool,
    taille: (c_int, c_int),
}

struct Curseur {
    texture: c_uint,
    serie: c_ulong,
    cadre: Cadre,
}

pub struct Bureau {
    x: xlib::Xlib,
    g: glx::Glx,
    f: xfixes::Xlib,
    gl: Gl,
    nommer: NommerPixmap,
    lier: LierImage,
    liberer: LibererImage,
    d: *mut xlib::Display,
    racine: c_ulong,
    ecran: Cadre,
    /// Fenêtre mise en relief, ou rien pour le bureau en couches.
    cible: Option<c_ulong>,
    force: f32,
    veille: Veille,
    reculs: HashMap<c_ulong, f32>,
    avant: Instant,
    voile: c_ulong,
    dessin: c_ulong,
    images: HashMap<c_ulong, Image>,
    fond: c_ulong,
    curseur: Curseur,
    curseur_cache: bool,
}

unsafe fn symbole(biblio: &CStr, nom: &CStr) -> Resultat<*mut c_void> {
    let b = libc::dlopen(biblio.as_ptr(), libc::RTLD_NOW);
    let s = if b.is_null() { ptr::null_mut() } else { libc::dlsym(b, nom.as_ptr()) };
    if s.is_null() {
        return Err(format!("{} introuvable dans {}", nom.to_string_lossy(), biblio.to_string_lossy()).into());
    }
    Ok(s)
}

/// Lit une propriété faite d'identifiants de fenêtres.
unsafe fn propriete(x: &xlib::Xlib, d: *mut xlib::Display, w: c_ulong, nom: &CStr) -> Vec<c_ulong> {
    let (mut genre, mut format, mut n, mut reste, mut p) = (0, 0, 0, 0, ptr::null_mut());
    let atome = (x.XInternAtom)(d, nom.as_ptr(), 0);
    (x.XGetWindowProperty)(d, w, atome, 0, 4096, 0, 0, &mut genre, &mut format, &mut n, &mut reste, &mut p);
    if p.is_null() {
        return vec![];
    }
    let v = if format == 32 { slice::from_raw_parts(p as *const c_ulong, n as usize).to_vec() } else { vec![] };
    (x.XFree)(p.cast());
    v
}

/// Place du ZIMO sur le bureau, reconnu à son nom.
unsafe fn trouver_ecran(x: &xlib::Xlib, d: *mut xlib::Display, racine: c_ulong) -> Resultat<Cadre> {
    let r = xrandr::Xrandr::open()?;
    let res = (r.XRRGetScreenResourcesCurrent)(d, racine);
    let edid = (x.XInternAtom)(d, c"EDID".as_ptr(), 0);
    let mut trouve = None;
    for &sortie in slice::from_raw_parts((*res).outputs, (*res).noutput as usize) {
        let (mut genre, mut format, mut n, mut reste, mut p) = (0, 0, 0, 0, ptr::null_mut());
        (r.XRRGetOutputProperty)(d, sortie, edid, 0, 128, 0, 0, 0, &mut genre, &mut format, &mut n, &mut reste, &mut p);
        if p.is_null() {
            continue;
        }
        let zimo = slice::from_raw_parts(p, n as usize).windows(NOM_ECRAN.len()).any(|m| m == NOM_ECRAN);
        (x.XFree)(p.cast());
        let info = (r.XRRGetOutputInfo)(d, res, sortie);
        if zimo && (*info).crtc != 0 {
            let c = (r.XRRGetCrtcInfo)(d, res, (*info).crtc);
            trouve = Some(Cadre { x: (*c).x as f32, y: (*c).y as f32, l: (*c).width as f32, h: (*c).height as f32 });
            (r.XRRFreeCrtcInfo)(c);
        }
        (r.XRRFreeOutputInfo)(info);
    }
    (r.XRRFreeScreenResources)(res);
    trouve.ok_or_else(|| "écran ZIMO introuvable sur le bureau (câble vidéo ?)".into())
}

impl Bureau {
    /// Prépare le voile sans l'afficher.
    pub fn ouvrir(relief: Relief) -> Resultat<Self> {
        unsafe {
            let (x, g, f) = (xlib::Xlib::open()?, glx::Glx::open()?, xfixes::Xlib::open()?);
            let d = (x.XOpenDisplay)(ptr::null());
            if d.is_null() {
                return Err("pas de bureau X11 (sous Wayland, la 3D en fenêtre n'existe pas encore)".into());
            }
            (x.XSetErrorHandler)(Some(ignorer));
            let numero = (x.XDefaultScreen)(d);
            let racine = (x.XRootWindow)(d, numero);
            let extensions = CStr::from_ptr((g.glXQueryExtensionsString)(d, numero)).to_string_lossy();
            if !extensions.contains("GLX_EXT_texture_from_pixmap") {
                return Err("la carte graphique ne sait pas lire l'image des fenêtres".into());
            }
            let ecran = trouver_ecran(&x, d, racine)?;
            let active = || propriete(&x, d, racine, c"_NET_ACTIVE_WINDOW").first().copied().filter(|w| *w != 0);
            let (cible, force) = match relief {
                Relief::Fenetre(w) => (Some(w.or_else(active).ok_or("aucune fenêtre active")?), 0.0),
                Relief::Couches(force) => (None, force),
            };

            let voulu = [
                glx::GLX_DRAWABLE_TYPE, glx::GLX_WINDOW_BIT, glx::GLX_DOUBLEBUFFER, 1,
                glx::GLX_RED_SIZE, 8, glx::GLX_GREEN_SIZE, 8, glx::GLX_BLUE_SIZE, 8, 0,
            ];
            let mut n = 0;
            let configs = (g.glXChooseFBConfig)(d, numero, voulu.as_ptr(), &mut n);
            if configs.is_null() || n == 0 {
                return Err("OpenGL indisponible".into());
            }
            let config = *configs;
            let visuel = (g.glXGetVisualFromFBConfig)(d, config);
            let mut a: xlib::XSetWindowAttributes = mem::zeroed();
            a.override_redirect = 1;
            a.colormap = (x.XCreateColormap)(d, racine, (*visuel).visual, xlib::AllocNone);
            let voile = (x.XCreateWindow)(
                d, racine, ecran.x as c_int, ecran.y as c_int, ecran.l as c_uint, ecran.h as c_uint, 0,
                (*visuel).depth, xlib::InputOutput as c_uint, (*visuel).visual,
                xlib::CWOverrideRedirect | xlib::CWColormap | xlib::CWBorderPixel, &mut a,
            );
            (x.XStoreName)(d, voile, c"ZIMO 3D".as_ptr());
            // Zone sensible vide : souris et clavier vont aux vraies fenêtres.
            let vide = (f.XFixesCreateRegion)(d, ptr::null_mut(), 0);
            (f.XFixesSetWindowShapeRegion)(d, voile, 2, 0, 0, vide);
            (f.XFixesDestroyRegion)(d, vide);

            let contexte = (g.glXCreateNewContext)(d, config, glx::GLX_RGBA_TYPE, ptr::null_mut(), 1);
            let dessin = (g.glXCreateWindow)(d, config, voile, ptr::null());
            if (g.glXMakeContextCurrent)(d, dessin, dessin, contexte) == 0 {
                return Err("OpenGL refuse de dessiner sur le ZIMO".into());
            }
            let glx_fn = |nom: &CStr| (g.glXGetProcAddressARB)(nom.as_ptr().cast()).ok_or("fonction GLX absente");
            let lier = mem::transmute::<unsafe extern "C" fn(), LierImage>(glx_fn(c"glXBindTexImageEXT")?);
            let liberer = mem::transmute::<unsafe extern "C" fn(), LibererImage>(glx_fn(c"glXReleaseTexImageEXT")?);
            let intervalle = mem::transmute::<unsafe extern "C" fn(), Intervalle>(glx_fn(c"glXSwapIntervalEXT")?);
            intervalle(d, dessin, 1);
            let nommer = mem::transmute::<*mut c_void, NommerPixmap>(symbole(
                c"libXcomposite.so.1",
                c"XCompositeNameWindowPixmap",
            )?);
            let gl = Gl::charger(&g)?;
            // Pour savoir quand une fenêtre change de taille, s'ouvre ou se ferme.
            (x.XSelectInput)(d, racine, xlib::SubstructureNotifyMask);
            let curseur = Curseur { texture: 0, serie: 0, cadre: Cadre { x: 0., y: 0., l: 0., h: 0. } };
            let bureau = Self {
                x, g, f, gl, nommer, lier, liberer, d, racine, ecran, cible, force, voile, dessin,
                veille: Veille::new(), reculs: HashMap::new(), avant: Instant::now(),
                images: HashMap::new(), fond: 0, curseur, curseur_cache: false,
            };
            if let Some(w) = cible {
                let place = bureau.place(w).ok_or("la fenêtre choisie n'existe pas ou est réduite")?;
                if !place.touche(&ecran) {
                    return Err("mets d'abord la fenêtre sur l'écran ZIMO, puis recommence".into());
                }
            }
            Ok(bureau)
        }
    }

    /// Place d'une fenêtre visible, sur le bureau.
    unsafe fn place(&self, w: c_ulong) -> Option<Cadre> {
        let mut a: xlib::XWindowAttributes = mem::zeroed();
        if (self.x.XGetWindowAttributes)(self.d, w, &mut a) == 0 || a.map_state != xlib::IsViewable {
            return None;
        }
        let (mut x, mut y, mut enfant) = (0, 0, 0);
        (self.x.XTranslateCoordinates)(self.d, w, self.racine, 0, 0, &mut x, &mut y, &mut enfant);
        Some(Cadre { x: x as f32, y: y as f32, l: a.width as f32, h: a.height as f32 })
    }

    /// Affiche le voile et le redessine jusqu'à `fin`, ou jusqu'à la fermeture de la fenêtre choisie.
    pub fn dessiner(&mut self, fin: &AtomicBool) -> Resultat<u64> {
        let mut nombre = 0;
        unsafe {
            (self.x.XMapRaised)(self.d, self.voile);
            while !fin.load(Ordering::Relaxed) {
                self.suivre_changements();
                if let (None, Some(r)) = (self.cible, self.veille.nouveaux()) {
                    self.force = r.relief as f32 / 100.0;
                    texte::ajuster(r.texte / 100.0);
                }
                let cible = match self.cible {
                    Some(w) => match self.place(w) {
                        Some(place) => Some((self.mere(w), place)),
                        None => break,
                    },
                    None => None,
                };
                self.image(cible);
                nombre += 1;
            }
            self.montrer_curseur(true);
            (self.x.XUnmapWindow)(self.d, self.voile);
            (self.x.XSync)(self.d, 0);
        }
        Ok(nombre)
    }

    unsafe fn suivre_changements(&mut self) {
        while (self.x.XPending)(self.d) > 0 {
            let mut e: xlib::XEvent = mem::zeroed();
            (self.x.XNextEvent)(self.d, &mut e);
            let perdue = match e.get_type() {
                xlib::MapNotify => e.map.window,
                xlib::UnmapNotify => e.unmap.window,
                xlib::DestroyNotify => e.destroy_window.window,
                xlib::ConfigureNotify => {
                    let c = e.configure;
                    match self.images.get(&c.window) {
                        Some(i) if i.taille != (c.width + 2 * c.border_width, c.height + 2 * c.border_width) => c.window,
                        _ => continue,
                    }
                }
                _ => continue,
            };
            self.oublier(perdue);
        }
    }

    unsafe fn oublier(&mut self, w: c_ulong) {
        if let Some(i) = self.images.remove(&w) {
            (self.g.glXDestroyPixmap)(self.d, i.glx);
            (self.x.XFreeGC)(self.d, i.gc);
            (self.x.XFreePixmap)(self.d, i.copie);
            if i.pixmap != 0 {
                (self.x.XFreePixmap)(self.d, i.pixmap);
            }
            (self.gl.glDeleteTextures)(1, &i.texture);
        }
    }

    unsafe fn texture(&self) -> c_uint {
        let mut t = 0;
        (self.gl.glGenTextures)(1, &mut t);
        (self.gl.glBindTexture)(GL_TEXTURE_2D, t);
        // Lissage, et bords sans répétition.
        for (nom, valeur) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] {
            (self.gl.glTexParameteri)(GL_TEXTURE_2D, nom, valeur);
        }
        t
    }

    /// `pixmap` : l'image à lire, qui devient la nôtre à libérer (0 si on n'en a pas besoin ensuite).
    unsafe fn preparer(&self, pixmap: c_ulong, taille: (c_int, c_int), profondeur: c_int) -> Option<Image> {
        let alpha = profondeur == 32;
        let voulu = [
            glx::GLX_DRAWABLE_TYPE, glx::GLX_PIXMAP_BIT,
            if alpha { GLX_BIND_TO_TEXTURE_RGBA } else { GLX_BIND_TO_TEXTURE_RGB }, 1,
            GLX_BIND_TO_TEXTURE_TARGETS, GLX_TEXTURE_2D_BIT, 0,
        ];
        let mut n = 0;
        let configs = (self.g.glXChooseFBConfig)(self.d, (self.x.XDefaultScreen)(self.d), voulu.as_ptr(), &mut n);
        if configs.is_null() {
            return None;
        }
        let mut config = None;
        for &c in slice::from_raw_parts(configs, n as usize) {
            let v = (self.g.glXGetVisualFromFBConfig)(self.d, c);
            if !v.is_null() {
                let bon = (*v).depth == profondeur;
                (self.x.XFree)(v.cast());
                if bon {
                    config = Some(c);
                    break;
                }
            }
        }
        (self.x.XFree)(configs.cast());
        let config = config?;
        let mut inversee = 0;
        (self.g.glXGetFBConfigAttrib)(self.d, config, GLX_Y_INVERTED, &mut inversee);
        let format = if alpha { GLX_TEXTURE_FORMAT_RGBA } else { GLX_TEXTURE_FORMAT_RGB };
        let attributs = [GLX_TEXTURE_TARGET, GLX_TEXTURE_2D, GLX_TEXTURE_FORMAT, format, 0];
        let copie = (self.x.XCreatePixmap)(self.d, self.racine, taille.0 as c_uint, taille.1 as c_uint, profondeur as c_uint);
        let gc = (self.x.XCreateGC)(self.d, copie, 0, ptr::null_mut());
        // Sans cela, chaque copie enverrait un message de confirmation.
        (self.x.XSetGraphicsExposures)(self.d, gc, 0);
        let glx = (self.g.glXCreatePixmap)(self.d, config, copie, attributs.as_ptr());
        Some(Image { pixmap, copie, gc, glx, texture: self.texture(), inversee: inversee != 0, alpha, taille })
    }

    /// Fond d'écran, que le bureau dessine à part : copié une fois, puis seulement s'il change.
    unsafe fn fond(&mut self) -> Option<Cadre> {
        let source = propriete(&self.x, self.d, self.racine, c"_XROOTPMAP_ID").first().copied().unwrap_or(0);
        if source != self.fond {
            self.oublier(FOND);
            self.fond = source;
            let (mut r, mut x, mut y, mut l, mut h, mut bord, mut prof) = (0, 0, 0, 0, 0, 0, 0);
            if source == 0 || (self.x.XGetGeometry)(self.d, source, &mut r, &mut x, &mut y, &mut l, &mut h, &mut bord, &mut prof) == 0 {
                return None;
            }
            let i = self.preparer(0, (l as c_int, h as c_int), prof as c_int)?;
            (self.x.XCopyArea)(self.d, source, i.copie, i.gc, 0, 0, l, h, 0, 0);
            self.images.insert(FOND, i);
        }
        let (l, h) = self.images.get(&FOND)?.taille;
        Some(Cadre { x: 0.0, y: 0.0, l: l as f32, h: h as f32 })
    }

    /// Fenêtres des programmes : partie visible (barre de titre comprise), et vrai si ce n'est pas le bureau.
    unsafe fn programmes(&self) -> HashMap<c_ulong, (Cadre, bool)> {
        let bureau = (self.x.XInternAtom)(self.d, c"_NET_WM_WINDOW_TYPE_DESKTOP".as_ptr(), 0);
        let mut v = HashMap::new();
        for w in propriete(&self.x, self.d, self.racine, c"_NET_CLIENT_LIST_STACKING") {
            let Some(p) = self.place(w) else { continue };
            // Gauche, droite, haut, bas. Le reste du cadre est une bordure invisible, noire dans l'image.
            let bords = propriete(&self.x, self.d, w, c"_NET_FRAME_EXTENTS");
            let [g, d, h, b] = <[c_ulong; 4]>::try_from(bords).unwrap_or_default().map(|x| x as f32);
            let visible = Cadre { x: p.x - g, y: p.y - h, l: p.l + g + d, h: p.h + h + b };
            let ordinaire = !propriete(&self.x, self.d, w, c"_NET_WM_WINDOW_TYPE").contains(&bureau);
            v.insert(self.mere(w), (visible, ordinaire));
        }
        v
    }

    /// Recul voulu pour chaque fenêtre, de la plus basse à la plus haute.
    fn reculs_voulus(&self, visibles: &[(c_ulong, Cadre)], programmes: &HashMap<c_ulong, (Cadre, bool)>) -> Vec<f32> {
        if self.cible.is_some() {
            return vec![0.0; visibles.len()];
        }
        let ordinaire = |w: &c_ulong| programmes.get(w).map(|p| p.1);
        let mut rang = visibles.iter().filter(|(w, _)| ordinaire(w) == Some(true)).count();
        let mut dernier = RECUL_FOND;
        let mut voulus = vec![];
        for (w, _) in visibles {
            match ordinaire(w) {
                Some(true) => {
                    rang -= 1;
                    dernier = recul(rang);
                }
                Some(false) => dernier = RECUL_FOND,
                // Menu ou bulle d'aide : à la profondeur de la fenêtre juste en dessous.
                None => {}
            }
            voulus.push(dernier * self.force);
        }
        voulus
    }

    /// Rapproche doucement chaque fenêtre de sa profondeur voulue.
    fn glisser(&mut self, visibles: &[(c_ulong, Cadre)], voulus: &[f32]) {
        let part = 1.0 - (-self.avant.elapsed().as_secs_f32() / GLISSEMENT).exp();
        self.avant = Instant::now();
        let anciens = mem::take(&mut self.reculs);
        for ((w, _), voulu) in visibles.iter().zip(voulus) {
            let a = anciens.get(w).copied().unwrap_or(*voulu);
            self.reculs.insert(*w, a + part * (voulu - a));
        }
    }

    /// `cible` : la fenêtre mise en relief (avec son cadre) et la place de son contenu.
    unsafe fn image(&mut self, cible: Option<(c_ulong, Cadre)>) {
        let (mut r, mut parent, mut enfants, mut n) = (0, 0, ptr::null_mut(), 0);
        (self.x.XQueryTree)(self.d, self.racine, &mut r, &mut parent, &mut enfants, &mut n);
        let fenetres = if enfants.is_null() { vec![] } else { slice::from_raw_parts(enfants, n as usize).to_vec() };
        if !enfants.is_null() {
            (self.x.XFree)(enfants.cast());
        }
        if fenetres.last() != Some(&self.voile) {
            (self.x.XRaiseWindow)(self.d, self.voile);
        }

        (self.gl.glClearColor)(0.0, 0.0, 0.0, 1.0);
        (self.gl.glClear)(0x4000);
        (self.gl.glEnable)(GL_TEXTURE_2D);
        // Les fenêtres donnent des couleurs déjà multipliées par leur transparence.
        (self.gl.glBlendFunc)(1, 0x0303);
        let mut visibles = vec![];
        visibles.extend(self.fond().map(|place| (FOND, place)));
        for w in fenetres {
            if w == self.voile {
                continue;
            }
            let mut a: xlib::XWindowAttributes = mem::zeroed();
            if (self.x.XGetWindowAttributes)(self.d, w, &mut a) == 0
                || a.map_state != xlib::IsViewable
                || a.class != xlib::InputOutput
            {
                continue;
            }
            let bord = 2 * a.border_width;
            let place = Cadre { x: a.x as f32, y: a.y as f32, l: (a.width + bord) as f32, h: (a.height + bord) as f32 };
            if !place.touche(&self.ecran) {
                continue;
            }
            if !self.images.contains_key(&w) {
                let pixmap = (self.nommer)(self.d, w);
                let Some(i) = self.preparer(pixmap, (a.width + bord, a.height + bord), a.depth) else {
                    (self.x.XFreePixmap)(self.d, pixmap);
                    continue;
                };
                self.images.insert(w, i);
            }
            let i = &self.images[&w];
            (self.x.XCopyArea)(self.d, i.pixmap, i.copie, i.gc, 0, 0, i.taille.0 as c_uint, i.taille.1 as c_uint, 0, 0);
            visibles.push((w, place));
        }
        // Attend la fin des copies avant de les lire.
        (self.g.glXWaitX)();
        let programmes = self.programmes();
        // Une fenêtre de l'écran voisin peut déborder ici par sa seule bordure invisible : elle ne compte pas.
        visibles.retain(|(w, _)| programmes.get(w).is_none_or(|p| p.0.touche(&self.ecran)));
        let voulus = self.reculs_voulus(&visibles, &programmes);
        self.glisser(&visibles, &voulus);
        for &(w, place) in &visibles {
            let i = &self.images[&w];
            let recul = self.reculs[&w];
            // Le fond est un peu élargi : sinon, un bord noir apparaîtrait d'un côté.
            let (source, ou) = if w == FOND {
                (self.ecran, self.ecran.elargi(recul.abs() / 2.0))
            } else {
                let vue = programmes.get(&w).map(|p| p.0).filter(|v| v.touche(&place)).map_or(place, |v| v.commun(&place));
                (vue, vue)
            };
            (self.gl.glBindTexture)(GL_TEXTURE_2D, i.texture);
            (self.lier)(self.d, i.glx, GLX_FRONT_LEFT, ptr::null());
            if i.alpha {
                (self.gl.glEnable)(GL_BLEND);
            } else {
                (self.gl.glDisable)(GL_BLEND);
            }
            for oeil in 0..2 {
                self.quad(oeil, ou.vu_par(oeil, recul), source, place, i.inversee);
                if let Some((_, dedans)) = cible.filter(|c| c.0 == w) {
                    self.quad(oeil, dedans, dedans.moitie(oeil), place, i.inversee);
                }
            }
            (self.liberer)(self.d, i.glx, GLX_FRONT_LEFT);
        }
        self.dessiner_curseur(&visibles);
        (self.g.glXSwapBuffers)(self.d, self.dessin);
    }

    /// Fenêtre posée directement sur le bureau (avec sa barre de titre) qui contient `w`.
    unsafe fn mere(&self, mut w: c_ulong) -> c_ulong {
        loop {
            let (mut r, mut parent, mut enfants, mut n) = (0, 0, ptr::null_mut(), 0);
            if (self.x.XQueryTree)(self.d, w, &mut r, &mut parent, &mut enfants, &mut n) == 0 {
                return 0;
            }
            if !enfants.is_null() {
                (self.x.XFree)(enfants.cast());
            }
            if parent == self.racine || parent == 0 {
                return w;
            }
            w = parent;
        }
    }

    /// Dessine sur `ou` la partie `source` d'une image qui couvre `tout` (places sur le bureau).
    unsafe fn quad(&self, oeil: usize, ou: Cadre, source: Cadre, tout: Cadre, inversee: bool) {
        let (e, gl) = (&self.ecran, &self.gl);
        let demi = e.l as c_int / 2;
        (gl.glViewport)(oeil as c_int * demi, 0, demi, e.h as c_int);
        (gl.glLoadIdentity)();
        (gl.glOrtho)(e.x as f64, (e.x + e.l) as f64, (e.y + e.h) as f64, e.y as f64, -1.0, 1.0);
        let u = |x: f32| (x - tout.x) / tout.l;
        let v = |y: f32| if inversee { (y - tout.y) / tout.h } else { 1.0 - (y - tout.y) / tout.h };
        (gl.glBegin)(GL_QUADS);
        for (cx, cy) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            (gl.glTexCoord2f)(u(source.x + cx * source.l), v(source.y + cy * source.h));
            (gl.glVertex2f)(ou.x + cx * ou.l, ou.y + cy * ou.h);
        }
        (gl.glEnd)();
    }

    unsafe fn montrer_curseur(&mut self, visible: bool) {
        if visible == self.curseur_cache {
            let f = if visible { self.f.XFixesShowCursor } else { self.f.XFixesHideCursor };
            f(self.d, self.racine);
            self.curseur_cache = !visible;
        }
    }

    /// Le vrai curseur ne serait vu que par un œil : on le cache et on en dessine un par œil.
    unsafe fn dessiner_curseur(&mut self, visibles: &[(c_ulong, Cadre)]) {
        let c = (self.f.XFixesGetCursorImage)(self.d);
        if c.is_null() {
            return;
        }
        let (x, y) = ((*c).x as f32, (*c).y as f32);
        let ici = self.ecran.touche(&Cadre { x, y, l: 1.0, h: 1.0 });
        self.montrer_curseur(!ici);
        if ici {
            let (l, h) = ((*c).width as c_int, (*c).height as c_int);
            if self.curseur.serie != (*c).cursor_serial || self.curseur.texture == 0 {
                if self.curseur.texture == 0 {
                    self.curseur.texture = self.texture();
                }
                // X donne chaque point dans un entier long, dont seuls 32 bits servent.
                let points: Vec<u32> =
                    slice::from_raw_parts((*c).pixels as *const c_ulong, (l * h) as usize).iter().map(|p| *p as u32).collect();
                (self.gl.glBindTexture)(GL_TEXTURE_2D, self.curseur.texture);
                (self.gl.glTexImage2D)(GL_TEXTURE_2D, 0, 0x8058, l, h, 0, GL_BGRA, 0x1401, points.as_ptr().cast());
                self.curseur.serie = (*c).cursor_serial;
            }
            let (px, py) = ((*c).xhot as f32, (*c).yhot as f32);
            self.curseur.cadre = Cadre { x: x - px, y: y - py, l: l as f32, h: h as f32 };
            (self.gl.glBindTexture)(GL_TEXTURE_2D, self.curseur.texture);
            (self.gl.glEnable)(GL_BLEND);
            // À la profondeur de ce qu'il survole : sinon, on viserait à côté.
            let point = Cadre { x, y, l: 1.0, h: 1.0 };
            let dessous = visibles.iter().rev().find(|(_, place)| place.touche(&point));
            let recul = dessous.and_then(|(w, _)| self.reculs.get(w)).copied().unwrap_or(0.0);
            for oeil in 0..2 {
                let k = self.curseur.cadre;
                self.quad(oeil, k.vu_par(oeil, recul), k, k, true);
            }
        }
        (self.x.XFree)(c.cast());
    }
}
