//! Dialogue avec la puce 3D de l'écran Zondision ZIMO M1.
//!
//! L'écran expose un port série USB au format USB-ISS (USB vers I2C). Ce module
//! n'envoie que des ordres observés dans la capture du 29/12/2026 : aucun accès
//! libre aux registres, car la puce contient les réglages d'usine de l'écran.
pub mod bascule;
pub mod camera;
#[cfg(target_os = "linux")]
pub mod fenetre;
pub mod reglages;
pub mod suivi;
pub mod texte;
pub mod yeux;

use std::io::{self, Read, Write};
use std::thread::sleep;
use std::time::{Duration, Instant};

const ECRIRE: u8 = 0xBA;
const LIRE: u8 = 0xBB;
const OK: u8 = 0xFF;
const MODULE_USB_ISS: u8 = 0x07;

const CLE: u16 = 0x0000;
const VERROU: u16 = 0xFFFF;
const MODE: u16 = 0xFFF8;
const OPTION: u16 = 0xF92D;
const APRES_3D: u16 = 0xF44A;
const MELANGE: u16 = 0xF4C8;
const DECALAGE: u16 = 0xF447;

/// Le service Zondision attend au plus 2,5 s ; la bascule prend environ 0,2 s.
const ATTENTE_BASCULE: Duration = Duration::from_millis(2500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Deux vues côte à côte, mélangées par la puce.
    CoteACote,
    /// Écran normal.
    Plat,
}

impl Mode {
    fn code(self) -> u8 {
        match self {
            Mode::CoteACote => 0x01,
            Mode::Plat => 0x03,
        }
    }
    /// Valeur de l'option F92D vue avec ce mode.
    fn option(self) -> u8 {
        match self {
            Mode::CoteACote => 0xFF,
            Mode::Plat => 0xFD,
        }
    }
    /// État annoncé au contrôleur USB (sans doute le voyant).
    fn etat_usb(self) -> u8 {
        match self {
            Mode::CoteACote => 0x03,
            Mode::Plat => 0x01,
        }
    }
}

/// Réglage du mélange des vues relevé sur l'écran mesuré, à distance normale.
pub const MELANGE_CAPTURE: [u8; 4] = [0x13, 0xCB, 0x98, 0x7E];
/// Le décalage des vues va de 0 à 27.
pub const DECALAGE_MAX: u8 = 27;

pub struct Puce<P> {
    port: P,
}

fn erreur(texte: String) -> io::Error {
    io::Error::other(texte)
}

impl<P: Read + Write> Puce<P> {
    pub fn new(port: P) -> Self {
        Self { port }
    }

    pub fn rendre(self) -> P {
        self.port
    }

    /// Règle l'adaptateur USB, à faire une fois après l'ouverture du port.
    pub fn initialiser(&mut self) -> io::Result<()> {
        self.port.write_all(&[0x5A, 0x01])?;
        let mut version = [0u8; 3];
        self.port.read_exact(&mut version)?;
        if version[0] != MODULE_USB_ISS {
            return Err(erreur(format!("adaptateur inconnu ({version:02X?}), rien n'est changé")));
        }
        // Mode I2C 40, broches à 00 : les valeurs du service du fabricant.
        self.port.write_all(&[0x5A, 0x02, 0x40, 0x00])?;
        let mut r = [0u8; 2];
        self.port.read_exact(&mut r)?;
        if r[0] != OK {
            return Err(erreur(format!("réglage de l'adaptateur refusé ({r:02X?})")));
        }
        Ok(())
    }

    /// Lit le mode actuel.
    pub fn mode(&mut self) -> io::Result<Mode> {
        self.avec_acces(|p| match p.lire(MODE)? {
            0x01 => Ok(Mode::CoteACote),
            0x03 => Ok(Mode::Plat),
            v => Err(erreur(format!("mode inconnu : {v:02X}"))),
        })
    }

    /// Passe en côte à côte et laisse l'accès ouvert pour [`Puce::suivre`].
    pub fn passer_en_3d(&mut self) -> io::Result<()> {
        self.basculer(Mode::CoteACote)?;
        self.ouvrir()
    }

    pub fn passer_en_2d(&mut self) -> io::Result<()> {
        self.basculer(Mode::Plat)
    }

    /// Envoie la position des vues. À appeler environ 100 fois par seconde.
    pub fn suivre(&mut self, melange: [u8; 4], decalage: u8) -> io::Result<()> {
        if decalage > DECALAGE_MAX {
            return Err(erreur(format!("décalage {decalage} hors limite (0 à {DECALAGE_MAX})")));
        }
        let mode = self.lire(MODE)?;
        if mode != Mode::CoteACote.code() {
            return Err(erreur(format!("l'écran n'est plus en 3D (mode {mode:02X})")));
        }
        self.ecrire(MELANGE, &melange)?;
        self.ecrire(DECALAGE, &[decalage, 0x00])
    }

