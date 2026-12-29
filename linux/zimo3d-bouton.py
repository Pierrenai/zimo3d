#!/usr/bin/python3
"""Bouton près de l'horloge : un clic allume ou éteint la 3D (même effet que Alt+Q).

Clic droit : bureau en couches et ses réglages, que zimo3d relit aussitôt."""
import os
from pathlib import Path

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("XApp", "1.0")
from gi.repository import Gio, GLib, Gtk, XApp

PROGRAMME = Path.home() / ".local/bin/zimo3d"
NUMERO = Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp")) / "zimo3d.pid"

REGLAGES = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config") / "zimo3d/reglages"
# Nom dans le fichier, titre du menu, choix (en %), valeur de départ.
MENUS = [
    ("texte", "Taille du texte", [(v, f"{v} %") for v in (100, 125, 150, 175, 200)], 150),
    ("relief", "Force du relief", [(50, "Douce"), (75, "Légère"), (100, "Normale"), (125, "Forte"), (150, "Très forte")], 100),
]


def lire_reglages():
    reglages = {nom: depart for nom, _, _, depart in MENUS}
    try:
        for ligne in REGLAGES.read_text().splitlines():
            nom, _, valeur = ligne.partition("=")
            if nom.strip() in reglages:
                reglages[nom.strip()] = round(float(valeur))
    except (OSError, ValueError, OverflowError):
        pass
    return reglages


def ecrire_reglages(reglages):
    """Remplace le fichier d'un coup : zimo3d peut le lire à tout moment."""
    REGLAGES.parent.mkdir(parents=True, exist_ok=True)
    neuf = REGLAGES.with_suffix(".neuf")
    neuf.write_text("".join(f"{nom}={valeur}\n" for nom, valeur in reglages.items()))
    neuf.replace(REGLAGES)


def allumee():
    """Lit le numéro sans toucher au verrou : le prendre, même un instant, gênerait la bascule."""
    try:
        numero = int(NUMERO.read_text())
        return Path(f"/proc/{numero}/comm").read_text().strip() == "zimo3d"
    except (OSError, ValueError):
        return False


def reparer_texte():
    """Après un arrêt brutal du bureau en couches, le texte est resté grand : on lui rend sa taille."""
    note = Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state") / "zimo3d-texte"
    try:
        taille = float(note.read_text())
    except (OSError, ValueError):
        return
    if not allumee() and 0.5 <= taille <= 3:
        Gio.Settings.new("org.cinnamon.desktop.interface").set_double("text-scaling-factor", taille)
        note.unlink()


class Bouton:
    def __init__(self):
        self.icone = XApp.StatusIcon()
        self.icone.set_name("zimo3d")
        self.icone.set_icon_name("video-display-symbolic")
        menu = Gtk.Menu()
        couches = Gtk.MenuItem(label="Bureau en couches (allumer ou éteindre)")
        couches.connect("activate", lambda *_: self.lancer("couches"))
        menu.append(couches)
        self.reglages = lire_reglages()
        for reglage in MENUS:
            menu.append(self.sous_menu(*reglage))
        menu.append(Gtk.SeparatorMenuItem())
        quitter = Gtk.MenuItem(label="Enlever ce bouton")
        quitter.connect("activate", lambda *_: Gtk.main_quit())
        menu.append(quitter)
        menu.show_all()
        self.icone.set_secondary_menu(menu)
        self.icone.connect("activate", self.clic)
        self.etat = None
        self.rafraichir()
        GLib.timeout_add(500, self.rafraichir)

    def sous_menu(self, nom, titre, choix, _depart):
        entree, sous, groupe = Gtk.MenuItem(label=titre), Gtk.Menu(), None
        actuel = min((v for v, _ in choix), key=lambda v: abs(v - self.reglages[nom]))
        for valeur, texte in choix:
            groupe = Gtk.RadioMenuItem.new_with_label_from_widget(groupe, texte)
            groupe.set_active(valeur == actuel)
            groupe.connect("toggled", self.choisir, nom, valeur)
            sous.append(groupe)
        entree.set_submenu(sous)
        return entree

    def choisir(self, ligne, nom, valeur):
        # GTK prévient aussi la ligne qu'on vient de quitter.
        if ligne.get_active():
            self.reglages[nom] = valeur
            ecrire_reglages(self.reglages)

    def clic(self, _icone, bouton, _heure):
        if bouton == 1:
            self.lancer("bascule")

    def lancer(self, commande):
        GLib.spawn_async([str(PROGRAMME), commande], flags=GLib.SpawnFlags.STDOUT_TO_DEV_NULL)

    def rafraichir(self):
        etat = allumee()
        if etat != self.etat:
            self.etat = etat
            self.icone.set_label("3D" if etat else "2D")
            self.icone.set_tooltip_text("ZIMO en 3D : clic pour éteindre" if etat else "ZIMO en 2D : clic pour la 3D")
        return True


reparer_texte()
Bouton()
Gtk.main()
