#!/usr/bin/env python3
"""Copia un texto como lo hacen KeePassXC y otros gestores de contraseñas: además del texto,
ofrece el target `x-kde-passwordManagerHint` con el valor "secret". Sirve al portapapeles hasta
que otro lo reemplaza o pasan unos segundos.

Uso: copy-secret.py TEXTO [--no-hint]     (--no-hint: control, copia el texto sin la pista)
"""
import sys

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, GLib, Gtk  # noqa: E402

text = sys.argv[1]
hint = "--no-hint" not in sys.argv[2:]

CLIPBOARD = Gdk.Atom.intern("CLIPBOARD", False)
HINT = Gdk.Atom.intern("x-kde-passwordManagerHint", False)

# Gtk.Clipboard.set_with_data no está expuesta a Python: se usa la API de selecciones
# con un widget invisible como dueño del portapapeles.
owner = Gtk.Invisible()
owner.realize()
for name in ("UTF8_STRING", "text/plain;charset=utf-8", "text/plain", "STRING"):
    Gtk.selection_add_target(owner, CLIPBOARD, Gdk.Atom.intern(name, False), 0)
if hint:
    Gtk.selection_add_target(owner, CLIPBOARD, HINT, 1)


def on_get(_widget, selection, info, _time):
    if info == 1:
        selection.set(HINT, 8, b"secret")
    else:
        selection.set_text(text, -1)


owner.connect("selection-get", on_get)
owner.connect("selection-clear-event", lambda *_: Gtk.main_quit())
if not Gtk.selection_owner_set(owner, CLIPBOARD, Gdk.CURRENT_TIME):
    sys.exit("no se pudo tomar el portapapeles")
GLib.timeout_add_seconds(5, Gtk.main_quit)
Gtk.main()