    fn basculer(&mut self, vers: Mode) -> io::Result<()> {
        self.avec_acces(|p| {
            let option = p.lire(OPTION)?;
            if ![Mode::CoteACote.option(), Mode::Plat.option()].contains(&option) {
                return Err(erreur(format!("valeur jamais vue en F92D : {option:02X}, rien n'est changé")));
            }
            p.ecrire(OPTION, &[vers.option()])?;
            p.lire(MODE)?;
            p.ecrire(MODE, &[vers.code()])?;
            p.attendre(vers)?;
            if vers == Mode::CoteACote {
                p.ecrire(APRES_3D, &[0x00])?;
            }
            p.demander(&[0x64])?;
            p.confirmer(&[0x63, vers.etat_usb()])
        })
    }

    fn attendre(&mut self, vers: Mode) -> io::Result<()> {
        let debut = Instant::now();
        loop {
            let mode = self.lire(MODE)?;
            if mode == vers.code() {
                return Ok(());
            }
            if debut.elapsed() > ATTENTE_BASCULE {
                return Err(erreur(format!("l'écran n'a pas changé de mode (resté à {mode:02X})")));
            }
            sleep(Duration::from_millis(1));
        }
    }

    /// Ouvre l'accès, exécute `action`, puis referme l'accès même en cas d'erreur.
    fn avec_acces<T>(&mut self, action: impl FnOnce(&mut Self) -> io::Result<T>) -> io::Result<T> {
        self.ouvrir()?;
        let resultat = action(self);
        let fermeture = self.fermer();
        let valeur = resultat?;
        fermeture?;
        Ok(valeur)
    }

    fn ouvrir(&mut self) -> io::Result<()> {
        self.ecrire(CLE, &[0x4B])?;
        self.regler_verrou(0x00)
    }

    fn fermer(&mut self) -> io::Result<()> {
        self.regler_verrou(0x01)?;
        self.ecrire(CLE, &[0xB4])
    }

    fn regler_verrou(&mut self, valeur: u8) -> io::Result<()> {
        self.lire(VERROU)?;
        self.ecrire(VERROU, &[valeur])?;
        let lu = self.lire(VERROU)?;
        if lu != valeur {
            return Err(erreur(format!("verrou à {lu:02X} au lieu de {valeur:02X}")));
        }
        Ok(())
    }

    fn ecrire(&mut self, registre: u16, donnees: &[u8]) -> io::Result<()> {
        let [haut, bas] = registre.to_be_bytes();
        let mut ordre = vec![0x56, ECRIRE, haut, bas, donnees.len() as u8];
        ordre.extend_from_slice(donnees);
        self.confirmer(&ordre)
    }

    /// La puce rend trois octets ; seul le dernier est la valeur du registre.
    fn lire(&mut self, registre: u16) -> io::Result<u8> {
        let [haut, bas] = registre.to_be_bytes();
        self.port.write_all(&[0x56, LIRE, haut, bas, 3])?;
        let mut r = [0u8; 3];
        self.port.read_exact(&mut r)?;
        Ok(r[2])
    }

    fn demander(&mut self, ordre: &[u8]) -> io::Result<u8> {
        self.port.write_all(ordre)?;
        let mut r = [0u8; 1];
        self.port.read_exact(&mut r)?;
        Ok(r[0])
    }

    fn confirmer(&mut self, ordre: &[u8]) -> io::Result<()> {
        match self.demander(ordre)? {
            OK => Ok(()),
            r => Err(erreur(format!("ordre {ordre:02X?} refusé (réponse {r:02X})"))),
        }
    }
}

/// Distances mesurées le 29/12/2026, en cm. Au-delà, on n'extrapole pas.
pub const DISTANCE_CM: std::ops::RangeInclusive<f64> = 40.0..=155.0;

/// Réglages de la puce (mélange, décalage) pour une tête en (x, y, z), en cm
/// (x vers la droite, y vers le haut, z = distance), dans le repère du suivi Zondision.
///
/// Coefficients calculés sur nos propres mesures (1479 points, écart moyen 0,3 cran),
/// valables pour l'écran mesuré. `None` si la position sort de la zone mesurée.
pub fn reglages(x: f64, y: f64, z: f64) -> Option<([u8; 4], u8)> {
    if !DISTANCE_CM.contains(&z) || !x.is_finite() || !y.is_finite() {
        return None;
    }
    let tour = DECALAGE_MAX as f64 + 1.0;
    let decalage = (135.848 * x / z + 38.2328 * y / z + 4.2014 / z + 11.164).round().rem_euclid(tour) as u8;
    let a = (5025.756 + 4265.0605 / z).round() as u16;
    let b = (39061.642 - 2474.352 / z).round() as u16;
    let ([a1, a2], [b1, b2]) = (a.to_be_bytes(), b.to_be_bytes());
    Some(([a1, a2, b1, b2], decalage))
}
