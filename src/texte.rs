//! Agrandit le texte pendant le bureau en couches (Cinnamon), puis lui rend sa taille.
//!
//! En 3D, chaque œil ne reçoit qu'une colonne sur deux : un texte plus grand reste lisible.
//! La taille d'origine est notée dans un fichier, pour la retrouver même après un plantage.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs};

const REGLAGE: [&str; 2] = ["org.cinnamon.desktop.interface", "text-scaling-factor"];

pub struct Texte(PathBuf);

fn note() -> Option<PathBuf> {
    let etat = env::var_os("XDG_STATE_HOME").map(PathBuf::from);
    etat.or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/state"))).map(|d| d.join("zimo3d-texte"))
}

/// Une taille raisonnable, comme `gsettings` l'écrit ; rien si le texte est abîmé.
pub fn lire_taille(texte: &str) -> Option<f64> {
    texte.trim().parse().ok().filter(|t| (0.5..=3.0).contains(t))
}

fn taille() -> Option<f64> {
    let r = Command::new("gsettings").arg("get").args(REGLAGE).stderr(Stdio::null()).output().ok()?;
    lire_taille(std::str::from_utf8(&r.stdout).ok()?)
}

fn changer(taille: f64) -> bool {
    let r = Command::new("gsettings").arg("set").args(REGLAGE).arg(taille.to_string()).stderr(Stdio::null()).status();
    r.is_ok_and(|s| s.success())
}

fn rendre(note: &Path) {
    let Ok(contenu) = fs::read_to_string(note) else { return };
    if lire_taille(&contenu).is_none_or(changer) {
        let _ = fs::remove_file(note);
    }
}

/// Répare un arrêt brutal. À n'appeler que si aucun autre `zimo3d` ne tient la 3D.
pub fn reparer() {
    if let Some(n) = note() {
        rendre(&n);
    }
}

/// Change la taille pendant que les couches sont allumées. Sans effet une fois la taille rendue.
pub fn ajuster(facteur: f64) {
    let avant = note().and_then(|n| fs::read_to_string(n).ok()).and_then(|t| lire_taille(&t));
    if let Some(a) = avant {
        changer((a * facteur).min(3.0));
    }
}

impl Texte {
    /// `facteur` : 2 double la taille habituelle. Rien si le bureau n'a pas ce réglage.
    pub fn agrandir(facteur: f64) -> Option<Self> {
        let note = note()?;
        // Une note déjà là vient d'un arrêt brutal : c'est elle qui a la vraie taille, pas le bureau.
        let avant = fs::read_to_string(&note).ok().and_then(|t| lire_taille(&t)).or_else(taille)?;
        fs::create_dir_all(note.parent()?).ok()?;
        fs::write(&note, avant.to_string()).ok()?;
        let texte = Self(note);
        changer((avant * facteur).min(3.0)).then_some(texte)
    }
}

impl Drop for Texte {
    fn drop(&mut self) {
        rendre(&self.0);
    }
}
