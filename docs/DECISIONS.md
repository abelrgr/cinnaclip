# Decisiones (ADR)

Formato: contexto → decisión → consecuencias. Para cambiar una decisión, agrega una nueva que la reemplace (no edites la vieja).

---

### ADR-001 · Rust
**Contexto:** se pidió algo rápido "en Rust o similar". **Decisión:** Rust 2024. **Consecuencias:** binario único sin runtime, ~35 ms en abrir, ~45 MB RAM.

### ADR-002 · GTK3 (gtk-rs 0.18) en vez de GTK4, egui o iced
**Contexto:** la ventana debe abrirse junto al puntero, quedar encima, fuera de la barra de tareas, usar el tema de Mint y dibujar emoji a color.
**Decisión:** GTK3. GTK4 eliminó `move`/`keep_above`/`skip_taskbar` en X11; egui/iced no dibujan bien emoji a color (COLR/CBDT) ni usan el tema del sistema. Cinnamon y sus apps son GTK3.
**Consecuencias:** `gtk 0.18` está sin mantenimiento upstream (advisory "unmaintained"), pero GTK3 seguirá en Mint por años. Revaluar si Mint pasa a GTK4/libadwaita.

### ADR-003 · Proceso residente + GApplication
**Contexto:** abrir debe ser instantáneo y hay que vigilar el portapapeles siempre.
**Decisión:** un proceso residente (autostart) con la ventana ya construida; las invocaciones de los atajos son instancias remotas que reenvían la línea de comandos por D-Bus.
**Consecuencias:** D-Bus gratis (`org.gtk.Actions`). Requiere separar la instancia dev (ADR-010).

### ADR-004 · Atajos globales como "atajos personalizados" de Cinnamon
**Contexto:** alternativas: capturar teclas con XGrabKey (keybinder) o delegar en el escritorio.
**Decisión:** registrar atajos personalizados de Cinnamon vía gsettings que ejecutan `canela --x`.
**Consecuencias:** el usuario los ve y edita en Configuración → Teclado; sin conflictos de grabs; depende de Cinnamon (en otros escritorios se crean a mano).

### ADR-005 · SQLite embebido (rusqlite `bundled`)
Sin dependencia del sistema; WAL; esquema versionado con `user_version` (`MIGRATIONS`).

### ADR-006 · Pegado con XTest y pausas entre eventos
**Contexto:** en pruebas, una ráfaga de eventos XTest sin pausas no pegaba en GTK; con 8 ms + flush entre eventos sí.
**Decisión:** pausas de 8 ms; Ctrl+Shift+V si la `WM_CLASS` activa coincide con `terminal_classes`.
**Consecuencias:** ~50 ms extra; solo X11.

### ADR-007 · Foco con `_NET_ACTIVE_WINDOW` (fuente = pager)
**Contexto:** Muffin puede bloquear el foco de ventanas que aparecen sin interacción directa.
**Decisión:** `present_with_time(hora del servidor X)` + mensaje `_NET_ACTIVE_WINDOW` con fuente 2.
**Estado:** verificado en Openbox; en Muffin (Mint 22, 2026-12-17) 60/60 aperturas con foco y sin "pedir atención" desde Nemo, gnome-terminal y xed, invocando `canela --clipboard` sin interacción previa (el caso más difícil para la prevención de robo de foco). Pendiente: con los atajos reales (Fase 1.1).

### ADR-008 · Datos de emoji de emojibase embebidos, filtrados por versión
**Decisión:** `data/emoji.tsv` generado desde emojibase (CLDR es + en + shortcodes de GitHub), embebido con `include_str!`; `emoji_max_version` (15.1 en Mint 22) oculta los que la fuente no dibuja.

### ADR-009 · No re-tomar la propiedad del portapapeles al capturar — **reemplazada por ADR-019**
**Contexto:** algunos gestores copian el contenido y se vuelven dueños para que sobreviva al cierre de la app de origen.
**Decisión (por ahora):** no hacerlo, para no perder formatos ricos (HTML, LibreOffice). El contenido sí persiste cuando se elige desde el historial (ahí Canela es la dueña).
**Revisar en:** Fase 6.1 (como opción).

