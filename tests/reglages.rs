//! Le fichier de réglages peut être abîmé ou modifié à la main : il ne doit jamais donner n'importe quoi.
use zimo3d::reglages::Reglages;

#[test]
fn lit_les_reglages_du_menu() {
    assert_eq!(Reglages::lire("texte=125\nrelief=50\n"), Reglages { texte: 125.0, relief: 50.0 });
    assert_eq!(Reglages::lire(" relief = 75 "), Reglages { relief: 75.0, ..Reglages::default() });
}

#[test]
fn garde_les_valeurs_habituelles_si_le_fichier_est_abime() {
    for t in ["", "texte", "texte=", "texte=9999\nrelief=-5", "texte=NaN\nrelief=inf", "autre=3"] {
        assert_eq!(Reglages::lire(t), Reglages::default(), "{t:?}");
    }
}
