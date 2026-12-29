# Protocole de l'écran ZIMO M1

Relevé en observant le trafic USB. Aucun code du fabricant n'a été copié.

## Appareils USB
| Identifiant | Rôle |
|---|---|
| `303A:4001` | puce 3D, port série (`COMx`, `/dev/ttyACMx`) |
| `1BCF:0001` | caméra des yeux, double : MJPEG 1280x400 (2 x 640x400) à 120 images/s |
| `1BCF:0002` | webcam ordinaire, non utilisée |

## Initialisation
À faire une fois après chaque mise sous tension de l'écran (`zimo3d` la refait à chaque ouverture du port) :

| Envoyé | Réponse | Sens |
|---|---|---|
| `5A 01` | `07 02 40` | module USB-ISS (07), version 2, mode 40 |
| `5A 02 40 00` | `FF 00` | régler le mode I2C 40, broches à 00 |

Sans elle, l'adaptateur répond `00` à tous les ordres `56 ..`. Vérifié en coupant l'alimentation de l'écran
40 secondes : échec sans l'initialisation, succès avec.

## Ordres
Format USB-ISS (USB vers I2C), adresse I2C `BA` en écriture et `BB` en lecture, registres sur 2 octets.

- écrire : `56 BA <registre> <n> <données>`, réponse `FF` si accepté ;
- lire : `56 BB <registre> 03`, trois octets rendus, la valeur est le dernier.

| Registre | Valeurs vues | Sens |
|---|---|---|
| `FFF8` | `01` 3D, `03` 2D, `FF` pendant environ 0,2 s | mode (sûr) |
| `F447` | 0 à 27, puis `00` | décalage des vues (sûr) |
| `F4C8` | deux nombres de 16 bits | mélange, dépend surtout de la distance (sûr) |
| `F92D` | `FF` en 3D, `FD` en 2D | inconnu |
| `F44A` | `00` après le passage en 3D | inconnu |
| `0000` puis `FFFF` | `4B` puis `00` avant, `01` puis `B4` après | ouvrir / fermer l'accès (probable) |

Les séquences complètes sont dans `tests/capture.rs`. Le logiciel du fabricant envoie aussi
`90 99 12 08` et `39 9A 13 09` toutes les 0,54 s ; leur rôle est inconnu et `zimo3d` ne les envoie pas.

## Des yeux aux réglages
`x`, `y` : milieu des yeux, moyenne des deux vues, en pixels depuis le centre d'une vue.
`e` : écart horizontal entre les deux vues, en pixels (grand = proche).

    décalage  = -0,300717·x - 0,082717·y + 0,13431·e + 5,4509     (modulo 28)
    mélange 1 =  0,002327·x + 0,142757·y + 0,74915·e + 5024,8138  (borné à 5054..5123)
    mélange 2 = 39061,642 - 2474,352 · (mélange 1 - 5025,756) / 4265,06

Contrôle sur des moments non utilisés pour le calcul, avec 30 ms d'anticipation :
écart médian 0,30 cran, 95 % sous 0,86, maximum 1,85.

## Refaire la mesure sur un autre écran
Capturer avec USBPcap la puce et la caméra pendant que le logiciel du fabricant tourne, puis
`examples/extraire_usb.rs` (images et réglages) et `examples/mesurer_yeux.rs` (position des yeux).
La capture contient des images du visage : l'effacer ensuite.