### ADR-010 · Instancia de desarrollo separada
**Estado:** implementada en el Paso 0 (no estaba en el commit inicial). Las compilaciones debug usan `io.github.canela.Canela.Devel` y carpetas `canela-dev`, para desarrollar con la versión instalada activa.

### ADR-011 · Licencia GPL-3.0-or-later — **pendiente de confirmar por Abel**
Misma familia que Glyphous/Copyous/Pano (no se copió su código). Cambiar en `Cargo.toml` y `LICENSE` si se prefiere MIT/Apache.

### ADR-012 · Nombre "Canela" — **provisional**
Ver receta 10 de `EXTENDING.md` para renombrar.

### ADR-013 · El e2e usa un bus de sesión sin activación de servicios
**Contexto:** con `dbus-run-session` normal, GTK activa `xdg-desktop-portal`, que espera 25 s (timeout de D-Bus) a `org.freedesktop.secrets`; la instancia tardaba 25 s en arrancar y el e2e fallaba por copiar antes. `GTK_USE_PORTAL=0` no lo evita.
**Decisión:** `scripts/e2e/session-bus.conf` (sin `servicedir`) + esperar a que exista la BD antes de copiar.
**Consecuencias:** arranque en ~100 ms y resultado independiente de lo que haya instalado en la máquina. El e2e no prueba portales, gvfs ni notificaciones (ya no se mostraban en Xvfb).

### ADR-014 · `install.sh` siempre compila; sin binarios en el repo
**Contexto:** el commit inicial traía `bin/canela` y el instalador lo prefería al código, así que podía instalar un binario más viejo que el código.
**Decisión:** `bin/` en `.gitignore`; `install.sh` hace `cargo build --release`. Los binarios se distribuirán como `.deb` en releases (Fase 7.1).

### ADR-015 · Colores de etiqueta según el tema; la selección es del tema
**Contexto:** con un solo color por etiqueta, ningún juego de 9 colores reconocibles pasa 3:1 (WCAG, elementos no textuales) a la vez sobre fondos blancos y sobre los grises oscuros de Mint-Y-Dark y Mint-L-Dark.
**Decisión:** dos variantes por etiqueta en `TAG_COLORS` (clara y oscura). La que se usa depende de la luminancia de `theme_base_color` (< 0,18 = oscuro), y el CSS se regenera si cambia el tema. Los colores de selección y de texto son del tema: Canela no los cambia, solo evita empeorarlos (sin opacidad en la fila seleccionada).
**Consecuencias:** la misma etiqueta cambia un poco de tono entre temas claros y oscuros. El contraste se verifica en tests (`theme::tests`) y con `make themes`.

### ADR-016 · Preferencias = editor de config.toml; los atajos elegidos viven en la config
**Contexto:** la ventana de preferencias, la edición a mano de `config.toml` y `--setup-shortcuts` (que corre `install.sh`) tienen que estar de acuerdo.
**Decisión:** `config.toml` es la única fuente. La ventana de preferencias solo escribe el archivo y aplica el cambio; un `gio::FileMonitor` recarga cualquier cambio externo, y uno inválido no pisa la configuración en uso. Los atajos elegidos se guardan en `[shortcuts]` (por opción) y todo registro de atajos (preferencias, `--setup-shortcuts`, primer arranque) los usa, así que reinstalar no los devuelve a los de fábrica. Las preferencias son una ventana normal (no un popover): se abre ocultando la emergente, así que no choca con `hide_on_focus_out`.
**Consecuencias:** cambiar el formato de una clave exige `#[serde(alias)]` (ver EXTENDING). En dev los atajos no se editan contra la sesión real.

