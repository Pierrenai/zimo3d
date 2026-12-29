//! Dans la fenêtre choisie, chaque œil reçoit sa moitié de l'image côte à côte.
#![cfg(target_os = "linux")]
use zimo3d::fenetre::{recul, Cadre};

const FENETRE: Cadre = Cadre { x: 2700.0, y: 400.0, l: 1920.0, h: 1080.0 };

#[test]
fn les_deux_moities_couvrent_la_fenetre_sans_se_chevaucher() {
    let (g, d) = (FENETRE.moitie(0), FENETRE.moitie(1));
    assert_eq!(g, Cadre { x: 2700.0, y: 400.0, l: 960.0, h: 1080.0 });
    assert_eq!(d, Cadre { x: 3660.0, y: 400.0, l: 960.0, h: 1080.0 });
    assert!(!g.touche(&d));
}

#[test]
fn reconnait_une_fenetre_posee_sur_le_zimo() {
    let zimo = Cadre { x: 1920.0, y: 0.0, l: 3840.0, h: 2160.0 };
    assert!(FENETRE.touche(&zimo));
    // À cheval sur les deux écrans : elle compte.
    assert!(Cadre { x: 1800.0, ..FENETRE }.touche(&zimo));
    // Collée au bord, mais sur l'autre écran : non.
    assert!(!Cadre { x: 0.0, ..FENETRE }.touche(&zimo));
}

#[test]
fn une_fenetre_derriere_l_ecran_est_vue_plus_a_droite_par_l_oeil_droit() {
    let (g, d) = (FENETRE.vu_par(0, 38.0), FENETRE.vu_par(1, 38.0));
    assert_eq!((g.x, d.x), (2681.0, 2719.0));
    // Devant l'écran, c'est l'inverse : les regards se croisent.
    assert!(FENETRE.vu_par(0, -14.0).x > FENETRE.vu_par(1, -14.0).x);
    assert_eq!(FENETRE.vu_par(0, 0.0), FENETRE);
}

#[test]
fn chaque_couche_est_derriere_la_precedente_sans_depasser_le_confort() {
    let r: Vec<f32> = (0..20).map(recul).collect();
    assert!(r[0] < 0.0, "la fenêtre active sort de l'écran");
    assert!(r[0] < r[1] && r[1] < r[2]);
    assert!(r.windows(2).all(|p| p[0] <= p[1]));
    assert!(r.iter().all(|x| x.abs() < 38.0));
}

#[test]
fn la_bordure_invisible_d_une_fenetre_est_retiree() {
    let cadre = Cadre { x: 2690.0, y: 390.0, l: 1940.0, h: 1100.0 };
    assert_eq!(cadre.commun(&FENETRE), FENETRE);
    assert_eq!(FENETRE.commun(&cadre), FENETRE);
}
