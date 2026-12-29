//! Lit sur l'entrée standard des images grises 1280x400 (deux vues), écrit les yeux trouvés.
//! Usage : ffmpeg ... -pix_fmt gray -f rawvideo - | mesurer_yeux images.csv yeux.csv
use std::{env, fmt::Write as _, fs, io::Read, thread};
use zimo3d::yeux::{Detecteur, Yeux};

const COTE: usize = 128;

fn main() {
    let a: Vec<String> = env::args().collect();
    let temps: Vec<String> = fs::read_to_string(&a[1]).unwrap().lines().skip(1).map(|l| l.split(',').next().unwrap().into()).collect();
    let (entier, fenetre) = (Detecteur::new(640, 416).unwrap(), Detecteur::new(COTE, COTE).unwrap());
    let mut image = vec![0u8; 1280 * 400];
    let mut avant: [Option<Yeux>; 2] = [None, None];
    let mut sortie = String::from("t,ax1,ay1,bx1,by1,s1,ax2,ay2,bx2,by2,s2\n");
    let (mut n, mut trouves, mut complets) = (0, 0, 0);
    let mut entree = std::io::stdin().lock();
    while entree.read_exact(&mut image).is_ok() {
        n += 1;
        if n % 2 == 0 {
            continue;
        }
        let vue = |k: usize| {
            let im = &image[640 * k..];
            if let Some(y) = avant[k] {
                let coin = (y.milieu().0 as i32 - COTE as i32 / 2, y.milieu().1 as i32 - COTE as i32 / 2);
                if let Some(y) = fenetre.chercher(im, 1280, (640, 400), coin, 0.5).unwrap() {
                    return (Some(y), 0);
                }
            }
            (entier.chercher(im, 1280, (640, 400), (0, 0), 0.5).unwrap(), 1)
        };
        let (g, d) = thread::scope(|s| {
            let g = s.spawn(|| vue(0));
            let d = vue(1);
            (g.join().unwrap(), d)
        });
        complets += g.1 + d.1;
        avant = [g.0, d.0];
        if let (Some(g), Some(d)) = (g.0, d.0) {
            trouves += 1;
            writeln!(
                sortie,
                "{},{:.3},{:.3},{:.3},{:.3},{:.2},{:.3},{:.3},{:.3},{:.3},{:.2}",
                temps[n - 1], g.a.0, g.a.1, g.b.0, g.b.1, g.score, d.a.0, d.a.1, d.b.0, d.b.1, d.score
            )
            .unwrap();
        }
    }
    println!("{n} images lues, {trouves} avec les yeux dans les deux vues, {complets} recherches complètes");
    fs::write(&a[2], sortie).unwrap();
}
