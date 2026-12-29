# Installation sous Linux

> Compilation, caméra et suivi vérifiés sous Linux Mint 22.2. Le passage en 3D n'y a **pas encore** réussi : il manquait
> l'initialisation de l'adaptateur USB, ajoutée depuis et vérifiée sous Windows seulement.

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

## Si ça bloque

| Message ou symptôme | À regarder |
|---|---|
| ordre [56, BA, ..] refusé (réponse 00) | version trop ancienne : `git pull`, puis recompiler |
| écran introuvable en USB | `lsusb` doit montrer `303a:4001` |
| Permission denied | étape 3, ou `ls -l /dev/ttyACM*` |
| caméra des yeux introuvable | `v4l2-ctl --list-devices` ; sinon `--camera /dev/videoN` |
| aucune image de la caméra | `v4l2-ctl -d /dev/videoN --list-formats-ext` doit proposer MJPG 1280x400 |
