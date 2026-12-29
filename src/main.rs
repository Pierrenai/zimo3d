use std::time::{Duration, Instant};
use std::{env, io, process, thread};

use serialport::{ClearBuffer, SerialPort, SerialPortType};
use zimo3d::bascule::{self, arret_demande};
use zimo3d::camera::{trouver_camera, Camera};
use zimo3d::reglages::Reglages;
use zimo3d::suivi::Suivi;
use zimo3d::texte::{self, Texte};
use zimo3d::yeux::Vues;
use zimo3d::{Puce, DECALAGE_MAX, MELANGE_CAPTURE};

const AIDE: &str = "zimo3d : écran 3D Zondision ZIMO M1

  zimo3d etat                         dit si l'écran est en 2D ou en 3D
  zimo3d 3d [options]                 passe en 3D, puis revient en 2D
      --secondes N                    durée (10 par défaut)
      --decalage N                    position des vues, 0 à 27 (11 par défaut)
      --balayage                      fait défiler toutes les positions
  zimo3d suivre [options]             passe en 3D et suit tes yeux avec la caméra
      --secondes N                    durée (10 par défaut)
      --avance N                      anticipation en millisecondes (50 par défaut)
      --camera NOM                    caméra des yeux, sinon celle de l'écran
      --a-blanc                       lit la caméra sans toucher à l'écran
  zimo3d bascule [options]            allume la 3D avec suivi, ou l'éteint si elle est allumée (Linux)
                                      mêmes options que suivre, sans limite de durée
  zimo3d fenetre [options]            pareil, mais en 3D dans la fenêtre active seulement (Linux, X11)
      --fenetre N                     une autre fenêtre (numéro donné par wmctrl -l)
      --a-blanc                       dessine sans passer l'écran en 3D, pendant --secondes
  zimo3d couches [options]            bureau en couches : la fenêtre active devant, les autres derrière (Linux, X11)
      --relief N                      force de l'effet, en % (0 à 200 ; sinon celle du menu, 100 au départ)
      --texte N                       taille du texte pendant ce temps, en % (100 = inchangée ; sinon celle du menu, 150 au départ)
      --a-blanc                       dessine sans passer l'écran en 3D, pendant --secondes
  zimo3d 2d                           revient en 2D
  --port NOM                          port série (COM5, /dev/ttyACM0...), sinon trouvé tout seul";

type Resultat<T> = Result<T, Box<dyn std::error::Error>>;

fn trouver_port() -> Resultat<String> {
    serialport::available_ports()?
        .into_iter()
        .find(|p| matches!(&p.port_type, SerialPortType::UsbPort(u) if (u.vid, u.pid) == (0x303A, 0x4001)))
        .map(|p| p.port_name)
        .ok_or_else(|| "écran introuvable en USB (303A:4001)".into())
}

fn ouvrir(nom: &str) -> Resultat<Puce<Box<dyn SerialPort>>> {
    let mut port = serialport::new(nom, 115_200)
        .timeout(Duration::from_millis(300))
        .open()
        .map_err(|e| format!("{nom} : {e} (le service Zondision « 3dsvr » l'utilise peut-être)"))?;
    port.write_data_terminal_ready(true)?;
    port.clear(ClearBuffer::All)?;
    let mut puce = Puce::new(port);
    puce.initialiser()?;
    Ok(puce)
}

fn montrer(puce: &mut Puce<Box<dyn SerialPort>>, duree: f64, decalage: u8, balayage: bool) -> io::Result<u32> {
    puce.passer_en_3d()?;
    let debut = Instant::now();
    let mut envois = 0;
    while debut.elapsed().as_secs_f64() < duree && !arret_demande() {
        let d = if balayage {
            // Une position toutes les 0,4 s.
            ((debut.elapsed().as_millis() / 400) % (DECALAGE_MAX as u128 + 1)) as u8
        } else {
            decalage
        };
        puce.suivre(MELANGE_CAPTURE, d)?;
        envois += 1;
        thread::sleep(Duration::from_millis(7));
    }
    Ok(envois)
}

type Ecran = Puce<Box<dyn SerialPort>>;

