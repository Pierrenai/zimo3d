//! Caméra double de l'écran, lue par ffmpeg (dshow sous Windows, v4l2 sous Linux).
//! Rien n'est enregistré : seule la dernière image est gardée en mémoire.
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Deux vues de 640x400 côte à côte, en gris.
pub const LARGEUR: usize = 1280;
pub const HAUTEUR: usize = 400;

/// Trouve la caméra des yeux dans `/sys/class/video4linux`.
pub fn chercher_video(racine: &Path) -> Option<String> {
    let lire = |dossier: &Path, fichier| fs::read_to_string(dossier.join(fichier)).unwrap_or_default();
    fs::read_dir(racine)
        .ok()?
        .flatten()
        // Une caméra a plusieurs nœuds ; seul le premier (index 0) donne des images.
        .find(|e| lire(&e.path(), "name").starts_with("ZLFD") && lire(&e.path(), "index").trim() == "0")
        .map(|e| format!("/dev/{}", e.file_name().to_string_lossy()))
}

#[derive(Default)]
struct Derniere {
    image: Vec<u8>,
    instant: Option<Instant>,
    numero: u64,
    fini: bool,
}

pub struct Camera {
    ffmpeg: Child,
    partage: Arc<(Mutex<Derniere>, Condvar)>,
    lue: u64,
}

impl Camera {
    pub fn ouvrir(nom: &str) -> io::Result<Self> {
        let (format, entree) = if cfg!(windows) { ("dshow", format!("video={nom}")) } else { ("v4l2", nom.into()) };
        let codec = if cfg!(windows) { ["-vcodec", "mjpeg"] } else { ["-input_format", "mjpeg"] };
        let mut ffmpeg = Command::new("ffmpeg")
            .args(["-v", "error", "-fflags", "nobuffer", "-flags", "low_delay", "-threads", "1", "-f", format])
            .args(codec)
            .args(["-video_size", "1280x400", "-framerate", "120", "-i", &entree])
            // Images numérotées une à une : sinon ffmpeg se plaint quand deux arrivent presque ensemble.
            .args(["-vf", "settb=1/120,setpts=N"])
            .args(["-fps_mode", "passthrough", "-pix_fmt", "gray", "-f", "rawvideo", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| io::Error::new(e.kind(), format!("ffmpeg : {e}")))?;
        let mut flux = ffmpeg.stdout.take().unwrap();
        let partage = Arc::new((Mutex::new(Derniere::default()), Condvar::new()));
        let p = partage.clone();
        thread::spawn(move || {
            let mut image = vec![0u8; LARGEUR * HAUTEUR];
            let mut continuer = true;
            while continuer {
                continuer = flux.read_exact(&mut image).is_ok();
                let mut d = p.0.lock().unwrap();
                if continuer {
                    d.image.clone_from(&image);
                    d.instant = Some(Instant::now());
                    d.numero += 1;
                }
                d.fini = !continuer;
                p.1.notify_all();
            }
        });
        Ok(Self { ffmpeg, partage, lue: 0 })
    }

    /// Attend une image plus récente que la précédente ; les images en retard sont sautées.
    pub fn suivante(&mut self, image: &mut Vec<u8>, attente: Duration) -> io::Result<Instant> {
        let garde = self.partage.0.lock().unwrap();
        let (d, delai) = self.partage.1.wait_timeout_while(garde, attente, |d| d.numero == self.lue && !d.fini).unwrap();
        if d.numero == self.lue {
            let raison = if delai.timed_out() { "aucune image de la caméra" } else { "la caméra s'est arrêtée" };
            return Err(io::Error::other(format!("{raison} (Zondision l'utilise peut-être)")));
        }
        self.lue = d.numero;
        image.clone_from(&d.image);
        Ok(d.instant.unwrap())
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        let _ = self.ffmpeg.kill();
        let _ = self.ffmpeg.wait();
    }
}

/// Nom de la caméra des yeux, tel que ffmpeg l'attend.
pub fn trouver_camera() -> Option<String> {
    if cfg!(windows) {
        Some("ZLFD eyetracking camera".into())
    } else {
        chercher_video(Path::new("/sys/class/video4linux"))
    }
}
