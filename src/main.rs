use std::time::{Duration, Instant};
use std::{env, io, process, thread};

use serialport::{ClearBuffer, SerialPort, SerialPortType};
use zimo3d::camera::{trouver_camera, Camera};
use zimo3d::suivi::Suivi;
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
    while debut.elapsed().as_secs_f64() < duree {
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
fn suivre(mut puce: Option<&mut Ecran>, camera: &str, duree: f64, avance: f64) -> Resultat<()> {
    let mut vues = Vues::new().map_err(|e| e.to_string())?;
    let mut suivi = Suivi::new(avance);
    let mut camera = Camera::ouvrir(camera)?;
    let mut image = vec![];
    // L'écran ne change que si la caméra répond.
    camera.suivante(&mut image, Duration::from_secs(6))?;
    if let Some(p) = puce.as_deref_mut() {
        p.passer_en_3d()?;
    }
    let debut = Instant::now();
    let (mut images, mut envois, mut affiche, mut retards) = (0u32, 0u32, 0.0, vec![]);
    while debut.elapsed().as_secs_f64() < duree {
        let prise = camera.suivante(&mut image, Duration::from_secs(1))?;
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
    println!("{images} images en {duree} s, yeux suivis dans {envois}, calcul et envoi : {retard:.1} ms");
    Ok(())
}

fn lancer() -> Resultat<()> {
    let mut args = env::args().skip(1);
    let commande = args.next().unwrap_or_default();
    let (mut port, mut duree, mut decalage, mut balayage) = (None, 10.0, 11u8, false);
    let (mut avance, mut camera, mut a_blanc) = (50.0, None, false);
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
            _ => return Err(format!("option inconnue : {a}\n\n{AIDE}").into()),
        }
    }
    if decalage > DECALAGE_MAX {
        return Err(format!("--decalage va de 0 à {DECALAGE_MAX}").into());
    }
    if !["etat", "3d", "2d", "suivre"].contains(&commande.as_str()) {
        println!("{AIDE}");
        return Ok(());
    }
    let camera = || camera.clone().or_else(trouver_camera).ok_or("caméra des yeux introuvable (essaie --camera)");
    if commande == "suivre" && a_blanc {
        return suivre(None, &camera()?, duree, avance / 1000.0);
    }
    let nom = match port {
        Some(p) => p,
        None => trouver_port()?,
    };
    let mut puce = ouvrir(&nom)?;
    match commande.as_str() {
        "etat" => println!("{nom} : {:?}", puce.mode()?),
        "suivre" => {
            let nom_camera = camera()?;
            println!("{nom} : passage en 3D avec suivi des yeux");
            let resultat = suivre(Some(&mut puce), &nom_camera, duree, avance / 1000.0);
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
        process::exit(1);
    }
}
