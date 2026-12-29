//! Allumer et éteindre la 3D avec une seule commande (raccourci clavier, bouton).
//!
//! Le programme qui tient la 3D garde un fichier verrouillé et y écrit son numéro. Un second
//! lancement trouve le verrou pris : il demande au premier de s'arrêter, qui revient en 2D.
use std::fs::{File, TryLockError};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{env, process};

static ARRET: AtomicBool = AtomicBool::new(false);

/// Vrai dès qu'on a demandé l'arrêt (Ctrl+C, fermeture de session, bascule).
pub fn arret_demande() -> bool {
    ARRET.load(Ordering::Relaxed)
}

/// Demande l'arrêt depuis le programme lui-même.
pub fn demander_arret() {
    ARRET.store(true, Ordering::Relaxed);
}

#[cfg(unix)]
extern "C" fn noter_arret(_: libc::c_int) {
    ARRET.store(true, Ordering::Relaxed);
}

/// Remplace l'arrêt brutal par un arrêt propre, pour ne jamais laisser l'écran en 3D.
pub fn ecouter_arret() {
    #[cfg(unix)]
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // Sûr : le traitement ne fait qu'écrire un booléen atomique.
        unsafe { libc::signal(signal, noter_arret as *const () as libc::sighandler_t) };
    }
}

/// Le verrou est rendu à la fermeture du fichier, même si le programme plante.
#[derive(Debug)]
pub struct Verrou(File);

impl Drop for Verrou {
    fn drop(&mut self) {
        let _ = self.0.set_len(0);
    }
}

#[derive(Debug)]
pub enum Etat {
    /// Personne ne tenait la 3D : elle est à nous.
    Libre(Verrou),
    /// Un autre `zimo3d` la tient ; voici son numéro.
    Prise(i32),
}

pub fn prendre(chemin: &Path) -> io::Result<Etat> {
    let mut f = File::options().read(true).write(true).create(true).truncate(false).open(chemin)?;
    match f.try_lock() {
        Ok(()) => {
            f.set_len(0)?;
            f.rewind()?;
            write!(f, "{}", process::id())?;
            Ok(Etat::Libre(Verrou(f)))
        }
        Err(TryLockError::WouldBlock) => {
            let mut texte = String::new();
            f.read_to_string(&mut texte)?;
            // Jamais 0 ni négatif : `kill` viserait alors tout un groupe de programmes.
            let numero = texte.trim().parse().ok().filter(|n| *n > 1);
            Ok(Etat::Prise(numero.ok_or_else(|| io::Error::other("la 3D change déjà d'état, réessaie"))?))
        }
        Err(TryLockError::Error(e)) => Err(e),
    }
}

fn chemin() -> PathBuf {
    env::var_os("XDG_RUNTIME_DIR").map_or_else(env::temp_dir, PathBuf::from).join("zimo3d.pid")
}

/// Rend le verrou s'il faut allumer la 3D, ou rien si elle vient d'être éteinte.
pub fn allumer_ou_eteindre() -> io::Result<Option<Verrou>> {
    if cfg!(not(unix)) {
        return Err(io::Error::other("la bascule n'existe que sous Linux pour l'instant"));
    }
    match prendre(&chemin())? {
        Etat::Libre(v) => Ok(Some(v)),
        Etat::Prise(_numero) => {
            #[cfg(unix)]
            // Sûr : le verrou est pris, donc ce numéro est celui d'un `zimo3d` vivant.
            if unsafe { libc::kill(_numero, libc::SIGTERM) } != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(None)
        }
    }
}

/// Affiche une notification du bureau, si c'est possible.
pub fn prevenir(texte: &str) {
    let _ = process::Command::new("notify-send").args(["--icon=video-display", "ZIMO 3D", texte]).status();
}

/// Demande à systemd de servir `zimo3d` avant les autres programmes : un jeu qui charge le
/// processeur retarde sinon le suivi des yeux. Sans systemd, rien ne change.
#[cfg(target_os = "linux")]
pub fn passer_devant() {
    let moi = std::process::id().to_string();
    let _ = std::process::Command::new("busctl")
        .args(["--user", "--timeout=2", "call", "org.freedesktop.systemd1", "/org/freedesktop/systemd1"])
        .args(["org.freedesktop.systemd1.Manager", "StartTransientUnit", "ssa(sv)a(sa(sv))"])
        .args([&format!("zimo3d-{moi}.scope"), "fail"])
        .args(["2", "PIDs", "au", "1", &moi, "CPUWeight", "t", "10000", "0"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(not(target_os = "linux"))]
pub fn passer_devant() {}
