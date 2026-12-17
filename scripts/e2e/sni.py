#!/usr/bin/env python3
"""Hace de "panel" para probar el icono de Canela (StatusNotifierItem) en el bus de prueba.

  sni.py watcher ARCHIVO      StatusNotifierWatcher falso: anota en ARCHIVO cada icono registrado
                              ("bus ruta" por línea). Corre hasta que lo maten.
  sni.py prop ARCHIVO NOMBRE  imprime una propiedad del icono (IconName, Title, Id…)
  sni.py activate ARCHIVO     clic izquierdo sobre el icono
  sni.py click ARCHIVO TEXTO  elige la entrada del menú cuya etiqueta empieza por TEXTO
  sni.py menu ARCHIVO         imprime las etiquetas del menú (con [x] si está marcada)
"""
import sys

from gi.repository import Gio, GLib

WATCHER_XML = """
<node><interface name="org.kde.StatusNotifierWatcher">
  <method name="RegisterStatusNotifierItem"><arg name="service" type="s" direction="in"/></method>
  <method name="RegisterStatusNotifierHost"><arg name="service" type="s" direction="in"/></method>
  <property name="RegisteredStatusNotifierItems" type="as" access="read"/>
  <property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
  <property name="ProtocolVersion" type="i" access="read"/>
  <signal name="StatusNotifierItemRegistered"><arg type="s"/></signal>
  <signal name="StatusNotifierItemUnregistered"><arg type="s"/></signal>
  <signal name="StatusNotifierHostRegistered"/>
</interface></node>"""

bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)


def watcher(path):
    items = []
    open(path, "w").close()

    def method(conn, sender, obj, iface, name, params, inv):
        if name == "RegisterStatusNotifierItem":
            service = params.unpack()[0]
            # El servicio puede ser un nombre de bus (ruta por defecto) o una ruta (bus = quien llama).
            bus_name, obj_path = (sender, service) if service.startswith("/") else (service, "/StatusNotifierItem")
            items.append(f"{bus_name}{obj_path}")
            with open(path, "a") as f:
                f.write(f"{bus_name} {obj_path}\n")
            conn.emit_signal(None, "/StatusNotifierWatcher", "org.kde.StatusNotifierWatcher",
                             "StatusNotifierItemRegistered", GLib.Variant("(s)", (items[-1],)))
        inv.return_value(None)

    def prop(conn, sender, obj, iface, name):
        return {
            "RegisteredStatusNotifierItems": GLib.Variant("as", items),
            "IsStatusNotifierHostRegistered": GLib.Variant("b", True),
            "ProtocolVersion": GLib.Variant("i", 0),
        }[name]

    info = Gio.DBusNodeInfo.new_for_xml(WATCHER_XML).interfaces[0]
    bus.register_object("/StatusNotifierWatcher", info, method, prop, None)
    Gio.bus_own_name_on_connection(bus, "org.kde.StatusNotifierWatcher", Gio.BusNameOwnerFlags.NONE, None, None)
    GLib.MainLoop().run()


def item(path):
    lines = [l.split() for l in open(path) if l.strip()]
    if not lines:
        sys.exit("no hay ningún icono registrado")
    return lines[-1]


def call(dest, obj, iface, method, args, rtype=None):
    return bus.call_sync(dest, obj, iface, method, args, rtype, Gio.DBusCallFlags.NONE, 3000, None)


def get_prop(dest, obj, name):
    return call(dest, obj, "org.freedesktop.DBus.Properties", "Get",
                GLib.Variant("(ss)", ("org.kde.StatusNotifierItem", name))).unpack()[0]


def layout(dest, menu_path):
    r = call(dest, menu_path, "com.canonical.dbusmenu", "GetLayout", GLib.Variant("(iias)", (0, -1, []))).unpack()
    out = []

    def walk(node):
        nid, props, children = node
        if "label" in props:
            out.append((nid, props["label"].replace("_", ""), props.get("toggle-state", -1)))
        for c in children:
            walk(c)

    walk(r[1])
    return out


def main():
    cmd, path = sys.argv[1], sys.argv[2]
    if cmd == "watcher":
        return watcher(path)
    dest, obj = item(path)
    if cmd == "prop":
        print(get_prop(dest, obj, sys.argv[3]))
    elif cmd == "activate":
        call(dest, obj, "org.kde.StatusNotifierItem", "Activate", GLib.Variant("(ii)", (0, 0)))
    elif cmd in ("click", "menu"):
        entries = layout(dest, get_prop(dest, obj, "Menu"))
        if cmd == "menu":
            for _, label, state in entries:
                print(("[x] " if state == 1 else "") + label)
            return
        target = [nid for nid, label, _ in entries if label.startswith(sys.argv[3])]
        if not target:
            sys.exit(f"no hay ninguna entrada «{sys.argv[3]}»")
        call(dest, get_prop(dest, obj, "Menu"), "com.canonical.dbusmenu", "Event",
             GLib.Variant("(isvu)", (target[0], "clicked", GLib.Variant("i", 0), 0)))


if __name__ == "__main__":
    main()
