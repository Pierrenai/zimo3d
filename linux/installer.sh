#!/bin/sh
# Installe zimo3d pour l'utilisateur : commande, bouton près de l'horloge, raccourcis (Cinnamon) :
# Alt+Q pour tout l'écran, Alt+Maj+Q pour la fenêtre active, Alt+Maj+B pour le bureau en couches.
# Sans sudo. Relancer ce script met tout à jour. « installer.sh --enlever » défait tout.
set -eu
ici=$(cd "$(dirname "$0")/.." && pwd)
bin="$HOME/.local/bin"
partage="$HOME/.local/share/zimo3d"
demarrage="$HOME/.config/autostart/zimo3d-bouton.desktop"
schema=org.cinnamon.desktop.keybindings
base=/org/cinnamon/desktop/keybindings/custom-keybindings

raccourci() { gsettings "$1" "$schema.custom-keybinding:$base/$2/" "$3" ${4+"$4"}; }
cinnamon() { gsettings list-schemas 2>/dev/null | grep -qx "$schema"; }
liste() { gsettings get "$schema" custom-list | grep -o "'[^']*'" | tr -d "'" | grep -v '^__dummy__$' || true; }
ecrire_liste() { gsettings set "$schema" custom-list "[$(sed "/^\$/d;s/.*/'&'/" | paste -sd, -)]"; }
les_notres() { for c in $(liste); do case $(raccourci get "$c" command) in *"zimo3d $1"*) echo "$c";; esac; done; }
ajouter() { # nom, commande, touches
    [ -z "$(les_notres "$2")" ] || return 0
    n=0
    while liste | grep -qx "custom$n"; do n=$((n + 1)); done
    raccourci set "custom$n" name "$1"
    raccourci set "custom$n" command "$bin/zimo3d $2"
    raccourci set "custom$n" binding "['$3']"
    { liste; echo "custom$n"; } | ecrire_liste
}

pkill -f "$partage/zimo3d-bouton.py" || true

if [ "${1-}" = --enlever ]; then
    if cinnamon; then
        for c in $(les_notres ""); do
            liste | grep -vx "$c" | ecrire_liste
            gsettings reset-recursively "$schema.custom-keybinding:$base/$c/"
        done
    fi
    rm -f "$bin/zimo3d" "$partage/zimo3d-bouton.py" "$demarrage"
    echo "zimo3d enlevé (les droits udev restent)."
    exit
fi

mkdir -p "$bin" "$partage" "$(dirname "$demarrage")"
install -m 755 "$ici/target/release/zimo3d" "$bin/zimo3d"
install -m 755 "$ici/linux/zimo3d-bouton.py" "$partage/zimo3d-bouton.py"
cat > "$demarrage" <<FIN
[Desktop Entry]
Type=Application
Name=Bouton ZIMO 3D
Comment=Allume ou éteint la 3D de l'écran ZIMO
Exec=$partage/zimo3d-bouton.py
Icon=video-display
X-GNOME-Autostart-enabled=true
FIN

if cinnamon; then
    ajouter "ZIMO 3D" bascule "<Alt>q"
    ajouter "ZIMO 3D dans la fenêtre" fenetre "<Alt><Shift>q"
    ajouter "ZIMO bureau en couches" couches "<Alt><Shift>b"
fi
setsid "$partage/zimo3d-bouton.py" >/dev/null 2>&1 &
echo "zimo3d installé : Alt+Q ou le bouton près de l'horloge, Alt+Maj+Q pour une seule fenêtre, Alt+Maj+B pour le bureau en couches."
