#!/usr/bin/env python3
"""Stand-in for an app that copies text with formatting: offers it as HTML (in UTF-16, like Firefox)
and as plain text until it is closed.

  rich.py TEXT HTML
"""
import sys

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, Gtk  # noqa: E402

text, html = sys.argv[1:3]
# PyGObject has no Clipboard.set_with_data: the selection is served from a widget.
widget = Gtk.Invisible()
for i, target in enumerate(["text/html", "UTF8_STRING"]):
    Gtk.selection_add_target(widget, Gdk.SELECTION_CLIPBOARD, Gdk.Atom.intern(target, False), i)


def serve(_widget, data, info, _time):
    if info == 0:
        data.set(Gdk.Atom.intern("text/html", False), 8, html.encode("utf-16"))
    else:
        data.set_text(text, -1)


widget.connect("selection-get", serve)
widget.connect("selection-clear-event", lambda *_: Gtk.main_quit())
Gtk.selection_owner_set(widget, Gdk.SELECTION_CLIPBOARD, Gdk.CURRENT_TIME)
Gtk.main()
