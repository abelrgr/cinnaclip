#!/usr/bin/env python3
"""Copies a text the way KeePassXC and other password managers do: besides the text, it offers
the `x-kde-passwordManagerHint` target with the value "secret". Serves the clipboard until
someone else replaces it or a few seconds go by.

Usage: copy-secret.py TEXT [--no-hint]     (--no-hint: control, copies the text without the hint)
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

# Gtk.Clipboard.set_with_data is not exposed to Python: use the selections API with an
# invisible widget as the clipboard owner.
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
    sys.exit("could not take the clipboard")
GLib.timeout_add_seconds(5, Gtk.main_quit)
Gtk.main()