### ADR-017 · Icono del panel con ksni (zbus sobre async-io) y órdenes por canal
**Contexto:** Cinnamon muestra los iconos StatusNotifierItem con `xapp-sn-watcher`. `ksni` 0.3 implementa SNI y dbusmenu sobre zbus, pero por defecto trae tokio.
**Decisión:** `ksni` con `default-features = false` y `async-io` + `blocking` (sin tokio). El servicio corre en su propio hilo y manda las órdenes (`Cmd`) por `async_channel`; las atiende un `spawn_local` en el hilo de GTK. El estado que muestra el icono (incógnito) se empuja con `Handle::update`.
**Consecuencias:** 54 crates más (zbus y async-io), pero sin un segundo runtime. El binario sin símbolos pasa de 4,1 a 7,4 MB; con el perfil `dist` (LTO completo, el que usan `install.sh` y el `.deb`) queda en 6,0 MB. El icono suma unos 0,1 MB de RAM propia y 2 hilos. Si otro escritorio no tiene watcher, no hay icono y no pasa nada más. El applet nativo de Cinnamon (4.3) queda descartado mientras SNI funcione.

### ADR-018 · Acciones: gio::Subprocess con argv, nunca un shell; `stdin` y `output`
**Contexto:** la Fase 5 pedía ejecutar con `std::process::Command` pasando argumentos, para evitar inyección. Las acciones de ejemplo (formatear JSON, QR) además necesitan mandar el texto y recoger la salida.
**Decisión:** `gio::Subprocess::newv` (también argv directo, sin shell) para esperar la salida en el bucle de GTK sin hilos (`communicate_future`). Cada variable se reemplaza dentro de su argumento y nunca crea argumentos nuevos. Dos claves extra: `stdin` (el contenido por la entrada estándar, también para que un texto que empiece por `-` no se lea como opción) y `output` (`copy`, `paste`, `image`).
**Consecuencias:** quien escriba una acción con `{text}` como argumento suelto tiene que saber que el programa podría leerlo como opción; las de ejemplo usan stdin o URLs codificadas. Lo explica la ayuda de Preferencias → Acciones.

### ADR-019 · Conservar lo copiado al cerrar la app: restaurar solo si el dueño desaparece (reemplaza a ADR-009)
**Contexto:** en X11 lo copiado vive en la app de origen; si se cierra, se pierde. Re-tomar la propiedad de todo lo que se copia lo conservaría, pero borraría los formatos ricos (HTML, LibreOffice) mientras la app sigue abierta.
**Decisión:** solo actuar cuando el dueño desaparece (`owner-change` con motivo DESTROY o CLOSE). Se esperan 300 ms: si el portapapeles sigue vacío, se pone lo último del historial. Si el gestor de Cinnamon (csd-clipboard) lo recuperó con todos sus formatos, no se toca. Nunca en incógnito. Opción `keep_clipboard`, activada por defecto.
**Consecuencias:** se pierden los formatos ricos solo cuando ya se habían perdido igual (la app se cerró sin entregarlos). Si una app vacía el portapapeles a propósito sin cerrarse (KeePassXC al vencer el tiempo), el motivo es NEW_OWNER y no se restaura nada.

### ADR-020 · Cursor de texto por AT-SPI: solo la app activa y Cache.GetItems
**Contexto:** abrir junto al cursor de texto (6.3) requiere la accesibilidad (AT-SPI). Recorrer el árbol nodo a nodo costaba ~100 ms en xed, preguntarle a todas las apps es lento (Cinnamon tarda >1 s) y `Collection.GetMatches` devuelve vacío en GTK3/at-spi2-atk.
**Decisión:** el PID de la ventana activa (`_NET_WM_PID`) indica a qué app preguntar. El bus de AT-SPI dice qué conexión tiene ese PID, sin preguntar a las apps. Con `Cache.GetItems` (el árbol entero en una llamada) se busca el control FOCUSED con Text. Si no hay Cache, se recorre solo esa app. Hay un presupuesto de 150 ms y, si algo falla, se usa el puntero.
**Consecuencias:** 10–13 ms en xed. En Firefox y Chrome solo funciona con la accesibilidad del sistema activada (`toolkit-accessibility`); si no, se usa el puntero. Con escalado HiDPI las coordenadas de AT-SPI pueden venir en píxeles físicos: está sin probar.

