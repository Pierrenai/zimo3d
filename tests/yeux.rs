//! Lecture des sorties du modèle YuNet, sur des sorties fabriquées à la main.
use zimo3d::yeux::{lire_sorties, reduire, Sortie, Yeux};

/// Une grille 4x2 cases de 8 pixels, avec un seul visage dans la case (colonne 2, ligne 1).
fn sortie(cls: f32, obj: f32) -> Sortie {
    let mut s = Sortie { pas: 8, colonnes: 4, cls: vec![0.0; 8], obj: vec![0.0; 8], points: vec![0.0; 80] };
    let case = 6; // ligne 1, colonne 2
    s.cls[case] = cls;
    s.obj[case] = obj;
    // Œil droit de la personne puis œil gauche, en cases depuis le coin de la case.
    s.points[case * 10..case * 10 + 4].copy_from_slice(&[-0.5, 0.25, 0.5, 0.375]);
    s
}

#[test]
fn trouve_les_deux_yeux_en_pixels() {
    let y = lire_sorties(&[sortie(0.81, 1.0)], 0.6).unwrap();
    assert_eq!(y, Yeux { score: 0.9, a: (12.0, 10.0), b: (20.0, 11.0) });
}

#[test]
fn garde_le_visage_le_plus_proche_meme_moins_sur() {
    // Yeux deux fois plus écartés = visage plus proche.
    let mut proche = sortie(0.64, 1.0);
    proche.pas = 16;
    let y = lire_sorties(&[sortie(1.0, 1.0), proche], 0.6).unwrap();
    assert_eq!(y.a, (24.0, 20.0));
}

#[test]
fn entre_deux_lectures_du_meme_visage_garde_la_plus_sure() {
    let mut s = sortie(0.64, 1.0);
    // La case voisine voit le même visage, un peu moins large mais plus sûrement.
    s.cls[5] = 1.0;
    s.obj[5] = 1.0;
    s.points[50..54].copy_from_slice(&[0.55, 0.25, 1.45, 0.375]);
    assert_eq!(lire_sorties(&[s], 0.6).unwrap().score, 1.0);
}

#[test]
fn rien_si_le_score_est_trop_bas() {
    assert_eq!(lire_sorties(&[sortie(0.2, 0.5)], 0.6), None);
}

#[test]
fn reduit_une_vue_sans_melanger_avec_sa_voisine() {
    // Vue 1 noire sauf un carré de 2x2 en (10, 20), vue 2 toute blanche.
    let mut image = vec![0u8; 1280 * 400];
    for ligne in image.chunks_mut(1280) {
        ligne[640..].fill(255);
    }
    for (x, y) in [(10, 20), (11, 20), (10, 21), (11, 21)] {
        image[y * 1280 + x] = 200;
    }
    let petit = reduire(&image, 1280);
    assert_eq!(petit.len(), 320 * 200);
    assert_eq!(petit[10 * 320 + 5], 200);
    assert_eq!(petit.iter().filter(|&&p| p != 0).count(), 1);
    assert!(reduire(&image[640..], 1280).iter().all(|&p| p == 255));
}
