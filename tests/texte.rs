//! La taille du texte relue dans la note doit être sûre avant d'être remise au bureau.
use zimo3d::texte::lire_taille;

#[test]
fn relit_la_taille_ecrite_par_gsettings() {
    assert_eq!(lire_taille("1.0\n"), Some(1.0));
    assert_eq!(lire_taille("1.25"), Some(1.25));
}

#[test]
fn refuse_une_note_abimee() {
    for t in ["", "abc", "0", "-1", "40", "NaN", "inf"] {
        assert_eq!(lire_taille(t), None, "{t}");
    }
}
