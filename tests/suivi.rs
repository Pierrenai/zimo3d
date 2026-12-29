//! Point suivi dans chaque vue, et ce que le logiciel du fabricant envoyait au même instant.
use zimo3d::suivi::Suivi;
use zimo3d::yeux::Yeux;

/// Le test n'a besoin que du milieu des yeux : leur écartement est inventé.
fn paire(v: &[f64]) -> (Yeux, Yeux) {
    let yeux = |i: usize| {
        let (x, y) = (v[i] as f32, v[i + 1] as f32);
        Yeux { score: 0.9, a: (x - 15.0, y), b: (x + 15.0, y) }
    };
    (yeux(1), yeux(3))
}

fn mesures() -> Vec<Vec<f64>> {
    include_str!("donnees/suivi.csv")
        .lines()
        .skip(1)
        .map(|l| l.split(',').map(|x| x.parse().unwrap()).collect())
        .collect()
}

#[test]
fn suit_comme_zondision() {
    let mut s = Suivi::new(0.030);
    let (mut proches, mut pire, mut n) = (0, 0, 0);
    for m in mesures() {
        let (g, d) = paire(&m);
        let (melange, decalage) = s.ajouter(m[0], &g, &d).expect("position refusée");
        let e = (decalage as i32 - m[5] as i32).rem_euclid(28);
        let e = e.min(28 - e);
        n += 1;
        proches += (e <= 1) as i32;
        pire = pire.max(e);
        let a = u16::from_be_bytes([melange[0], melange[1]]);
        let b = u16::from_be_bytes([melange[2], melange[3]]);
        assert!(a.abs_diff(m[6] as u16) <= 6 && b.abs_diff(m[7] as u16) <= 5, "t = {}", m[0]);
    }
    assert!(proches * 100 >= n * 95, "{proches} sur {n} à un cran près");
    assert!(pire <= 3, "pire écart : {pire} crans");
}

#[test]
fn refuse_deux_visages_differents() {
    let (g, mut d) = paire(&mesures()[0]);
    // La vue 2 suit quelqu'un d'autre, 150 pixels plus loin.
    d.a.0 += 150.0;
    d.b.0 += 150.0;
    assert!(Suivi::new(0.03).ajouter(0.0, &g, &d).is_none());
}

#[test]
fn repart_de_zero_apres_une_absence() {
    let m = mesures();
    let (g, d) = paire(&m[0]);
    let loin = m.iter().find(|x| x[1] - m[0][1] > 80.0).unwrap();
    let (gl, dl) = paire(loin);
    let mut s = Suivi::new(0.03);
    s.ajouter(0.0, &g, &d);
    // Deux secondes plus tard ailleurs : même résultat qu'un suivi neuf, sans élan parasite.
    assert_eq!(s.ajouter(2.0, &gl, &dl), Suivi::new(0.03).ajouter(0.0, &gl, &dl));
}
