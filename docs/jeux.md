# La 3D dans les jeux

`zimo3d` s'occupe de l'écran, pas du jeu : il faut que le jeu affiche une image **côte à côte** en 3840x2160.
Pour un jeu qui ne sait pas le faire, on peut essayer [ReShade](https://reshade.me) avec
[SuperDepth3D](https://github.com/BlueSkyDefender/Depth3D), qui fabrique la deuxième vue.

## Essai avec Cyberpunk 2077

Fait le 29/12/2026 sous Linux Mint 22.2 : Steam, Proton Experimental, RTX 4070 portable, ReShade 6.9.1 standard.
**L'image côte à côte marche et reste confortable, mais il n'y a presque pas de vraie profondeur** (voir plus bas).

1. Fermer le jeu et sauvegarder ce qu'on remplace.
2. Dans `Cyberpunk 2077/bin/x64` : `ReShade64.dll` renommé en `dxgi.dll`, et dans `reshade-shaders/Shaders` les fichiers
   `SuperDepth3D.fx`, `Overwatch.fxh`, `Sentinel.fxh`, `AXAA.fxh`, plus `ReShade.fxh` et `ReShadeUI.fxh`.
3. Dans `system32` du préfixe Proton : la vraie `d3dcompiler_47.dll` de Microsoft (le lanceur de CD Projekt en
   installe une). On n'a pas essayé avec celle de Proton.
4. Dans le jeu : 3840x2160 sans bordure sur le ZIMO. Couper la génération d'images, le flou de mouvement, la
   profondeur de champ, le grain et l'aberration chromatique.
5. Dans ReShade (touche Début) : activer SuperDepth3D, « 3D Display Modes » sur « Side by Side » et
   **« Depth Adjustment » à 18**.
6. Alt+Q pour allumer l'écran en 3D.

## Ce qu'on a appris

| Constat | Mesure |
|---|---|
| Réglage par défaut (50) : on louche, on voit double | 16 mm d'écart entre les deux vues, 1,45° à 65 cm |
| « Depth Adjustment » à 18 : confortable | 6 mm, 0,53° |
| Le près et le loin ont presque le même écart | 7 et 8 pixels, sur une capture réduite à 1600 de large |
| Processeur chargé : le suivi des yeux ralentit | recherche dans une petite zone : 9 ms au repos, 30 ms chargé, 21 ms en priorité |

Le troisième point veut dire que l'effet ne reçoit sans doute pas la profondeur du jeu : l'image est posée à plat, un peu
derrière l'écran. Piste non essayée : la version de ReShade avec « full add-on support », prévue pour les jeux solo.

## Attention

- **Jamais dans un jeu en ligne avec anti-triche** : risque de bannissement.
- SuperDepth3D n'est pas libre : usage personnel, pas de redistribution. Il n'est donc pas fourni ici.
- Éteindre la 3D quand le jeu n'affiche qu'une seule image (certains menus).
