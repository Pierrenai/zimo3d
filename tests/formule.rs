//! Mesures du 29/12/2026 (mesures/tete.csv et puce.pcap) : position de la tête en cm,
//! puis ce que le service Zondision envoyait à la puce au même instant.
use zimo3d::reglages;

const MESURES: &[(f64, f64, f64, u8, u16, u16)] = &[
    (9.40, 4.39, 114.98, 24, 0x13C7, 0x9880),
    (8.57, 4.38, 114.76, 23, 0x13C7, 0x9880),
    (4.97, 4.56, 113.53, 19, 0x13C7, 0x9880),
    (-14.11, 3.48, 121.78, 24, 0x13C5, 0x9881),
    (-31.96, 3.20, 120.53, 4, 0x13C5, 0x9881),
    (-20.13, 5.02, 117.12, 18, 0x13C6, 0x9881),
    (24.39, 6.38, 111.79, 15, 0x13C8, 0x9880),
    (41.88, 3.97, 109.77, 8, 0x13C9, 0x987F),
    (22.59, 7.01, 110.42, 13, 0x13C8, 0x987F),
    (2.15, 4.19, 121.78, 15, 0x13C5, 0x9881),
    (2.09, 8.30, 74.87, 19, 0x13DB, 0x9875),
    (1.24, 3.98, 45.24, 18, 0x1400, 0x985F),
    (0.97, 6.25, 123.28, 14, 0x13C4, 0x9882),
    (1.83, 4.03, 150.48, 14, 0x13BE, 0x9885),
    (1.53, 7.17, 91.83, 16, 0x13D0, 0x987B),
];

#[test]
fn la_formule_retrouve_les_valeurs_du_service_a_un_cran_pres() {
    for &(x, y, z, decalage, a, b) in MESURES {
        let (m, d) = reglages(x, y, z).unwrap();
        let ecart = (d as i32 - decalage as i32).rem_euclid(28);
        assert!(ecart.min(28 - ecart) <= 1, "({x}, {y}, {z}) : {d} au lieu de {decalage}");
        let (ma, mb) = (u16::from_be_bytes([m[0], m[1]]), u16::from_be_bytes([m[2], m[3]]));
        assert!(ma.abs_diff(a) <= 1 && mb.abs_diff(b) <= 1, "({x}, {y}, {z}) : {ma:04X} {mb:04X}");
    }
}

#[test]
fn le_decalage_reste_toujours_entre_0_et_27() {
    for i in -600..600 {
        assert!(reglages(i as f64 / 10.0, 5.0, 100.0).unwrap().1 <= 27);
    }
}

#[test]
fn position_hors_de_la_zone_mesuree_refusee() {
    // Mesuré de 44 à 152 cm : on n'extrapole pas vers des réglages jamais vus.
    for z in [0.0, -50.0, 30.0, 200.0, f64::NAN] {
        assert!(reglages(0.0, 0.0, z).is_none(), "z = {z}");
    }
    assert!(reglages(f64::NAN, 0.0, 100.0).is_none());
}
