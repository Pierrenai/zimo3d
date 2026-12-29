//! Repérage des yeux dans une image grise, avec le modèle YuNet (OpenCV Zoo, licence MIT).
use std::sync::Arc;
use tract_onnx::prelude::*;

/// Centres des deux yeux, en pixels. `a` est le premier point du modèle, `b` le second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Yeux {
    pub score: f32,
    pub a: (f32, f32),
    pub b: (f32, f32),
}

impl Yeux {
    pub fn milieu(&self) -> (f32, f32) {
        ((self.a.0 + self.b.0) / 2.0, (self.a.1 + self.b.1) / 2.0)
    }

    /// Écart entre les yeux, en pixels : plus il est grand, plus la tête est proche.
    pub fn ecart(&self) -> f32 {
        (self.a.0 - self.b.0).hypot(self.a.1 - self.b.1)
    }
}

/// Sorties du modèle pour une taille de grille.
pub struct Sortie {
    pub pas: usize,
    pub colonnes: usize,
    pub cls: Vec<f32>,
    pub obj: Vec<f32>,
    pub points: Vec<f32>,
}

/// Rend les yeux du visage le plus proche (yeux les plus écartés), ou rien sous le `seuil`.
pub fn lire_sorties(sorties: &[Sortie], seuil: f32) -> Option<Yeux> {
    let mut vus: Vec<Yeux> = vec![];
    for s in sorties {
        for (case, (c, o)) in s.cls.iter().zip(&s.obj).enumerate() {
            let score = (c.clamp(0.0, 1.0) * o.clamp(0.0, 1.0)).sqrt();
            if score < seuil {
                continue;
            }
            let (colonne, rang) = ((case % s.colonnes) as f32, (case / s.colonnes) as f32);
            let p = &s.points[case * 10..case * 10 + 4];
            let point = |i: usize| ((p[i] + colonne) * s.pas as f32, (p[i + 1] + rang) * s.pas as f32);
            vus.push(Yeux { score, a: point(0), b: point(2) });
        }
    }
    let proche = *vus.iter().max_by(|x, y| x.ecart().total_cmp(&y.ecart()))?;
    // Plusieurs cases voient le même visage : on garde alors la plus sûre.
    let meme = |y: &&Yeux| {
        let ((xa, ya), (xb, yb)) = (y.milieu(), proche.milieu());
        (xa - xb).hypot(ya - yb) < proche.ecart() * 0.5 && y.ecart() > proche.ecart() * 0.7
    };
    vus.iter().filter(meme).max_by(|x, y| x.score.total_cmp(&y.score)).copied()
}

type Moteur = SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

pub struct Detecteur {
    moteur: Arc<Moteur>,
    largeur: usize,
    hauteur: usize,
}

const MODELE: &[u8] = include_bytes!("../modeles/face_detection_yunet_2023mar.onnx");
const PAS: [usize; 3] = [8, 16, 32];

impl Detecteur {
    /// `largeur` et `hauteur` : multiples de 32.
    pub fn new(largeur: usize, hauteur: usize) -> TractResult<Self> {
        assert!(largeur.is_multiple_of(32) && hauteur.is_multiple_of(32));
        let lecteur = tract_onnx::onnx().with_ignore_output_shapes(true);
        let mut proto = lecteur.proto_model_for_read(&mut &MODELE[..])?;
        // Le fichier fige des tailles internes pour 640x640 : on les laisse recalculer.
        if let Some(g) = proto.graph.as_mut() {
            g.value_info.clear();
        }
        let moteur = lecteur
            .model_for_proto_model(&proto)?
            .with_input_fact(0, f32::fact([1, 3, hauteur, largeur]).into())?
            .into_optimized()?
            .into_runnable()?;
        Ok(Self { moteur: Arc::new(moteur), largeur, hauteur })
    }

