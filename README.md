# Canela

Gestor de portapapeles, selector de emoji y mapa de caracteres para **Linux Mint / Cinnamon**.
Hace lo mismo que [Glyphous](https://github.com/supSugam/glyphous) (que es una extensión de GNOME Shell y no funciona en Cinnamon), pero como app nativa en **Rust + GTK3**: un solo binario de ~6 MB, ~20 MB de RAM real (PSS) y unos 35 ms en abrir.

> "Canela" es un nombre provisional (canela = cinnamon). Para renombrarla, ver al final.

![capturas](capturas.png)

## Instalación

```bash
cd canela
./install.sh            # compila la versión release e instala para tu usuario
```

El instalador (sin root, todo en tu usuario):
- instala `build-essential pkg-config libgtk-3-dev` si faltan (pide sudo) y compila con `cargo build --release`
- copia el binario a `~/.local/bin/canela`
- crea la entrada de menú y el arranque automático al iniciar sesión
- registra los atajos en Cinnamon (Configuración → Teclado → Atajos → Personalizados). Si alguna combinación ya la usa otro atajo, no la pisa: avisa para que elijas otra
- lo deja corriendo en segundo plano

Para compilar a mano: `sudo apt install build-essential pkg-config libgtk-3-dev` + [Rust](https://rustup.rs), luego `cargo build --release`.

Desinstalar: `./uninstall.sh` (o `./uninstall.sh --purge` para borrar también el historial).

## Funciones

**Portapapeles**
- Guarda texto, código, enlaces, colores, imágenes y archivos (los copiados desde Nemo).
- Se abre junto al puntero del mouse, centrado o **junto al cursor de texto** de la app donde escribes (`open_at = "caret"`, en las apps que exponen accesibilidad).
- Búsqueda por letras ("glphus" encuentra "glyphous") o por palabras, a elegir en Preferencias → Portapapeles; sin importar mayúsculas ni tildes. Vista previa grande manteniendo Espacio.
- Si cierras la app de la que copiaste, lo copiado sigue disponible para pegar.
- Sonido opcional al copiar.
- Fijar elementos (quedan al principio; Enter al abrir sigue pegando lo último copiado), 9 etiquetas de color, filtro por tipo y solo fijados con un clic (o Ctrl+Tab y Alt), y por etiqueta (Ctrl+T).
- Acción por defecto: abrir enlace, abrir archivo o convertir color hex ↔ rgb.
- Modo incógnito: lo que copies no se guarda.
- Pega automáticamente en la ventana anterior (Ctrl+V; en las terminales, la combinación que elijas: Ctrl+Shift+V, Shift+Insert o Ctrl+V).
- Ignora lo que los gestores de contraseñas marcan como secreto.

**Emoji**: todo el set Unicode con nombres y búsqueda **en español e inglés** (sin tildes también: "corazon" → ❤️; los que más usas suben), tono de piel, recientes y **favoritos** (Ctrl+S).

**Caracteres**: bloques Unicode, búsqueda por nombre (`arrow`, `euro`) o código (`U+2192`, `0x20AC`), copiar el carácter o su código. Los **5 últimos usados** quedan siempre a mano en una fila arriba (clic o Ctrl+1…5); la lista completa de recientes está en «Recientes».

**Idioma**: español o inglés (`language = "auto"` sigue el idioma del sistema). Se cambia en Preferencias → General y se aplica al reiniciar Canela (botón «Reiniciar Canela» o `canela --restart`).

## Icono en el panel

Canela pone su icono en el panel de Cinnamon: **clic** abre el historial; el **menú** tiene Emoji, Caracteres, Modo incógnito (el icono cambia mientras está activo), Limpiar historial, Preferencias y Salir. Se quita en Preferencias → General → Icono en el panel.

## Atajos

| Globales (Cinnamon) | |
|---|---|
| Super+V | Portapapeles |
| Super+Ctrl+V | Emoji |
| Super+Ctrl+C | Mapa de caracteres |
| Super+Ctrl+Shift+V | Modo incógnito |

| Dentro de la ventana | |
|---|---|
| Enter | Copiar (y pegar) |
| Shift+Enter | Pegar como texto plano (archivos e imágenes: su ruta) |
| Espacio (mantener) | Vista previa grande (imagen o texto completo) |
| Ctrl+Enter | Acción por defecto · en caracteres: copiar código U+XXXX |
| ↑ ↓ RePág AvPág | Moverse |
| Ctrl+1 … Ctrl+0 | Saltar al elemento 1–10 |
| Ctrl+S | Fijar / quitar fijado · en emoji: favorito (★) |
| Ctrl+` (o Ctrl+º / Ctrl+\\) | Cambiar etiqueta (con Shift, al revés) |
| Ctrl+T | Filtrar por etiqueta |
| Ctrl+Tab / Ctrl+Shift+Tab | Filtrar por tipo |
| Alt (solo) | Mostrar solo fijados |
| Supr | Borrar (Shift+Supr para fijados/etiquetados) |
| Alt+1/2/3 · Ctrl+RePág/AvPág | Cambiar de pestaña |
| Esc | Limpiar búsqueda / cerrar |
| Clic derecho · Menú · Shift+F10 | Menú del elemento (con tus acciones) |

## Acciones personalizadas

En el menú de cada elemento (clic derecho) aparecen acciones que puedes crear, cambiar, ordenar y borrar en **Preferencias → Acciones**. Las que marques para Ctrl+Enter reemplazan a la acción por defecto. También se pueden editar a mano en `config.toml`. Vienen de ejemplo: buscar en la web, abrir en el editor de texto, formatear JSON y código QR (este último necesita `sudo apt install qrencode`).

```toml
[[actions]]
name = "Buscar en la web"
kinds = ["text", "code"]       # vacío = todos (text, code, link, color, image, file)
matches = ""                   # expresión regular opcional
command = ["xdg-open", "https://www.google.com/search?q={text_url}"]
default = false
stdin = false                  # true: el contenido va por la entrada estándar
output = ""                    # "copy", "paste" o "image" para usar lo que imprime el programa
```

Variables: `{text}`, `{text_url}` (codificado para URLs), `{path}` y `{uri}` (archivos e imágenes; `{uri}` también enlaces) y `{file}` (un archivo temporal con el texto). El comando se ejecuta **sin shell**: cada elemento de `command` es un argumento, así que el contenido copiado nunca se interpreta como código. En Preferencias el comando se escribe en una línea, con comillas para los argumentos que llevan espacios, y se avisa si falta el programa.

## Línea de comandos y D-Bus

```
canela                 inicia en segundo plano
canela --clipboard     abre/cierra el portapapeles   (-c)
canela --emoji         abre/cierra emoji             (-e)
canela --chars         abre/cierra caracteres        (-u)
canela --incognito     alterna incógnito             (-i)
canela --clear         limpia (conserva fijados/etiquetados)
canela --clear-all     borra todo
canela --preferences   abre las preferencias (opcional: general, portapapeles, emoji, pegado, atajos, acciones, avanzado, acerca)
canela --config        abre la configuración
canela --restart       reinicia Canela (p. ej. para aplicar el idioma)
canela --quit
canela --setup-shortcuts     registra los atajos globales en Cinnamon (no pisa los que ya existen)
canela --remove-shortcuts    quita los atajos de Canela
```

La primera vez que arranca (sin `~/.config/canela/config.toml`), Canela registra sola los atajos y muestra una notificación de bienvenida: con el `.deb` no hace falta ningún paso manual.

Las mismas acciones están en D-Bus (`io.github.canela.Canela`, interfaz `org.gtk.Actions`): `toggle(s)`, `hide`, `incognito`, `clear-history(b)`, `preferences`, `quit`. Ejemplo:

```bash
gdbus call --session --dest io.github.canela.Canela --object-path /io/github/canela/Canela \
  --method org.gtk.Actions.Activate 'toggle' '[<"emoji">]' '{}'
```

## Configuración

Menú ☰ → **Preferencias…** (o `canela --preferences`): General (incluye el **idioma** y si las pestañas muestran su nombre o solo el icono), Portapapeles, Emoji, Pegado, **Atajos** (cambiar los atajos globales: clic en el atajo y pulsa la combinación nueva), Acciones (crearlas, cambiarlas, ordenarlas y borrarlas), Avanzado y **Acerca de** (versión, licencia y autor; también en el menú ☰). Todo se aplica al momento, salvo el idioma (al reiniciar).

Todo vive en `~/.config/canela/config.toml` (se crea solo): tamaño del historial, pegado automático y su demora, posición (`pointer`/`center`), tamaño de ventana, ocultar al perder el foco, tono de piel, versión máxima de emoji (según la fuente instalada), guardar imágenes, `language` (`auto`, `es`, `en`), `show_tab_labels` (nombres en las pestañas), `search_mode` (`fuzzy` por letras o `words` por palabras), la lista de terminales y cómo se pega en ellas (`terminal_paste`: `ctrl+shift+v`, `shift+insert` o `ctrl+v`; con Shift+Insert también se llena la selección primaria), las **apps excluidas** (`excluded_apps`: lo que copies desde ellas no se guarda, por clase de ventana; míralas con `xprop WM_CLASS`) y los atajos elegidos (`[shortcuts]`). Si lo editas a mano, Canela lo recarga solo; si queda con un error, conserva la configuración anterior.

Datos: `~/.local/share/canela/` (`history.db` en SQLite e `images/`).

## Desarrollo

```bash
make setup    # dependencias (una vez)
make check    # fmt + clippy + tests
make e2e      # prueba de punta a punta en Xvfb (no toca tu sesión)
make focus    # comprueba en tu sesión que la ventana recibe el foco (instancia dev, no teclea)
make paste    # pega en las apps reales instaladas (Firefox, Chrome, VS Code…) dentro de un X virtual
make screens  # en tu sesión: la ventana se abre entera en el monitor del puntero (instancia dev)
make themes   # contraste y capturas con cada tema de Mint instalado (claros y oscuros)
make soak     # uso intensivo acelerado: la RAM no crece y no quedan imágenes huérfanas
make memlog   # registra la RAM de tu Canela durante el día (resumen: scripts/mem-log.sh --report)
make capture  # comprueba qué guarda Canela al copiar desde apps reales, dentro de un X virtual
make dev      # instancia de desarrollo con logs; en otra terminal: make open-clip
```

Las compilaciones debug usan otro ID (`io.github.canela.Canela.Devel`) y otras carpetas (`~/.config/canela-dev`, `~/.local/share/canela-dev`), así que no chocan con la Canela instalada. `CANELA_DEBUG=1` activa los logs en la versión release. Guía para agentes: `CLAUDE.md` y `docs/`.

## Estructura del código

```
src/main.rs     arranque, instancia única (GApplication), CLI y acciones D-Bus
src/ui/         ventana emergente: mod.rs (App, ventana), clipboard.rs, emoji_page.rs, chars_page.rs, keys.rs
src/clip.rs     vigila el portapapeles y clasifica el contenido
src/db.rs       SQLite: historial y recientes
src/emoji.rs    datos y búsqueda de emoji (data/emoji.tsv, generado con tools/gen_emoji.py)
src/chars.rs    bloques Unicode y búsqueda por nombre/código
src/x11.rs      pegado con XTest, clase de la ventana activa, foco
src/i18n.rs     idioma de la interfaz (español/inglés): tr("…") y la tabla en inglés
packaging/      plantillas .desktop e iconos (icons/hicolor)
```

Decisiones: GTK3 porque es el toolkit de Cinnamon (toma el tema Mint-Y/Mint-X y permite posicionar la ventana en X11, cosa que GTK4 ya no deja); un proceso residente para que abrir sea instantáneo; las llamadas `canela --x` se reenvían a ese proceso por D-Bus.

## Pendiente respecto a Glyphous

- Wayland nativo (Cinnamon en Wayland aún es experimental; hoy funciona por XWayland con limitaciones).

## Renombrar la app

Cambia `APP_ID`, `APP_NAME` y `BIN` en `src/main.rs`, `name` en `Cargo.toml`, `APP_ID`/rutas en `install.sh` y `uninstall.sh`, y los títulos de `SHORTCUTS` en `src/shortcuts.rs`.

## Autor

Abel Gallo Ruiz · [abelgalloruiz.me](https://abelgalloruiz.me/) · [GitHub](https://github.com/abelrgr) · [LinkedIn](https://www.linkedin.com/in/abel-gallo-ruiz/)

## Licencia de datos

Los nombres de emoji provienen de [emojibase](https://emojibase.dev) (CLDR, licencia MIT/Unicode).
