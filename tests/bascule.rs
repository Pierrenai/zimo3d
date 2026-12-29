//! Un second lancement doit trouver le premier, sans jamais viser un autre programme.
use std::{env, fs, path::PathBuf, process};
use zimo3d::bascule::{prendre, Etat};

fn fichier(nom: &str) -> PathBuf {
    env::temp_dir().join(format!("zimo3d-bascule-{}-{nom}", process::id()))
}

#[test]
fn le_second_trouve_le_numero_du_premier() {
    let f = fichier("second");
    let Etat::Libre(premier) = prendre(&f).unwrap() else { panic!("devrait être libre") };
    assert!(matches!(prendre(&f).unwrap(), Etat::Prise(n) if n == process::id() as i32));
    drop(premier);
    assert!(matches!(prendre(&f).unwrap(), Etat::Libre(_)));
    fs::remove_file(f).unwrap();
}

#[test]
fn un_vieux_numero_sans_verrou_est_ignore() {
    // Après un plantage, le numéro reste mais le verrou est rendu.
    let f = fichier("vieux");
    fs::write(&f, "999999").unwrap();
    assert!(matches!(prendre(&f).unwrap(), Etat::Libre(_)));
    assert_eq!(fs::read_to_string(&f).unwrap(), "");
    fs::remove_file(f).unwrap();
}

#[test]
fn un_numero_dangereux_est_refuse() {
    for texte in ["", "0", "-1", "1", "abc"] {
        let f = fichier("dangereux");
        let Etat::Libre(v) = prendre(&f).unwrap() else { panic!("devrait être libre") };
        fs::write(&f, texte).unwrap();
        assert!(prendre(&f).is_err(), "accepté : {texte:?}");
        drop(v);
        fs::remove_file(f).unwrap();
    }
}
