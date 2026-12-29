//! Sous Linux, une caméra USB crée plusieurs /dev/videoN : on choisit la bonne d'après /sys.
use std::{env, fs, path::PathBuf, process};
use zimo3d::camera::chercher_video;

fn faux_sys(nom: &str, cameras: &[(&str, &str, &str)]) -> PathBuf {
    let racine = env::temp_dir().join(format!("zimo3d-{}-{nom}", process::id()));
    for (video, nom, index) in cameras {
        let d = racine.join(video);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("name"), format!("{nom}\n")).unwrap();
        fs::write(d.join("index"), format!("{index}\n")).unwrap();
    }
    racine
}

#[test]
fn trouve_la_camera_des_yeux_parmi_les_autres() {
    let r = faux_sys(
        "plusieurs",
        &[
            ("video0", "HD Webcam: HD Webcam", "0"),
            // Le second nœud de la même caméra ne donne que des métadonnées.
            ("video2", "ZLFD eyetracking camera: ZLFD ey", "1"),
            ("video3", "ZLFD eyetracking camera: ZLFD ey", "0"),
            ("video4", "Zimo web camera: Zimo web camera", "0"),
        ],
    );
    assert_eq!(chercher_video(&r).as_deref(), Some("/dev/video3"));
    fs::remove_dir_all(r).unwrap();
}

#[test]
fn rien_si_l_ecran_n_est_pas_branche() {
    let r = faux_sys("absente", &[("video0", "HD Webcam: HD Webcam", "0")]);
    assert_eq!(chercher_video(&r), None);
    assert_eq!(chercher_video(&r.join("inexistant")), None);
    fs::remove_dir_all(r).unwrap();
}
