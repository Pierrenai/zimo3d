//! Tire d'une capture USBPcap les images de la caméra (images.mjpeg + images.csv)
//! et les réglages envoyés à la puce (puce.csv). Usage : extraire_usb capture.pcap dossier
use std::fmt::Write as _;
use std::{env, fs};

fn main() {
    let a: Vec<String> = env::args().collect();
    let b = fs::read(&a[1]).unwrap();
    let u32le = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize;
    let (mut mjpeg, mut images, mut puce) = (vec![], String::from("t,octets\n"), String::from("t,decalage,a,b\n"));
    let (mut melange, mut courante, mut fid, mut debut) = ((0, 0), Vec::<u8>::new(), 2u8, 0.0);
    let (mut n, mut rejets, mut tronques) = (0, 0, 0);
    let mut o = 24;
    while o + 16 <= b.len() {
        let t = u32le(o) as f64 + u32le(o + 4) as f64 / 1e6;
        let (pris, total) = (u32le(o + 8), u32le(o + 12));
        o += 16;
        if o + pris > b.len() {
            break;
        }
        let (p, fin) = (o, o + pris);
        o = fin;
        tronques += (pris < total) as u32;
        let entete = b[p] as usize | (b[p + 1] as usize) << 8;
        let (sortant, genre) = (b[p + 21] & 0x80 == 0, b[p + 22]);
        let donnees = p + entete.min(pris);
        if genre == 3 && sortant {
            match &b[donnees..fin] {
                [0x56, 0xBA, 0xF4, 0xC8, 4, r @ ..] if r.len() == 4 => {
                    melange = (u16::from_be_bytes([r[0], r[1]]), u16::from_be_bytes([r[2], r[3]]))
                }
                [0x56, 0xBA, 0xF4, 0x47, 2, d, _] => writeln!(puce, "{t:.6},{d},{},{}", melange.0, melange.1).unwrap(),
                _ => {}
            }
        } else if genre == 0 && !sortant && donnees < fin {
            for k in 0..u32le(p + 31) {
                let q = p + 39 + 12 * k;
                let (dep, long) = (donnees + u32le(q), u32le(q + 4));
                if long < 2 || dep + long > fin || u32le(q + 8) != 0 {
                    continue;
                }
                let m = &b[dep..dep + long];
                let tete = m[0] as usize;
                // En-tête vidéo USB : 2 à 12 octets, bit 7 du second toujours à 1.
                if !(2..=12).contains(&tete) || tete > long || m[1] & 0x80 == 0 {
                    continue;
                }
                if m[1] & 1 != fid {
                    if courante.starts_with(&[0xFF, 0xD8]) {
                        writeln!(images, "{debut:.6},{}", courante.len()).unwrap();
                        mjpeg.extend_from_slice(&courante);
                        n += 1;
                    } else if !courante.is_empty() {
                        rejets += 1;
                    }
                    courante.clear();
                    fid = m[1] & 1;
                    debut = t;
                }
                courante.extend_from_slice(&m[tete..]);
            }
        }
    }
    println!("{n} images, {rejets} rejetées, {tronques} paquets tronqués, {} réglages", puce.lines().count() - 1);
    fs::write(format!("{}/images.mjpeg", a[2]), mjpeg).unwrap();
    fs::write(format!("{}/images.csv", a[2]), images).unwrap();
    fs::write(format!("{}/puce.csv", a[2]), puce).unwrap();
}