### ADR-021 · Idioma: tabla propia español→inglés en vez de gettext; se aplica al reiniciar
**Contexto:** se pidió la interfaz en inglés y en español, elegible en las preferencias. El plan (7.2) decía gettext, que necesita archivos .mo instalados en rutas distintas para dev, `install.sh` y el `.deb`, y que elige el idioma por el entorno, no por la configuración.
**Decisión:** las cadenas siguen en español en el código, dentro de `tr("…")` o `trf!("… {} …")`; `src/i18n.rs` tiene la tabla al inglés compilada en el binario. `language = "auto" | "es" | "en"` (auto: LANGUAGE, LC_ALL, LC_MESSAGES, LANG; español si empieza por «es», si no inglés). El test `todas_traducidas` lee el código y falla si una cadena marcada no está en la tabla o si sobra una. Cambiar el idioma pide reiniciar: `App::restart` lanza una instancia nueva con `--after-restart`, que espera a que la anterior suelte su nombre en D-Bus, y cierra la actual.
**Consecuencias:** con dos idiomas no hace falta más; un tercero exigiría pasar a gettext o a una tabla por idioma. Los widgets se construyen una vez, por eso el reinicio en vez de traducir en vivo. Los nombres de las acciones de ejemplo quedan en `config.toml` en el idioma con que se crearon. Los nombres de emoji en inglés salen de una columna nueva de `data/emoji.tsv` (opcional).

### ADR-022 · Pérdida de foco: decidir un instante después
**Contexto:** la lista desplegable de bloques (GtkComboBox) abre su propia ventana y toma el teclado; para la ventana emergente eso es una pérdida de foco y se ocultaba al hacer clic en la lista.
**Decisión:** al perder el foco se espera 120 ms y se oculta solo si la ventana sigue sin foco, no hay un menú abierto y la lista de bloques no está desplegada (`popup-shown`).
**Consecuencias:** ocultarse al hacer clic en otra ventana tarda 120 ms más. Cualquier otro control con ventana propia que se agregue debe entrar en esa comprobación.

### ADR-023 · Pegar en terminales: combinación configurable; con Shift+Insert, también la selección primaria
**Contexto:** no todas las terminales pegan con Ctrl+Shift+V; algunas usan Shift+Insert, y en xterm, urxvt o kitty Shift+Insert pega la selección primaria, no el portapapeles.
**Decisión:** opción `terminal_paste` (`ctrl+shift+v`, `shift+insert`, `ctrl+v`) para las ventanas de `terminal_classes`. Con `shift+insert`, justo antes de pegar se copia el texto del portapapeles a la selección primaria.
**Consecuencias:** una sola combinación para todas las terminales de la lista. Con Shift+Insert se pierde la selección primaria anterior (lo último que se seleccionó con el mouse), y no sirve para imágenes ni archivos, que no son texto.

### ADR-024 · Icono propio en hicolor, con respaldo genérico
**Contexto:** Canela usaba `edit-paste`, igual que el botón de pegar de cualquier app. El panel carga los iconos por nombre en su propio proceso, así que un nombre que no esté instalado deja un hueco.
**Decisión:** SVG propios en `packaging/icons/hicolor` (color, 16 px y simbólico), que instalan `install.sh` y el `.deb`. Al arrancar se mira si el tema los tiene (`ui/icons.rs`); si no, se usan `edit-paste` y `edit-paste-symbolic`. En dev se toman del repositorio. En incógnito el panel sigue usando `view-conceal-symbolic`, que se distingue mejor que una variante del propio.
**Consecuencias:** la comprobación se hace una vez: si se instalan los iconos con Canela abierta, hay que reiniciarla (`install.sh` ya lo hace).

