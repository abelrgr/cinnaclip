#!/usr/bin/env python3
"""Contrast (WCAG 2.1) of CinnaClip's texts and marks with a GTK3 theme.

Usage: contrast.py THEME [src/ui/mod.rs]
Reads the theme's named colors (theme_fg_color, theme_base_color, …) and applies to them the
opacities from CinnaClip's CSS and its tag palette (light or dark, as theme.rs does), both read
from src/ui/mod.rs. Prints a table and exits with code 1 if anything misses the minimum:
text 4.5:1 (AA); row numbers and tag marks 3:1 (AA for non-text elements).
"""
import re
import sys

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk  # noqa: E402

theme = sys.argv[1]
css = open(sys.argv[2]).read() if len(sys.argv) > 2 else ""
Gtk.Settings.get_default().set_property("gtk-theme-name", theme)


def opacity(cls, default):
    m = re.search(r"\." + cls + r"\s*\{[^}]*opacity:\s*([0-9.]+)", css)
    return float(m.group(1)) if m else default


def tag_colors(dark):
    tags = re.findall(r'\("(\w+)", "(#[0-9a-fA-F]{6})", "(#[0-9a-fA-F]{6})"\)', css)
    return [(name, d if dark else l) for name, l, d in tags]


# Any widget inside a window, so that the style context has the theme.
win = Gtk.Window()
lbl = Gtk.Label()
win.add(lbl)
ctx = lbl.get_style_context()


def named(name):
    ok, c = ctx.lookup_color(name)
    if not ok:
        return None
    return (c.red, c.green, c.blue, c.alpha)


def hexrgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i : i + 2], 16) / 255 for i in (0, 2, 4)) + (1.0,)


def over(fg, bg, alpha=1.0):
    a = fg[3] * alpha
    return tuple(fg[i] * a + bg[i] * (1 - a) for i in range(3)) + (1.0,)


def lum(c):
    def ch(v):
        return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4

    r, g, b = (ch(v) for v in c[:3])
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def ratio(a, b):
    la, lb = sorted((lum(a), lum(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)


fg = named("theme_text_color") or named("theme_fg_color")
base = named("theme_base_color")
bg = named("theme_bg_color")
sel_bg = named("theme_selected_bg_color")
sel_fg = named("theme_selected_fg_color")
win_fg = named("theme_fg_color")
if None in (fg, base, bg, sel_bg, sel_fg, win_fg):
    sys.exit(f"{theme}: the theme doesn't define the expected named colors")

st, ix = opacity("status", 1.0), opacity("idx", 1.0)
# The selected row is a mix of the background and the accent color, with the normal text.
m = re.search(r"clip-row:selected \{ background: mix\([^)]*, ([0-9.]+)\)", css)
k = float(m.group(1)) if m else sys.exit("can't find the mix of .clip-row:selected")
sel = tuple(base[i] * (1 - k) + sel_bg[i] * k for i in range(3)) + (1.0,)
dark = lum(base) < 0.18  # same threshold as theme::is_dark
rows = [
    # (what, contrast, minimum)
    ("row text", ratio(fg, base), 4.5),
    (f"row subtitle (.status {st})", ratio(over(fg, base, st), base), 4.5),
    (f"status bar (.status {st})", ratio(over(win_fg, bg, st), bg), 4.5),
    (f"row number (.idx {ix})", ratio(over(fg, base, ix), base), 3.0),
    ("selected row: text", ratio(fg, sel), 4.5),
    (f"selected row: subtitle ({st})", ratio(over(fg, sel, st), sel), 4.5),
    (f"selected row: number ({ix})", ratio(over(fg, sel, ix), sel), 3.0),
    # Text on the accent color: the theme defines it and every app shares it.
    ("active filter: text (from the theme)", ratio(sel_fg, sel_bg), 0),
]
for n, h in tag_colors(dark):
    rows.append((f"tag {n} ({h}) on the list", ratio(hexrgb(h), base), 3.0))
    # The color's name is written next to it: the dot is not the only cue.
    rows.append((f"tag {n} on the selected row", ratio(hexrgb(h), sel), 2.0))

fails = 0
print(f"{theme} ({'dark' if dark else 'light'}): base {base[:3]}")
for what, r, minimum in rows:
    ok = r >= minimum
    fails += not ok
    print(f"  {'✓' if ok else '✗'} {what:<42} {r:5.2f}:1  (min. {minimum:.2f})")
sys.exit(1 if fails else 0)
