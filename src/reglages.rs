//! Réglages du bureau en couches, choisis dans le menu du bouton et retenus d'une fois sur l'autre.
//!
//! Fichier `~/.config/zimo3d/reglages`, une ligne `nom=valeur` par réglage, en pour cent.
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};
use std::{env, fs};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reglages {
    /// Taille du texte pendant les couches, de 100 à 300.
    pub texte: f64,
    /// Force du relief, de 0 à 200.
    pub relief: f64,
}

impl Default for Reglages {
    fn default() -> Self {
        Self { texte: 150.0, relief: 100.0 }
    }
}

impl Reglages {
    /// Une valeur absente, illisible ou hors limites garde sa valeur habituelle.
    pub fn lire(contenu: &str) -> Self {
        let mut r = Self::default();
        for (nom, valeur) in contenu.lines().filter_map(|l| l.split_once('=')) {
            let Ok(v) = valeur.trim().parse::<f64>() else { continue };
            match nom.trim() {
                "texte" if (100.0..=300.0).contains(&v) => r.texte = v,
                "relief" if (0.0..=200.0).contains(&v) => r.relief = v,
                _ => {}
            }
        }
        r
    }

    pub fn charger() -> Self {
        chemin().and_then(|c| fs::read_to_string(c).ok()).map_or_else(Self::default, |t| Self::lire(&t))
    }
}

fn chemin() -> Option<PathBuf> {
    let config = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    config.or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".config"))).map(|d| d.join("zimo3d/reglages"))
}

fn date() -> Option<SystemTime> {
    fs::metadata(chemin()?).ok()?.modified().ok()
}

/// Remarque les changements faits dans le menu pendant que la 3D est allumée.
pub struct Veille {
    vue: Option<SystemTime>,
    controle: Instant,
}

impl Veille {
    pub fn new() -> Self {
        Self { vue: date(), controle: Instant::now() }
    }

    /// Les nouveaux réglages, s'ils viennent de changer. Peut être appelée à chaque image.
    pub fn nouveaux(&mut self) -> Option<Reglages> {
        if self.controle.elapsed() < Duration::from_millis(200) {
            return None;
        }
        self.controle = Instant::now();
        let d = date();
        (d != self.vue).then(|| {
            self.vue = d;
            Reglages::charger()
        })
    }
}

impl Default for Veille {
    fn default() -> Self {
        Self::new()
    }
}