### ADR-025 · Acciones editables en Preferencias, con el comando en una línea
**Contexto:** las acciones solo se podían cambiar en `config.toml`, donde el comando es una lista de argumentos.
**Decisión:** lista y formulario dentro de la página Acciones. El comando se escribe en una línea y `actions::parse_command` la separa en argumentos (espacios, comillas y `\`). No se usa `glib::shell_parse_argv`, porque trata `#` como comentario y borraría en silencio parte del comando. Sigue sin intervenir un shell (ADR-018). `actions::validate` rechaza lo que nunca podría funcionar: sin nombre, sin comando, expresión inválida o variables que no existen en los tipos marcados.
**Consecuencias:** `config.toml` sigue siendo la única fuente (ADR-016) y, si cambia con la página abierta, la lista se actualiza. Los comentarios escritos a mano en el archivo se pierden al guardar, como con cualquier otra opción.

### ADR-026 · Diseño «nativo de Mint»: los colores, siempre del tema
**Contexto:** se compararon tres propuestas (nativa, con la identidad del icono y oscura de dos paneles) y Abel eligió la nativa.
**Decisión:** la ventana y las preferencias usan solo colores con nombre del tema (`@theme_…`), así que siguen al tema claro u oscuro y a su color de acento. El buscador va arriba; debajo, las pestañas y los filtros por tipo y fijados a la vista (mismo estado que Ctrl+Tab y Alt). La fila elegida es una mezcla del fondo con el acento, no el acento puro: se leen mejor el subtítulo y las etiquetas. Las etiquetas pasan de una franja lateral a un punto con su nombre. El pie muestra cuatro teclas; el resto está en su tooltip. En las preferencias, cada grupo es una tarjeta (`card`, `row`, `block` en `prefs.rs`) y la lista lateral tiene iconos.
**Consecuencias:** las esquinas redondeadas necesitan composición; sin ella, la ventana es rectangular. Las miniaturas de imagen siguen siendo anchas (96×48), no cuadradas como en la propuesta, porque se reconocen mejor. `contrast.py` lee del CSS la mezcla de la selección: si cambia su forma, hay que ajustarlo.

### ADR-027 · Fijados al principio, pero abrir deja elegido lo último copiado
**Contexto:** los fijados deben ir arriba y volver a su sitio al quitarles el fijado. Si al abrir quedara elegida la primera fila, Super+V y Enter pegaría siempre el primer fijado.
**Decisión:** el orden se aplica al mostrar (`db::pinned_first`, estable), no en la consulta: la fecha no se toca y `restore_latest` sigue recibiendo lo último copiado. Sin búsqueda, al abrir queda elegida la primera fila sin fijar. Fijar o quitar el fijado mantiene elegido ese elemento. Al buscar por letras manda la coincidencia; a igual puntaje, los fijados primero.
**Consecuencias:** Ctrl+1…0 cuenta posiciones, así que incluye los fijados.

### ADR-028 · Bloques de Caracteres en un popover, no en un GtkComboBox
**Contexto:** con 45 filas, el menú del GtkComboBox ocupaba todo el alto de la pantalla y dejaba un hueco arriba, porque alinea la fila elegida con el botón.
**Decisión:** botón con un `gtk::Popover` y una lista con desplazamiento, dentro de la ventana. Se abre en el bloque actual y se maneja con flechas y Enter.
**Consecuencias:** ya no abre una ventana propia; la espera de ADR-022 se mantiene para los dos popovers.

### ADR-029 · Al cerrar, volver a la ventana de origen; y nunca pegar en otra
**Contexto:** al ocultarse Canela, Muffin le da el foco a la ventana que está más arriba, no a la anterior. Con una «siempre encima» (el video flotante de Brave), el Ctrl+V caía ahí.
**Decisión:** al abrir se guarda la ventana activa (`origin`). Al elegir un elemento, con Esc o con el atajo, `leave` le devuelve el foco **antes** de ocultar Canela: pedirlo después es una carrera. Antes de pegar se comprueba que esté activa; si en medio segundo no lo está y sigue abierta, no se pega (lo elegido ya está copiado). `x11::activate_window` espera la respuesta del servidor: si la conexión se cierra antes, la petición se pierde.
**Consecuencias:** al hacer clic en otra ventana no se fuerza nada, el foco queda donde el usuario lo puso. Openbox no reproduce el problema, así que `scripts/return-test.sh` usa Muffin (parte de `make e2e`).
