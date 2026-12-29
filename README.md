# zimo3d

Pilote libre pour l'écran 3D sans lunettes **Zondision ZIMO M1** (27", 4K), écrit en Rust.
Il passe l'écran en 3D et suit les yeux avec la caméra intégrée, **sans le logiciel du fabricant**.

Projet indépendant, sans lien avec Zondision.

## État

| | Windows 11 | Linux |
|---|---|---|
| Passage 2D / 3D | essayé sur l'écran | pas encore essayé sur l'écran |
| Suivi des yeux | essayé sur l'écran | caméra et calcul vérifiés, pas encore en 3D |
| Compilation et tests | 24 sur 24 | 21 sur 21 avant l'ajout de l'initialisation |

Mesuré sous Windows : environ 90 à 100 images par seconde, 11 à 14 ms de calcul par image,
0,3 cran d'écart en général (sur 28) avec le logiciel du fabricant.

## Utilisation

Il faut [Rust](https://rustup.rs) et `ffmpeg` (pour lire la caméra).

```
cargo build --release
zimo3d etat                    # 2D ou 3D ?
zimo3d suivre --secondes 30    # 3D avec suivi des yeux, puis retour en 2D
zimo3d suivre --a-blanc        # lit la caméra sans toucher à l'écran
zimo3d 2d                      # revenir en 2D
```

L'image affichée doit être en **côte à côte** : vue gauche dans la moitié gauche de l'écran, vue droite
dans la moitié droite. `docs/demos-3d.html` en donne des exemples (à ouvrir en plein écran sur le ZIMO).

- **Windows :** le service du fabricant (`3dsvr`) garde le port pour lui. Il faut l'arrêter avant.
- **Linux :** voir [docs/linux.md](docs/linux.md).

## Comment ça marche

```
caméra double ──> yeux dans chaque vue ──> position lissée et anticipée ──> 3 nombres ──> puce de l'écran
  (camera.rs)          (yeux.rs)                    (suivi.rs)                (lib.rs)
```

L'écran mélange lui-même les deux vues. Le PC lui dit seulement comment, environ 100 fois par seconde.
Les échanges et les formules sont dans [docs/protocole.md](docs/protocole.md).

## Limites

- Les coefficients viennent d'**un seul écran**. Un autre exemplaire aura sans doute besoin d'une nouvelle mesure.
- Vérifié à distance normale de bureau ; très près ou très loin, non.
- Tout l'écran passe en 3D : la 3D dans une seule fenêtre n'est pas faite.
- Le programme n'envoie que des ordres déjà observés, pour ne pas toucher aux réglages d'usine de la puce.

## Vie privée

Les images de la caméra restent en mémoire : rien n'est enregistré, rien n'est envoyé.

## Composants tiers

Modèle de détection [YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet)
(licence MIT, voir `modeles/LICENSE-yunet.txt`).
