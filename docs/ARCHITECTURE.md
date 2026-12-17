# Arquitectura

## Vista general

```
 Atajo de Cinnamon (Super+V)
        │  ejecuta
        ▼
 canela --clipboard  ──D-Bus (GApplication, ~35 ms)──►  canela (proceso residente)
                                                          │
          ┌───────────────────────────────────────────────┼───────────────────────────┐
          ▼                                               ▼                           ▼
   clip.rs: escucha owner-change              ui/: ventana emergente          main.rs: acciones D-Bus
   del portapapeles X11                       (3 pestañas en un Stack)        toggle/hide/incognito/...
          │                                               │
          ▼                                               ▼
   db.rs (SQLite ~/.local/share/canela)        x11.rs: Ctrl+V simulado (XTest)
```

Un solo binario, dos papeles:
- **Instancia primaria** (`canela` sin argumentos, lanzada por autostart): crea la ventana oculta al arrancar (para que abrirla sea instantáneo), vigila el portapapeles y mantiene la BD.
- **Instancia remota** (`canela --emoji`, etc.): GApplication detecta que ya hay una primaria con el mismo `APP_ID`, le reenvía la línea de comandos por D-Bus y termina. La primaria la procesa en `handle()`.

## Flujos

### Captura del portapapeles (`clip.rs`)
1. GTK emite `owner-change` en `CLIPBOARD` cuando otra app copia algo (XFixes).
2. Si está en incógnito → nada.
3. Se piden los `TARGETS` (async). Si incluye `x-kde-passwordManagerHint` y `ignore_secrets` → nada.
4. Prioridad: `text/uri-list` o `x-special/gnome-copied-files` → **File** (solo URIs `file://`); `image/*` sin texto → **Image** (PNG en `images/`, hash de los píxeles); texto → `detect_kind` (Color › Link › Code › Text).
5. Si el texto coincide con `ignore_next` (lo copió la propia app desde emoji/caracteres) → se descarta.
6. `db.add` hace upsert por hash: si ya existía, solo sube la fecha (el elemento vuelve arriba). Luego `prune(max_history)`.
7. Si la ventana está visible, se refresca en `idle`.

### Abrir la ventana (`ui/mod.rs`)
`toggle(mode)` → si ya está visible en ese modo, se oculta; si no, `show(mode)`: limpia la búsqueda, `set_mode` (pestaña + refresh) y `present()`:
- calcula la posición (puntero o centro) y la ajusta al área de trabajo del monitor;
- `move_` antes y después de mostrar (Muffin respeta la posición pedida);
- `present_with_time(server_time)` + `_NET_ACTIVE_WINDOW` con fuente = pager, para que Muffin no bloquee el foco.

### Elegir un elemento
`activate_clip / activate_emoji / activate_char` → poner el contenido en el portapapeles (la app pasa a ser dueña; el contenido sigue disponible mientras corra) → `finish(paste)`: oculta la ventana y, si `auto_paste`, tras `paste_delay_ms` llama a `x11::send_paste`, que mira la `WM_CLASS` de la ventana activa y manda Ctrl+V o, en las terminales, la combinación de `terminal_paste` (con Shift+Insert antes copia el texto a la selección primaria).

Archivos: se publican con `x-special/gnome-copied-files` + `text/uri-list` + texto, para que Nemo los pegue como archivos.

## Modelo de datos

```sql
items(id, kind TEXT, content TEXT, hash TEXT UNIQUE, pinned INT, tag INT NULL, created INT /*ms*/)
recents(kind TEXT /*'emoji'|'char'*/, value TEXT, used INT, PRIMARY KEY(kind, value))
```
- `content`: texto; para `file`, URIs separadas por `\n`; para `image`, ruta al PNG.
- `hash`: FNV-1a 64 del contenido (`img-…` para imágenes). Deduplica.
- `tag`: 0–8 (índice en `TAG_COLORS`), NULL = sin etiqueta.
- Esquema versionado con `PRAGMA user_version` y la lista `MIGRATIONS` en `db.rs`.
- Fijados y etiquetados no cuentan para `max_history` ni se borran con `--clear`.

## Estado y concurrencia

- Todo corre en el hilo principal de GTK. El estado vive en `Rc<App>` con `Cell/RefCell`.
- Hilos extra: `chars::warm_up()` construye el índice de nombres Unicode (`OnceLock`) al arrancar, y el servicio del icono del panel (`ksni`), que manda las órdenes al hilo de GTK por `async_channel` (ADR-017).
- Señales conectadas con referencias débiles (`weak!`) para evitar ciclos.
- Si una tarea futura necesita trabajo pesado (p. ej. OCR de imágenes), hacerlo en un hilo y volver al hilo de GTK con `glib::MainContext::default().spawn_local` + `async_channel`, nunca tocando widgets desde otro hilo.

## Datos embebidos

- `data/emoji.tsv` (≈270 KB, `include_str!`): `grupo · versión · emoji · tonos · etiqueta es · términos es+en+shortcodes · etiqueta en` (la última es opcional: sin ella, el nombre en inglés cae al español). Generado desde emojibase por `tools/gen_emoji.py`. `emoji_max_version` filtra los que la fuente del sistema aún no dibuja (Mint 22 → 15.1).
- Nombres Unicode: crate `unicode_names2` (en inglés).

## Rendimiento medido (Xvfb, Ubuntu 24.04; sin volver a medir desde el Paso 0)

| | |
|---|---|
| Binario instalado (`dist`: LTO completo, sin símbolos) | ~6 MB |
| RAM residente | ~45 MB (12 MB anónima) |
| `canela --clipboard` hasta la ventana | ~35 ms |
| Tests unitarios | 26, < 0,2 s |

## Dependencias

`gtk 0.18` (GTK3), `gdkx11 0.18` (XID y hora del servidor X), `rusqlite` (SQLite embebido, `bundled`), `x11rb` (XTest, propiedades X), `unicode_names2`, `serde` + `toml`, `ksni` (icono del panel, sobre zbus con async-io) + `async-channel`.