/// Suit les yeux. Sans `puce`, affiche seulement ce qui serait envoyé.
fn suivre(
    mut puce: Option<&mut Ecran>,
    camera: &str,
    duree: f64,
    avance: f64,
    en_3d: impl FnOnce(),
) -> Resultat<()> {
    let mut vues = Vues::new().map_err(|e| e.to_string())?;
    let mut suivi = Suivi::new(avance);
    let mut camera = Camera::ouvrir(camera)?;
    let mut image = vec![];
    // L'écran ne change que si la caméra répond.
    camera.suivante(&mut image, Duration::from_secs(6))?;
    if let Some(p) = puce.as_deref_mut() {
        p.passer_en_3d()?;
    }
    en_3d();
    let debut = Instant::now();
    let (mut images, mut envois, mut affiche, mut retards) = (0u32, 0u32, 0.0, vec![]);
    while debut.elapsed().as_secs_f64() < duree && !arret_demande() {
        let prise = match camera.suivante(&mut image, Duration::from_secs(1)) {
            // Ctrl+C arrête aussi ffmpeg : ce n'est pas une panne.
            Err(_) if arret_demande() => break,
            r => r?,
        };
        images += 1;
        let Some((g, d)) = vues.chercher(&image).map_err(|e| e.to_string())? else { continue };
        let t = prise.duration_since(debut.min(prise)).as_secs_f64();
        let Some((melange, decalage)) = suivi.ajouter(t, &g, &d) else { continue };
        if let Some(p) = puce.as_deref_mut() {
            p.suivre(melange, decalage)?;
        }
        envois += 1;
        retards.push(prise.elapsed().as_secs_f64() * 1000.0);
        if puce.is_none() && t >= affiche {
            println!("{t:5.1} s : décalage {decalage:2}, mélange {melange:02X?}");
            affiche = t + 0.5;
        }
    }
    retards.sort_by(f64::total_cmp);
    let retard = retards.get(retards.len() / 2).copied().unwrap_or(0.0);
    let duree = debut.elapsed().as_secs_f64();
    println!("{images} images en {duree:.0} s, yeux suivis dans {envois}, calcul et envoi : {retard:.1} ms");
    Ok(())
}

/// Dessine le bureau en double sur le ZIMO, avec du relief dans une seule fenêtre.
#[cfg(target_os = "linux")]
struct Voile {
    signal: std::sync::Arc<Signaux>,
    fil: Option<thread::JoinHandle<()>>,
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct Signaux {
    montrer: std::sync::atomic::AtomicBool,
    fin: std::sync::atomic::AtomicBool,
}

#[cfg(target_os = "linux")]
impl Voile {
    /// Vérifie que tout est prêt, sans rien afficher.
    /// `couches` : force du bureau en couches ; sinon, la 3D va dans la `fenetre`.
    fn preparer(fenetre: Option<u64>, couches: Option<f32>) -> Resultat<Self> {
        use zimo3d::fenetre::Relief;
        let relief = couches.map_or(Relief::Fenetre(fenetre), Relief::Couches);
        use std::sync::{atomic::Ordering::Relaxed, mpsc, Arc};
        let signal = Arc::new(Signaux::default());
        let (dire, attendre) = mpsc::channel();
        let s = signal.clone();
        let fil = thread::spawn(move || {
            let mut bureau = match zimo3d::fenetre::Bureau::ouvrir(relief) {
                Ok(b) => b,
                Err(e) => return drop(dire.send(Err(e))),
            };
            let _ = dire.send(Ok(()));
            while !s.montrer.load(Relaxed) {
                if s.fin.load(Relaxed) {
                    return;
                }
                thread::sleep(Duration::from_millis(2));
            }
            let debut = Instant::now();
            match bureau.dessiner(&s.fin) {
                Ok(n) => println!("{:.0} dessins par seconde", n as f64 / debut.elapsed().as_secs_f64()),
                Err(e) => eprintln!("Erreur : {e}"),
            }
            // Fenêtre fermée : la 3D n'a plus de raison de rester allumée.
            bascule::demander_arret();
        });
        attendre.recv()?.map_err(|e| e.to_string())?;
        Ok(Self { signal, fil: Some(fil) })
    }

