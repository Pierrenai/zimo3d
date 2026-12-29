# Installation sous Linux

> Essayé sur l'écran sous Linux Mint 22.2 (Cinnamon, X11, carte NVIDIA) : 3D, suivi des yeux et Alt+Q.
> La 3D en fenêtre s'affiche et suit les yeux, mais son relief reste à confirmer à l'œil.

## 1. Les outils
Debian, Ubuntu, Mint :

    sudo apt install git curl build-essential ffmpeg v4l-utils

Fedora (le `ffmpeg` complet vient de RPM Fusion ; `ffmpeg-free` devrait suffire) :

    sudo dnf install git curl gcc ffmpeg-free v4l-utils

Arch, Manjaro :

    sudo pacman -S --needed git curl base-devel ffmpeg v4l-utils

Puis Rust, 1.92 ou plus récent, si `cargo --version` ne répond pas : <https://rustup.rs>

## 2. Le programme

    git clone https://github.com/Pierrenai/zimo3d.git
    cd zimo3d
    cargo test --release --locked
    cargo build --release --locked

## 3. Les droits sur l'écran

    sudo cp linux/60-zimo3d.rules /etc/udev/rules.d/
    sudo udevadm control --reload-rules

Puis débrancher et rebrancher le câble USB de l'écran.

## 4. L'essai, dans cet ordre

    ./target/release/zimo3d etat                        # doit répondre « Plat » (2D)
    ./target/release/zimo3d suivre --a-blanc            # caméra seule, l'écran ne change pas
    ./target/release/zimo3d suivre --secondes 30        # 3D avec suivi des yeux

Pendant le dernier essai, ouvrir `docs/demos-3d.html` en plein écran (F11) sur le ZIMO, réglé en 3840x2160
**avec une échelle quelconque mais sans zoom du navigateur**. Si l'écran reste en 3D : `zimo3d 2d`.

## 5. Le bouton et les raccourcis

    ./linux/installer.sh

Sans `sudo`. À relancer après chaque nouvelle compilation ; `./linux/installer.sh --enlever` défait tout.

| Geste | Effet |
|---|---|
| **Alt+Q**, ou clic sur l'icône « 2D / 3D » près de l'horloge | allume ou éteint la 3D sur tout l'écran |
| **Alt+Maj+Q** | 3D dans la fenêtre active seulement ; le même geste, ou Alt+Q, l'éteint |
| **Alt+Maj+B**, ou clic droit sur l'icône | bureau en couches ; le même geste, ou Alt+Q, l'éteint |

Les raccourcis sont réglés pour Cinnamon. Sur un autre bureau, les créer à la main avec les commandes
`~/.local/bin/zimo3d bascule`, `~/.local/bin/zimo3d fenetre` et `~/.local/bin/zimo3d couches`.

## La 3D dans une fenêtre

La fenêtre doit être sur le ZIMO et montrer une image **côte à côte** (vidéo, jeu). Tout son contenu est partagé
en deux moitiés, sauf la barre de titre. On peut la déplacer ; la fermer ramène l'écran en 2D.

La puce ne sait pas faire la 3D sur un morceau d'écran. `zimo3d` redessine donc le bureau en double, identique
pour les deux yeux sauf dans la fenêtre choisie. Il faut X11 : Wayland n'est pas géré. Les menus et les notifications
que Cinnamon dessine lui-même peuvent ne pas apparaître sur le ZIMO pendant ce temps.

## Le bureau en couches

`zimo3d couches` garde des fenêtres plates, mais donne à chacune sa profondeur : la fenêtre active un peu devant l'écran,
les autres de plus en plus loin, le fond d'écran tout au fond. Une fenêtre qu'on passe devant avance en douceur.

En force normale, l'effet reste sous 0,5° à 65 cm, pour ne pas fatiguer les yeux. La force du relief et la taille
du texte se règlent par **clic droit sur l'icône 2D / 3D**, même pendant que les couches sont allumées. Elles sont retenues
dans `~/.config/zimo3d/reglages` ; `--relief N` et `--texte N` les remplacent pour une fois.

En 3D, chaque œil ne reçoit que 1920 colonnes sur 3840 : le petit texte devient flou. Sous Cinnamon, le texte passe donc à
150 % (réglable) tant que les couches sont allumées, **sur tous les écrans**, puis reprend sa taille. Quelques programmes, comme Steam, ont leur propre réglage et ne suivent pas. Rester en 4K :
en 2K, chaque œil n'aurait plus que 1280 colonnes. X11 seulement, comme la 3D dans une fenêtre.

## Si ça bloque

| Message ou symptôme | À regarder |
|---|---|
| ordre [56, BA, ..] refusé (réponse 00) | version trop ancienne : `git pull`, puis recompiler |
| écran introuvable en USB | `lsusb` doit montrer `303a:4001` |
| Permission denied | étape 3, ou `ls -l /dev/ttyACM*` |
| caméra des yeux introuvable | `v4l2-ctl --list-devices` ; sinon `--camera /dev/videoN` |
| aucune image de la caméra | `v4l2-ctl -d /dev/videoN --list-formats-ext` doit proposer MJPG 1280x400 |
| l'image saute ou se dédouble | le suivi des yeux prend du retard : fermer ce qui charge le processeur, baisser les réglages du jeu. `zimo3d` se rend déjà prioritaire avec systemd |
| image étrange dans un jeu | la 3D doit être éteinte quand le jeu n'affiche pas une image côte à côte (menus, effet coupé) |
