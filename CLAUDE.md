# Canela — guía para agentes (Claude Code)

App nativa para **Linux Mint / Cinnamon (X11)**: historial del portapapeles, selector de emoji y mapa de caracteres. Equivale a Glyphous (extensión de GNOME Shell, que no funciona en Cinnamon). Rust + GTK3 + SQLite. Un único binario residente; las invocaciones `canela --x` se reenvían a esa instancia por D-Bus (GApplication).

Idioma del proyecto: **español** (UI, comentarios, docs, commits). Identificadores de código en inglés.

## Antes de empezar cualquier tarea

1. Lee `docs/PROGRESS.md` (estado actual y lo último que se hizo) y la fase activa en `docs/PHASES.md`.
2. Si la tarea toca algo no obvio, revisa `docs/DECISIONS.md` (no reabras decisiones sin motivo nuevo) y `docs/ARCHITECTURE.md`.
3. Para recetas concretas (nuevo tipo de elemento, nueva opción de config, nueva pestaña, nuevo atajo, migración de BD) sigue `docs/EXTENDING.md`.

## Al terminar cualquier tarea

1. `make check` debe pasar (fmt + clippy `-D warnings` + tests). Si tocaste UI, portapapeles, teclado o pegado: `make e2e` también.
2. Si agregaste lógica pura, agrega tests unitarios junto al módulo (`#[cfg(test)] mod tests`).
3. Si agregaste un flujo de usuario, agrega un paso con `check` en `scripts/e2e.sh`.
4. Actualiza `docs/PROGRESS.md` (qué se hizo, qué falta, problemas). Marca la tarea en `docs/PHASES.md`. Si tomaste una decisión de diseño, agrégala a `docs/DECISIONS.md`.
5. Si cambió algo visible para el usuario (atajo, opción, comando), actualiza `README.md`.

## Comandos

```bash
make setup        # dependencias apt + clippy/rustfmt (una vez)
make check        # fmt --check + clippy -D warnings + cargo test   ← obligatorio
make e2e          # prueba real en Xvfb: copia, busca, fija, pega, emoji, caracteres, incógnito
make dev          # corre la instancia DEV en primer plano con logs
make open-clip    # (otra terminal) abre la ventana de la instancia dev; también open-emoji / open-chars
make install      # instala la versión release para el usuario (PIDE PERMISO antes: toca atajos y autostart)
make deb          # paquete .deb (cargo-deb)
make emoji-data   # regenera data/emoji.tsv desde emojibase
```

**Instancia dev vs instalada:** las compilaciones debug usan `APP_ID = io.github.canela.Canela.Devel` y carpetas `~/.config/canela-dev`, `~/.local/share/canela-dev`. Así `cargo run` NO choca con la Canela instalada (si usaran el mismo ID, la orden se reenviaría a la instalada). Los atajos globales apuntan a la instalada; para probar la dev usa `make open-*`.

**Logs:** `crate::debug!(...)` imprime en dev siempre y en release con `CANELA_DEBUG=1`.

## Mapa del código

