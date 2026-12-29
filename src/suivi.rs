//! Des yeux vus par la caméra double aux réglages de la puce.
//!
//! Les coefficients viennent de la mesure du 29/12/2026 sur l'écran mesuré : nos yeux
//! d'un côté, les valeurs envoyées par Zondision de l'autre, au même instant.
use crate::yeux::Yeux;
use crate::DECALAGE_MAX;

/// Écart horizontal entre les deux vues : mesuré de 43 à 89 pixels (près = grand).
const ECART_VUES: std::ops::RangeInclusive<f64> = 35.0..=95.0;
/// Écart vertical entre les deux vues : mesuré de -13 à 0 pixel.
const ECART_VERTICAL: std::ops::RangeInclusive<f64> = -25.0..=12.0;
/// Au-delà de cette absence (secondes), on oublie l'ancien mouvement.
const ABSENCE: f64 = 0.3;
/// Constantes de temps du lissage, en secondes.
const LISSAGE_POSITION: f64 = 0.018;
const LISSAGE_ECART: f64 = 0.061;
const LISSAGE_VITESSE: f64 = 0.103;

#[derive(Clone, Copy)]
struct Etat {
    t: f64,
    x: f64,
    y: f64,
    ecart: f64,
    vx: f64,
    vy: f64,
}

pub struct Suivi {
    avance: f64,
    etat: Option<Etat>,
}

/// Les deux vues montrent-elles le même visage ?
pub fn meme_visage(g: &Yeux, d: &Yeux) -> bool {
    let ((gx, gy), (dx, dy)) = (g.milieu(), d.milieu());
    ECART_VUES.contains(&((gx - dx) as f64)) && ECART_VERTICAL.contains(&((gy - dy) as f64))
}

impl Suivi {
    /// `avance` : anticipation du mouvement, en secondes, pour compenser le retard du calcul.
    pub fn new(avance: f64) -> Self {
        Self { avance, etat: None }
    }

    /// Ajoute une image prise à l'instant `t` (secondes) ; rend (mélange, décalage) pour la puce.
    pub fn ajouter(&mut self, t: f64, g: &Yeux, d: &Yeux) -> Option<([u8; 4], u8)> {
        if !meme_visage(g, d) {
            return None;
        }
        let ((gx, gy), (dx, dy)) = (g.milieu(), d.milieu());
        // Position par rapport au centre d'une vue de 640x400.
        let x = (gx + dx) as f64 / 2.0 - 320.0;
        let y = (gy + dy) as f64 / 2.0 - 200.0;
        let ecart = (gx - dx) as f64;
        let e = match self.etat {
            Some(a) if t > a.t && t - a.t < ABSENCE => {
                let dt = t - a.t;
                let part = |tau: f64| 1.0 - (-dt / tau).exp();
                let (p, v) = (part(LISSAGE_POSITION), part(LISSAGE_VITESSE));
                let (nx, ny) = (a.x + p * (x - a.x), a.y + p * (y - a.y));
                Etat {
                    t,
                    x: nx,
                    y: ny,
                    ecart: a.ecart + part(LISSAGE_ECART) * (ecart - a.ecart),
                    vx: a.vx + v * ((nx - a.x) / dt - a.vx),
                    vy: a.vy + v * ((ny - a.y) / dt - a.vy),
                }
            }
            _ => Etat { t, x, y, ecart, vx: 0.0, vy: 0.0 },
        };
        self.etat = Some(e);
        Some(reglages_camera(e.x + e.vx * self.avance, e.y + e.vy * self.avance, e.ecart))
    }
}

fn reglages_camera(x: f64, y: f64, ecart: f64) -> ([u8; 4], u8) {
    let decalage = -0.300717 * x - 0.082717 * y + 0.13431 * ecart + 5.4509;
    let decalage = decalage.round().rem_euclid(DECALAGE_MAX as f64 + 1.0) as u8;
    // Jamais hors des valeurs vues chez Zondision (0x13BE à 0x1403).
    let a = (0.002327 * x + 0.142757 * y + 0.74915 * ecart + 5024.8138).clamp(5054.0, 5123.0);
    let inverse_z = (a - 5025.756) / 4265.0605;
    let b = 39061.642 - 2474.352 * inverse_z;
    let ([a1, a2], [b1, b2]) = ((a.round() as u16).to_be_bytes(), (b.round() as u16).to_be_bytes());
    ([a1, a2, b1, b2], decalage)
}
