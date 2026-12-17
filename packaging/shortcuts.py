#!/usr/bin/env python3
"""Registra (o quita) los atajos globales de Canela en Cinnamon.

Uso:  shortcuts.py install /ruta/a/canela
      shortcuts.py remove
"""
import ast
import subprocess
import sys

SCHEMA = "org.cinnamon.desktop.keybindings"
BASE = "/org/cinnamon/desktop/keybindings/custom-keybindings/"
MARK = "canela --"  # los comandos de Canela contienen esto

SHORTCUTS = [
    ("Canela: portapapeles", "--clipboard", "<Super><Shift>v"),
    ("Canela: emoji", "--emoji", "<Primary><Super>v"),
    ("Canela: mapa de caracteres", "--chars", "<Primary><Super>c"),
    ("Canela: modo incógnito", "--incognito", "<Primary><Super><Shift>v"),
]


def gs(*args):
    return subprocess.run(["gsettings", *args], capture_output=True, text=True)


def entry(name):
    return f"{SCHEMA}.custom-keybinding:{BASE}{name}/"


def current_list():
    r = gs("get", SCHEMA, "custom-list")
    if r.returncode != 0:
        return None
    raw = r.stdout.strip()
    return [] if raw.startswith("@as") else list(ast.literal_eval(raw))


def main():
    action = sys.argv[1] if len(sys.argv) > 1 else "install"
    items = current_list()
    if items is None:
        print("No se encontró Cinnamon (esquema org.cinnamon.desktop.keybindings).")
        print("Crea los atajos a mano en tu escritorio con los comandos del README.")
        return 0

    # Quitar entradas antiguas de Canela.
    keep = []
    for n in items:
        cmd = gs("get", entry(n), "command").stdout
        if MARK in cmd:
            for key in ("name", "command", "binding"):
                gs("reset", entry(n), key)
        else:
            keep.append(n)

    if action == "install":
        binary = sys.argv[2]
        used = set(keep)
        i = 0
        for title, flag, binding in SHORTCUTS:
            while f"custom{i}" in used:
                i += 1
            name = f"custom{i}"
            used.add(name)
            gs("set", entry(name), "name", title)
            gs("set", entry(name), "command", f"{binary} {flag}")
            gs("set", entry(name), "binding", f"['{binding}']")
            keep.append(name)
            print(f"  {binding:<28} {title}")

    # Volver a escribir la lista hace que Cinnamon recargue los atajos.
    gs("set", SCHEMA, "custom-list", str(keep) if keep else "@as []")
    return 0


if __name__ == "__main__":
    sys.exit(main())