| Archivo | Qué hace |
|---|---|
| `src/main.rs` | IDs/constantes, `debug!`, CLI (`handle`), acciones D-Bus (`add_actions`), arranque |
| `src/ui/mod.rs` | struct `App` (todo el estado + widgets), construcción de la ventana, señales, `show/hide/toggle`, posición junto al puntero, `finish` (cerrar + pegar) |
| `src/ui/clipboard.rs` | pestaña Portapapeles: filas, menú contextual, copiar/acción por defecto, fijar/etiquetar/borrar |
| `src/ui/emoji_page.rs` | pestaña Emoji; `fill_flow` (grilla compartida con caracteres) |
| `src/ui/chars_page.rs` | pestaña Caracteres |
| `src/ui/keys.rs` | TODOS los atajos dentro de la ventana (`on_key_press`) |
| `src/clip.rs` | vigila `owner-change` del portapapeles, decide tipo (archivo/imagen/texto) y clasifica texto (`detect_kind`) |
| `src/db.rs` | SQLite: `Kind`, `Item`, `Filter`, migraciones versionadas, CRUD, recientes |
| `src/config.rs` | `Config` (TOML con `#[serde(default)]`), `try_load`/`sanitized`; también `excluded_apps` y `[shortcuts]` |
| `src/emoji.rs` | datos embebidos `data/emoji.tsv`, búsqueda es/en sin tildes, tonos |
| `src/chars.rs` | bloques Unicode, índice de nombres (perezoso), búsqueda por nombre/código |
| `src/x11.rs` | XTest (Ctrl+V simulado), clase de la ventana activa, `_NET_ACTIVE_WINDOW` |
| `src/actions.rs` | acciones personalizadas (puro): `[[actions]]`, variables, si aplican; se ejecutan sin shell en `ui/clipboard.rs::run_action` |
| `src/fuzzy.rs` | búsqueda del historial: por letras (`nucleo-matcher`) o por palabras (`search_mode`) |
| `src/i18n.rs` | idioma de la interfaz: `tr("texto en español")`, `trf!`, tabla `EN`; un test exige traducción para cada texto marcado |
| `src/caret.rs` | posición del cursor de texto de la app activa por AT-SPI (`open_at = "caret"`) |
| `src/shortcuts.rs` | atajos globales de Cinnamon con `gio::Settings` (`--setup-shortcuts`, `--remove-shortcuts`, primer arranque), detección de conflictos |
| `src/ui/prefs.rs` | ventana de preferencias (`--preferences [PÁGINA]`), atajos editables, recarga en caliente de `config.toml` (`gio::FileMonitor`) |
| `src/ui/prefs/actions_page.rs` | página Acciones: lista y formulario (comando en una línea ↔ argumentos con `actions::parse_command`/`format_command`) |
| `src/ui/tray.rs` | icono del panel (StatusNotifierItem con `ksni`, hilo propio → `async_channel` → hilo de GTK), opción `show_tray_icon` |
| `src/ui/theme.rs` | contraste WCAG, paleta de etiquetas clara/oscura según el tema, CSS de la ventana |
| `src/ui/icons.rs` | icono propio o, si no está instalado, el genérico del tema |
| `packaging/` | plantillas `.desktop.in` (`@BIN@`) e iconos SVG (`icons/hicolor`) |
| `scripts/e2e.sh` | prueba de punta a punta con asserts (bus D-Bus propio sin activación: `scripts/e2e/session-bus.conf`, ADR-013) |

## Reglas y trampas conocidas

- **GTK3, no GTK4.** GTK4 no permite mover ventanas en X11 ni `keep_above`/`skip_taskbar`, y Cinnamon/temas Mint son GTK3. Crate `gtk 0.18` (gtk3-rs): está sin mantenimiento upstream pero es estable; no migrar sin decisión explícita (ver DECISIONS).
- **API gtk-rs 0.18:** los handlers de eventos devuelven `glib::Propagation` (no `Inhibit`). `Clipboard::connect_owner_change` no existe: se usa `connect_local("owner-change", …)`.
- **Señales:** usa el macro `weak!(self, app, |args| cuerpo)` (en `ui/mod.rs`) para no crear ciclos `Rc`. Si la señal debe devolver un valor (`Propagation`), conecta a mano con `Rc::downgrade`.
- **Métodos en submódulos de `ui`**: si otro submódulo los llama, márcalos `pub(super)`.
- **Nunca abras diálogos modales ni `gtk::Menu`** en la ventana: roban el foco y la ventana se oculta (`hide_on_focus_out`). Usa `gtk::Popover`.
- **Cerrar la ventana:** usa `leave()` (devuelve el foco a la ventana de origen, ADR-029) y no `hide()`, salvo que el usuario haya ido a otra ventana.
- **Pegado con XTest:** los eventos llevan pausas de ~8 ms y flush entre cada uno; en ráfaga GTK los ignora (verificado). No quitar.
- **Lo que copia la propia app desde emoji/caracteres** se marca en `app.ignore_next` para que no entre al historial.
- **BD:** nunca edites una migración publicada en `MIGRATIONS`; agrega una nueva al final.
- **Config:** toda clave nueva necesita valor en `impl Default`; con `#[serde(default)]` los archivos viejos siguen funcionando.
- **Textos visibles:** siempre en español dentro de `tr("…")`/`trf!` con su traducción en `i18n.rs` (receta 12). Los `debug!` no se traducen.
- **Estilo:** nada de colores fijos; usa los del tema (`@theme_…`) en `CSS` (`ui/mod.rs`) y comprueba con `make themes` (ADR-026). Páginas de preferencias: `card()` + `row`/`block`.
- **Datos de emoji:** `data/emoji.tsv` es generado; no editarlo a mano (usa `make emoji-data` / `tools/gen_emoji.py`).
- No ejecutes `./install.sh`, `make install`, `./uninstall.sh`, `canela --setup-shortcuts` ni `canela --remove-shortcuts` sin pedir confirmación: modifican la sesión real del usuario. Para probar atajos usa `GSETTINGS_BACKEND=keyfile` con un HOME temporal (como `scripts/e2e.sh`).
- Wayland: fuera de alcance salvo fase específica. Todo asume X11 (`gdk::set_allowed_backends("x11")`).
