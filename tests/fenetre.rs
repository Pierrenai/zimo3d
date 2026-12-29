//! Dans la fenêtre choisie, chaque œil reçoit sa moitié de l'image côte à côte.
#![cfg(target_os = "linux")]
use zimo3d::fenetre::Cadre;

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
