//! Les échanges attendus viennent de captures/2026-12-29_puce-2D-3D-2D.pcap.
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use zimo3d::{Mode, Puce, MELANGE_CAPTURE};

/// Faux écran : vérifie chaque ordre reçu et donne la réponse capturée.
struct FauxEcran {
    script: VecDeque<(Vec<u8>, Vec<u8>)>,
    reponse: VecDeque<u8>,
}

fn octets(s: &str) -> Vec<u8> {
    s.split_whitespace().map(|h| u8::from_str_radix(h, 16).unwrap()).collect()
}

fn ecran(script: &[(&str, &str)]) -> Puce<FauxEcran> {
    Puce::new(FauxEcran {
        script: script.iter().map(|(e, r)| (octets(e), octets(r))).collect(),
        reponse: VecDeque::new(),
    })
}

impl Write for FauxEcran {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        assert!(self.reponse.is_empty(), "ordre envoyé avant d'avoir lu la réponse");
        let (attendu, reponse) = self.script.pop_front().unwrap_or_else(|| panic!("ordre en trop : {buf:02X?}"));
        assert_eq!(buf, attendu, "reçu {buf:02X?}, attendu {attendu:02X?}");
        self.reponse.extend(reponse);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for FauxEcran {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.reponse.is_empty() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let n = buf.len().min(self.reponse.len());
        for b in &mut buf[..n] {
            *b = self.reponse.pop_front().unwrap();
        }
        Ok(n)
    }
}

const VERS_3D: &[(&str, &str)] = &[
    ("56 BA 00 00 01 4B", "FF"),
    ("56 BB FF FF 03", "78 78 01"),
    ("56 BA FF FF 01 00", "FF"),
    ("56 BB FF FF 03", "01 01 00"),
    ("56 BB F9 2D 03", "00 00 FD"),
    ("56 BA F9 2D 01 FF", "FF"),
    ("56 BB FF F8 03", "78 78 03"),
    ("56 BA FF F8 01 01", "FF"),
    ("56 BB FF F8 03", "00 00 03"),
    ("56 BB FF F8 03", "00 00 FF"),
    ("56 BB FF F8 03", "00 00 FF"),
    ("56 BB FF F8 03", "00 00 01"),
    ("56 BA F4 4A 01 00", "FF"),
    ("64", "01"),
    ("63 03", "FF"),
    ("56 BB FF FF 03", "00 00 00"),
    ("56 BA FF FF 01 01", "FF"),
    ("56 BB FF FF 03", "00 00 01"),
    ("56 BA 00 00 01 B4", "FF"),
    // Le service rouvre l'accès aussitôt pour le suivi des yeux.
    ("56 BA 00 00 01 4B", "FF"),
    ("56 BB FF FF 03", "01 01 01"),
    ("56 BA FF FF 01 00", "FF"),
    ("56 BB FF FF 03", "01 01 00"),
];

const VERS_2D: &[(&str, &str)] = &[
    ("56 BA 00 00 01 4B", "FF"),
    ("56 BB FF FF 03", "00 00 00"),
    ("56 BA FF FF 01 00", "FF"),
    ("56 BB FF FF 03", "00 00 00"),
    ("56 BB F9 2D 03", "00 00 FF"),
    ("56 BA F9 2D 01 FD", "FF"),
    ("56 BB FF F8 03", "78 78 01"),
    ("56 BA FF F8 01 03", "FF"),
    ("56 BB FF F8 03", "00 00 01"),
    ("56 BB FF F8 03", "00 00 FF"),
    ("56 BB FF F8 03", "00 00 03"),
    ("64", "03"),
    ("63 01", "FF"),
    ("56 BB FF FF 03", "00 00 00"),
    ("56 BA FF FF 01 01", "FF"),
    ("56 BB FF FF 03", "00 00 01"),
    ("56 BA 00 00 01 B4", "FF"),
];

fn tout_joue(p: Puce<FauxEcran>) {
    assert!(p.rendre().script.is_empty(), "il manque des ordres");
}

