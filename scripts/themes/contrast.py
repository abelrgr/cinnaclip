#!/usr/bin/env python3
"""Contraste (WCAG 2.1) de los textos y marcas de Canela con un tema GTK3.

Uso: contrast.py TEMA [src/ui/mod.rs]
Lee los colores con nombre del tema (theme_fg_color, theme_base_color, …) y les aplica las
opacidades del CSS de Canela y su paleta de etiquetas (clara u oscura, como hace theme.rs),
leídas de src/ui/mod.rs. Imprime una tabla y sale con código 1 si algo no llega al mínimo:
texto 4,5:1 (AA); números de fila y marcas de etiqueta 3:1 (AA para elementos no textuales).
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


# Un widget cualquiera dentro de una ventana para que el contexto de estilo tenga el tema.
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
    sys.exit(f"{theme}: el tema no define los colores con nombre esperados")

st, ix = opacity("status", 1.0), opacity("idx", 1.0)
# La fila seleccionada es una mezcla del fondo con el color de acento, con el texto normal.
m = re.search(r"clip-row:selected \{ background: mix\([^)]*, ([0-9.]+)\)", css)
k = float(m.group(1)) if m else sys.exit("no encuentro la mezcla de .clip-row:selected")
sel = tuple(base[i] * (1 - k) + sel_bg[i] * k for i in range(3)) + (1.0,)
dark = lum(base) < 0.18  # mismo umbral que theme::is_dark
rows = [
    # (qué, contraste, mínimo)
    ("texto de fila", ratio(fg, base), 4.5),
    (f"subtítulo de fila (.status {st})", ratio(over(fg, base, st), base), 4.5),
    (f"barra de estado (.status {st})", ratio(over(win_fg, bg, st), bg), 4.5),
    (f"número de fila (.idx {ix})", ratio(over(fg, base, ix), base), 3.0),
    ("fila seleccionada: texto", ratio(fg, sel), 4.5),
    (f"fila seleccionada: subtítulo ({st})", ratio(over(fg, sel, st), sel), 4.5),
    (f"fila seleccionada: número ({ix})", ratio(over(fg, sel, ix), sel), 3.0),
    # Texto sobre el color de acento: lo define el tema y lo comparten todas las apps.
    ("filtro activo: texto (del tema)", ratio(sel_fg, sel_bg), 0),
]
for n, h in tag_colors(dark):
    rows.append((f"etiqueta {n} ({h}) sobre la lista", ratio(hexrgb(h), base), 3.0))
    # El nombre del color va escrito al lado: el punto no es la única señal.
    rows.append((f"etiqueta {n} en la fila seleccionada", ratio(hexrgb(h), sel), 2.0))

fails = 0
print(f"{theme} ({'oscuro' if dark else 'claro'}): base {base[:3]}")
for what, r, minimum in rows:
    ok = r >= minimum
    fails += not ok
    print(f"  {'✓' if ok else '✗'} {what:<42} {r:5.2f}:1  (mín. {minimum:.2f})")
sys.exit(1 if fails else 0)
