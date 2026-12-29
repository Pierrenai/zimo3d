#!/usr/bin/python3
"""Bouton près de l'horloge : un clic allume ou éteint la 3D (même effet que Alt+Q)."""
import os
from pathlib import Path

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("XApp", "1.0")
from gi.repository import GLib, Gtk, XApp

PROGRAMME = Path.home() / ".local/bin/zimo3d"
NUMERO = Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp")) / "zimo3d.pid"


def allumee():
    """Lit le numéro sans toucher au verrou : le prendre, même un instant, gênerait la bascule."""
    try:
        numero = int(NUMERO.read_text())
        return Path(f"/proc/{numero}/comm").read_text().strip() == "zimo3d"
    except (OSError, ValueError):
        return False


class Bouton:
    def __init__(self):
        self.icone = XApp.StatusIcon()
        self.icone.set_name("zimo3d")
        self.icone.set_icon_name("video-display-symbolic")
        menu = Gtk.Menu()
        quitter = Gtk.MenuItem(label="Enlever ce bouton")
        quitter.connect("activate", lambda *_: Gtk.main_quit())
        menu.append(quitter)
        menu.show_all()
        self.icone.set_secondary_menu(menu)
        self.icone.connect("activate", self.clic)
        self.etat = None
        self.rafraichir()
        GLib.timeout_add(500, self.rafraichir)

    def clic(self, _icone, bouton, _heure):
        if bouton == 1:
            GLib.spawn_async([str(PROGRAMME), "bascule"], flags=GLib.SpawnFlags.STDOUT_TO_DEV_NULL)

    def rafraichir(self):
        etat = allumee()
        if etat != self.etat:
            self.etat = etat
            self.icone.set_label("3D" if etat else "2D")
            self.icone.set_tooltip_text("ZIMO en 3D : clic pour éteindre" if etat else "ZIMO en 2D : clic pour la 3D")
        return True


Bouton()
Gtk.main()