    /// Cherche dans la fenêtre dont le coin est (x0, y0) ; ce qui dépasse de l'image est noir.
    pub fn chercher(
        &self,
        image: &[u8],
        ligne: usize,
        (larg, haut): (usize, usize),
        (x0, y0): (i32, i32),
        seuil: f32,
    ) -> TractResult<Option<Yeux>> {
        let (l, h) = (self.largeur, self.hauteur);
        let mut plan = vec![0f32; l * h];
        for y in 0..h {
            let sy = y as i32 + y0;
            if sy < 0 || sy >= haut as i32 {
                continue;
            }
            for x in 0..l {
                let sx = x as i32 + x0;
                if sx >= 0 && sx < larg as i32 {
                    plan[y * l + x] = image[sy as usize * ligne + sx as usize] as f32;
                }
            }
        }
        // Image grise : les trois couleurs sont identiques.
        let entree = Tensor::from_shape(&[1, 3, h, l], &plan.repeat(3))?;
        let r = self.moteur.run(tvec!(entree.into()))?;
        // Ordre du modèle : cls x3, obj x3, cadre x3, points x3.
        let v = |i: usize| -> TractResult<Vec<f32>> { Ok(r[i].as_slice::<f32>()?.to_vec()) };
        let mut sorties = Vec::with_capacity(3);
        for (i, pas) in PAS.into_iter().enumerate() {
            sorties.push(Sortie { pas, colonnes: l / pas, cls: v(i)?, obj: v(i + 3)?, points: v(i + 9)? });
        }
        let (dx, dy) = (x0 as f32, y0 as f32);
        Ok(lire_sorties(&sorties, seuil).map(|y| Yeux {
            score: y.score,
            a: (y.a.0 + dx, y.a.1 + dy),
            b: (y.b.0 + dx, y.b.1 + dy),
        }))
    }
}

/// Côté de la fenêtre de recherche autour de la dernière position, en pixels.
const FENETRE: usize = 128;
const SEUIL: f32 = 0.5;

/// Réduit une vue 640x400 de moitié (moyenne de 2x2 pixels) : la chercher coûte quatre fois moins.
pub fn reduire(image: &[u8], ligne: usize) -> Vec<u8> {
    let mut petit = Vec::with_capacity(320 * 200);
    for y in 0..200 {
        let (haut, bas) = (&image[2 * y * ligne..], &image[(2 * y + 1) * ligne..]);
        for x in (0..640).step_by(2) {
            let somme = haut[x] as u16 + haut[x + 1] as u16 + bas[x] as u16 + bas[x + 1] as u16;
            petit.push((somme / 4) as u8);
        }
    }
    petit
}

/// Suit les yeux dans les deux vues d'une image 1280x400.
pub struct Vues {
    /// Cherche dans toute la vue, réduite de moitié.
    entier: Detecteur,
    fenetre: Detecteur,
    avant: Option<(Yeux, Yeux)>,
}

impl Vues {
    pub fn new() -> TractResult<Self> {
        Ok(Self { entier: Detecteur::new(320, 224)?, fenetre: Detecteur::new(FENETRE, FENETRE)?, avant: None })
    }

    /// Rend les yeux du même visage dans les deux vues, sinon rien.
    pub fn chercher(&mut self, image: &[u8]) -> TractResult<Option<(Yeux, Yeux)>> {
        let vue = |k: usize, avant: Option<Yeux>| -> TractResult<Option<Yeux>> {
            let im = &image[640 * k..];
            // Yeux perdus : on les situe en petit, puis on les relit en pleine taille juste après.
            let milieu = match avant {
                Some(y) => y.milieu(),
                None => match self.entier.chercher(&reduire(im, 1280), 320, (320, 200), (0, 0), SEUIL)? {
                    Some(y) => (y.milieu().0 * 2.0, y.milieu().1 * 2.0),
                    None => return Ok(None),
                },
            };
            let ((x, y), demi) = (milieu, FENETRE as i32 / 2);
            self.fenetre.chercher(im, 1280, (640, 400), (x as i32 - demi, y as i32 - demi), SEUIL)
        };
        let (g, d) = std::thread::scope(|s| {
            let g = s.spawn(|| vue(0, self.avant.map(|a| a.0)));
            let d = vue(1, self.avant.map(|a| a.1));
            (g.join().unwrap(), d)
        });
        // Perdu, ou deux visages différents : la prochaine image sera cherchée en entier.
        self.avant = g?.zip(d?).filter(|(g, d)| crate::suivi::meme_visage(g, d));
        Ok(self.avant)
    }
}