    fn montrer(&self) {
        self.signal.montrer.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

#[cfg(target_os = "linux")]
impl Drop for Voile {
    fn drop(&mut self) {
        self.signal.fin.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(f) = self.fil.take() {
            let _ = f.join();
        }
    }
}

#[cfg(not(target_os = "linux"))]
struct Voile;

#[cfg(not(target_os = "linux"))]
impl Voile {
    fn preparer(_: Option<u64>, _: Option<f32>) -> Resultat<Self> {
        Err("la 3D en fenêtre et le bureau en couches n'existent que sous Linux".into())
    }
    fn montrer(&self) {}
}

fn lire_numero(texte: &str) -> Resultat<u64> {
    Ok(match texte.strip_prefix("0x") {
        Some(h) => u64::from_str_radix(h, 16)?,
        None => texte.parse()?,
    })
}

fn lancer() -> Resultat<()> {
    let mut args = env::args().skip(1);
    let commande = args.next().unwrap_or_default();
    let (mut port, mut duree, mut decalage, mut balayage) = (None, 10.0, 11u8, false);
    let (mut avance, mut camera, mut a_blanc, mut fenetre) = (50.0, None, false, None);
    let Reglages { mut relief, texte: mut taille } = Reglages::charger();
    while let Some(a) = args.next() {
        let mut valeur = || args.next().ok_or(format!("il manque la valeur de {a}"));
        match a.as_str() {
            "--port" => port = Some(valeur()?),
            "--secondes" => duree = valeur()?.parse()?,
            "--decalage" => decalage = valeur()?.parse()?,
            "--balayage" => balayage = true,
            "--avance" => avance = valeur()?.parse()?,
            "--camera" => camera = Some(valeur()?),
            "--a-blanc" => a_blanc = true,
            "--texte" => taille = valeur()?.parse()?,
            "--relief" => relief = valeur()?.parse()?,
            "--fenetre" => fenetre = Some(lire_numero(&valeur()?)?),
            _ => return Err(format!("option inconnue : {a}\n\n{AIDE}").into()),
        }
    }
    if decalage > DECALAGE_MAX {
        return Err(format!("--decalage va de 0 à {DECALAGE_MAX}").into());
    }
    if !(0.0..=200.0).contains(&relief) {
        return Err("--relief va de 0 à 200".into());
    }
    if !(100.0..=300.0).contains(&taille) {
        return Err("--texte va de 100 à 300".into());
    }
    if !["etat", "3d", "2d", "suivre", "bascule", "fenetre", "couches"].contains(&commande.as_str()) {
        println!("{AIDE}");
        return Ok(());
    }
    bascule::ecouter_arret();
    // Gardé jusqu'à la fin : c'est lui qui dit aux autres que la 3D est allumée.
    let _verrou = match commande.as_str() {
        "bascule" | "fenetre" | "couches" if !a_blanc => match bascule::allumer_ou_eteindre()? {
            Some(v) => {
                texte::reparer();
                Some(v)
            }
            None => return Ok(()),
        },
        _ => None,
    };
    // Avant de lancer ffmpeg et les calculs, qui en profitent aussi.
    if ["suivre", "bascule", "fenetre", "couches"].contains(&commande.as_str()) {
        bascule::passer_devant();
    }
    // Rendu à la fin, même en cas d'erreur, et après l'arrêt du voile qui peut encore l'ajuster.
    let _texte = if commande == "couches" { Texte::agrandir(taille / 100.0) } else { None };
    let voile = match commande.as_str() {
        "fenetre" => Some(Voile::preparer(fenetre, None)?),
        "couches" => Some(Voile::preparer(None, Some(relief as f32 / 100.0))?),
        _ => None,
    };
    if let (Some(v), true) = (&voile, a_blanc) {
        v.montrer();
        let debut = Instant::now();
        while debut.elapsed().as_secs_f64() < duree && !arret_demande() {
            thread::sleep(Duration::from_millis(20));
        }
        return Ok(());
    }
    if ["bascule", "fenetre", "couches"].contains(&commande.as_str()) {
        duree = f64::INFINITY;
    }
    let en_3d = || {
        if let Some(v) = &voile {
            v.montrer();
        }
    };
    let camera = || camera.clone().or_else(trouver_camera).ok_or("caméra des yeux introuvable (essaie --camera)");
    if commande == "suivre" && a_blanc {
        return suivre(None, &camera()?, duree, avance / 1000.0, || ());
    }
    let nom = match port {
        Some(p) => p,
        None => trouver_port()?,
    };
    let mut puce = ouvrir(&nom)?;
    match commande.as_str() {
        "etat" => println!("{nom} : {:?}", puce.mode()?),
        "suivre" | "bascule" | "fenetre" | "couches" => {
            let nom_camera = camera()?;
            println!("{nom} : passage en 3D avec suivi des yeux");
            let resultat = suivre(Some(&mut puce), &nom_camera, duree, avance / 1000.0, en_3d);
            // Toujours tenter de rendre un écran normal, même après une erreur.
            let retour = puce.passer_en_2d();
            resultat?;
            retour?;
            println!("retour en 2D");
        }
        "2d" => {
            puce.passer_en_2d()?;
            println!("{nom} : 2D");
        }
        _ => {
            println!("{nom} : passage en 3D");
            let resultat = montrer(&mut puce, duree, decalage, balayage);
            // Toujours tenter de rendre un écran normal, même après une erreur.
            let retour = puce.passer_en_2d();
            let envois = resultat?;
            retour?;
            println!("{envois} positions envoyées en {duree} s, retour en 2D");
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = lancer() {
        eprintln!("Erreur : {e}");
        if matches!(env::args().nth(1).as_deref(), Some("bascule" | "fenetre" | "couches")) {
            // Lancé par un raccourci, personne ne voit le terminal.
            bascule::prevenir(&e.to_string());
        }
        process::exit(1);
    }
}
