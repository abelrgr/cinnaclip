#!/usr/bin/env python3
"""Stand-in for "some other app" in the tests: a window with a text entry; Enter prints it and quits.

  entry.py TITLE      WM_CLASS is always "testentry"

Not zenity: from version 4 it uses GTK4, which starts slowly without a GPU (CI) and reports its text
cursor differently through AT-SPI.
"""
import sys

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import GLib, Gtk  # noqa: E402

GLib.set_prgname("testentry")


def done(entry):
    print(entry.get_text(), flush=True)
    Gtk.main_quit()


entry = Gtk.Entry(width_chars=30, margin=24)
entry.connect("activate", done)
win = Gtk.Window(title=sys.argv[1])
win.connect("destroy", Gtk.main_quit)
win.add(entry)
win.show_all()
Gtk.main()