#[test]
fn passage_en_3d_identique_a_la_capture() {
    let mut p = ecran(VERS_3D);
    p.passer_en_3d().unwrap();
    tout_joue(p);
}

#[test]
fn retour_en_2d_identique_a_la_capture() {
    let mut p = ecran(VERS_2D);
    p.passer_en_2d().unwrap();
    tout_joue(p);
}

#[test]
fn suivi_identique_a_la_capture() {
    let mut p = ecran(&[
        ("56 BB FF F8 03", "00 00 01"),
        ("56 BA F4 C8 04 13 CB 98 7E", "FF"),
        ("56 BA F4 47 02 0B 00", "FF"),
    ]);
    p.suivre(MELANGE_CAPTURE, 11).unwrap();
    tout_joue(p);
}

#[test]
fn decalage_hors_limite_refuse_sans_rien_envoyer() {
    let mut p = ecran(&[]);
    assert!(p.suivre(MELANGE_CAPTURE, 28).is_err());
}

#[test]
fn le_suivi_s_arrete_si_l_ecran_n_est_plus_en_3d() {
    let mut p = ecran(&[("56 BB FF F8 03", "00 00 03")]);
    assert!(p.suivre(MELANGE_CAPTURE, 11).is_err());
}

#[test]
fn valeur_inconnue_dans_f92d_on_n_ecrit_rien_d_autre() {
    // Après l'erreur, la seule chose permise est de refermer l'accès.
    let mut p = ecran(&[
        ("56 BA 00 00 01 4B", "FF"),
        ("56 BB FF FF 03", "00 00 01"),
        ("56 BA FF FF 01 00", "FF"),
        ("56 BB FF FF 03", "00 00 00"),
        ("56 BB F9 2D 03", "00 00 12"),
        ("56 BB FF FF 03", "00 00 00"),
        ("56 BA FF FF 01 01", "FF"),
        ("56 BB FF FF 03", "00 00 01"),
        ("56 BA 00 00 01 B4", "FF"),
    ]);
    assert!(p.passer_en_3d().is_err());
    tout_joue(p);
}

#[test]
fn ordre_refuse_par_la_puce_donne_une_erreur() {
    let mut p = ecran(&[("56 BA 00 00 01 4B", "00")]);
    assert!(p.passer_en_3d().is_err());
}

#[test]
fn ecran_muet_donne_une_erreur() {
    let mut p = ecran(&[("56 BA 00 00 01 4B", "")]);
    assert!(p.passer_en_3d().is_err());
}

#[test]
fn lire_le_mode() {
    let mut p = ecran(&[
        ("56 BA 00 00 01 4B", "FF"),
        ("56 BB FF FF 03", "00 00 01"),
        ("56 BA FF FF 01 00", "FF"),
        ("56 BB FF FF 03", "00 00 00"),
        ("56 BB FF F8 03", "00 00 03"),
        ("56 BB FF FF 03", "00 00 00"),
        ("56 BA FF FF 01 01", "FF"),
        ("56 BB FF FF 03", "00 00 01"),
        ("56 BA 00 00 01 B4", "FF"),
    ]);
    assert_eq!(p.mode().unwrap(), Mode::Plat);
    tout_joue(p);
}

// Démarrage du service du fabricant : sans ces ordres, un adaptateur qui vient
// d'être mis sous tension refuse tout échange avec la puce (réponse 00).
#[test]
fn initialisation_identique_a_la_capture() {
    let mut p = ecran(&[("5A 01", "07 02 40"), ("5A 02 40 00", "FF 00")]);
    p.initialiser().unwrap();
    tout_joue(p);
}

#[test]
fn autre_appareil_que_l_adaptateur_connu_on_ne_regle_rien() {
    let mut p = ecran(&[("5A 01", "09 02 40")]);
    assert!(p.initialiser().is_err());
    tout_joue(p);
}

#[test]
fn initialisation_refusee_donne_une_erreur() {
    let mut p = ecran(&[("5A 01", "07 02 40"), ("5A 02 40 00", "00 05")]);
    assert!(p.initialiser().is_err());
}
