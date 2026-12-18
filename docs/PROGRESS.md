# Progreso

> Archivo de estado para retomar el trabajo tras perder el contexto. Actualizar al final de cada sesión: lo hecho, lo pendiente y los problemas. Lo más nuevo, arriba.

## Estado actual

- **Fase activa:** 7 — Distribución (Fase 1 con pruebas a mano pendientes; Fases 2 a 6 hechas)
- **Siguiente tarea:** 7.1 Release en GitHub con .deb. Pendiente a mano: 1.1, 1.2, 1.5 (cambio de tema en vivo), 1.6 (`make memlog`) y la bienvenida de 2.3; ver registro
- **Versión:** 0.1.0
- `make check`: ✅ (89 tests) · `make e2e`: ✅ (84 comprobaciones + 2 con escala 2×, Linux Mint 22 con Cinnamon, en Xvfb) · `make deb`: ⬜ sin verificar (falta `cargo-deb`)

## Registro

### 2026-12-18 — No pegaba con una ventana «siempre encima» ✅
**Hecho**
- Lo reportó Abel en xed. El registro en su sesión mostró que la tecla iba a Brave, que tenía una ventana flotante siempre encima. Dos causas: Muffin enfoca la de más arriba al cerrarse Canela, y `activate_window` perdía la petición. Arreglado (ADR-029).
- `scripts/return-test.sh` (Muffin en Xvfb): 5 comprobaciones, dentro de `make e2e`. El registro dice ahora qué ventana recibe la tecla.

### 2026-12-18 — Rediseño «nativo de Mint» (ADR-026) ✅
**Hecho**
- Ventana: buscador arriba, pestañas subrayadas con iconos del tema, filtros por tipo y «solo fijados» con un clic, filas con ficha, teclas principales en el pie y esquinas redondeadas.
- Preferencias: lista lateral con iconos, título por página y opciones en tarjetas agrupadas (Ventana, Sistema, Historial, Al copiar, Privacidad).
- Contraste AA en 7 temas (`make themes`), ahora también para la fila elegida. Esquinas probadas con Muffin en Xvfb. e2e: clic en un filtro.

- Fijados al principio de la lista; al quitar el fijado, el elemento vuelve a su sitio (ADR-027).
- Lista de bloques de Caracteres en un popover: antes ocupaba toda la pantalla con un hueco arriba (ADR-028).

**Falta a mano**
- Reinstalar y verlo en tu sesión.

### 2026-12-18 — Acciones editables en Preferencias ✅
**Hecho**
- Preferencias → Acciones (`src/ui/prefs/actions_page.rs`, ADR-025): agregar, editar, subir, bajar y borrar (dos clics), y recuperar las de ejemplo. El formulario tiene nombre, comando con botones para insertar los datos, tipos, expresión regular, resultado, entrada estándar y Ctrl+Enter. Valida antes de guardar y dice qué falta.
- `actions.rs`: `parse_command`, `format_command` y `validate`, con tests (ida y vuelta con comillas, barras y saltos de línea).
- e2e: crear una acción con el teclado, rechazo sin nombre, editar sin cambios y borrar.

### 2026-12-18 — 7.3 Icono propio y «Acerca de» ✅
**Hecho**
- **Icono** (ADR-024): un portapapeles color canela con una rama enrollada en el papel. Tres SVG en `packaging/icons/hicolor`: color, 16 px y simbólico para el panel. Lo usan las ventanas, el panel, los `.desktop`, `install.sh`, `uninstall.sh` y el `.deb`. Si no está instalado, se usa el genérico (`ui/icons.rs`).
- Revisado a 16–128 px sobre fondo claro y oscuro. La copia de `install.sh` se probó en una carpeta temporal y el respaldo genérico con el binario suelto. El e2e instala los iconos en su HOME de prueba.
- **Acerca de**: página nueva en Preferencias (`--preferences acerca`) y entrada en el menú ☰. Muestra versión, licencia, y el nombre y los enlaces del autor (https://abelgalloruiz.me/). Check en e2e.

**Falta a mano**
- Reinstalar con `./install.sh` y ver el icono en el panel, el menú de Cinnamon y las notificaciones. Los `assets` del `.deb` están sin probar (falta `cargo-deb`).
- Abrir los enlaces de «Acerca de».

### 2026-12-17 — Arreglos pedidos tras la Fase 6 e idioma (7.2) ✅
**Hecho**
- **Clic en la lista de bloques de Caracteres cerraba la ventana**: la lista desplegable toma el teclado y eso llegaba como pérdida de foco. Ahora se decide 120 ms después y no se oculta si la lista está abierta o la ventana recuperó el foco (ADR-022). Reproducido y verificado en Xvfb; check en e2e.
- **Nombres en las pestañas**: opción `show_tab_labels` (Preferencias → General). Apagada, las pestañas muestran solo el icono y el nombre queda como tooltip. En caliente.
- **Página Acciones** reescrita: explica qué son (con ejemplos), cómo se usan (clic derecho o Shift+F10, Ctrl+Enter), lista cada acción con dónde aparece y si está disponible o falta su programa, y deja el formato técnico al final.
- **Idioma español/inglés** (`src/i18n.rs`, ADR-021): `language = "auto" | "es" | "en"` en Preferencias → General, con botón «Reiniciar Canela» (también `canela --restart`). ~200 textos traducidos: ventana, menús, preferencias, panel, notificaciones, ayuda de la terminal, bloques Unicode, categorías y nombres de atajos. Un test falla si un texto marcado no tiene traducción.
- Nombres de emoji en inglés: columna nueva en `data/emoji.tsv` (al final, opcional), escrita por `tools/gen_emoji.py`. Regenerado con emojibase-data 18.0.0: mismos 1923 emoji y mismas columnas que antes, solo se agrega el nombre en inglés. Test `nombres_en_ingles`.
- e2e: 61 → 69 (último carácter con Ctrl+1, lista de bloques abierta y cerrada, pestañas sin nombre, `--restart` con `language = en` y vuelta a `es`, ayuda en inglés). El e2e fija `LANGUAGE=es` porque los checks buscan textos en español.

- **Últimos caracteres usados**: fila fija bajo la lista de bloques con los 5 últimos (en cualquier bloque y al buscar). Clic o Ctrl+1…5 los copia y pega; el tooltip da el código y el nombre. Check en e2e.

- **Combinación para pegar en terminales**: `terminal_paste` (`ctrl+shift+v` por defecto, `shift+insert`, `ctrl+v`), desplegable en Preferencias → Pegado. Con Shift+Insert también se pone el texto en la selección primaria, porque xterm, urxvt o kitty pegan esa con Shift+Insert. e2e: zenity como «terminal» con Shift+Insert.

- **Búsqueda por letras o por palabras**: `search_mode` (`fuzzy` por defecto, `words`), desplegable en Preferencias → Portapapeles. Por palabras, cada palabra tiene que estar en el texto (sin mayúsculas ni tildes) y se conserva el orden del historial. No usa nucleo: su búsqueda por subcadena (0.3.1) no encontraba palabras después de una tilde («leche» en «Un Café con Leche»). e2e: «glphus» no encuentra nada por palabras y «glyph» sí.

**Falta a mano**
- Probar Shift+Insert en tu terminal real.
- Con el sistema en inglés (`LANG=en_US`), `language = "auto"` pone Canela en inglés: elegir «Español» en Preferencias → General si se prefiere.


### 2026-12-17 — Fase 6: pulido ✅
**Hecho**
- **6.8 Ranking de emoji** (`emoji::search`). Orden: nombre exacto › todas las palabras son etiquetas completas › el nombre empieza por la búsqueda › lo contiene › el resto. Dentro de cada grupo: tus recientes, luego los más usados (`POPULAR`, de la lista de frecuencia de Unicode de 2021), luego el nombre más corto. "corazon", "heart" → ❤️; "pulgar" → 👍; "fuego" → 🔥.
- **6.7 Emoji favoritos**: botón ★ entre Recientes y las categorías. Ctrl+S sobre un emoji lo marca o desmarca, y la barra de estado indica si es favorito. Tabla `favorites` con la migración 2 (la 1 no se toca). Si no hay recientes, se abre en Favoritos (si hay).
- **6.2 Shift+Enter = como texto plano**: lo guardado ya es texto, salvo los archivos (se pegan sus rutas) y las imágenes (la ruta del PNG). No vuelve a entrar al historial (`ignore_next`). También está en el menú del elemento.
- **6.1 Conservar al cerrar la app** (ADR-019): `owner-change` con motivo DESTROY o CLOSE → 300 ms → si el portapapeles sigue vacío (csd-clipboard no lo recuperó), se restaura lo último del historial. No en incógnito. Opción `keep_clipboard` (activada por defecto), en Preferencias → Portapapeles.
- **6.5 Búsqueda difusa** (`src/fuzzy.rs`, `nucleo-matcher`): "glphus" → glyphous, "cafe" → café, palabras en cualquier orden, a igual puntaje el más reciente; mira los primeros 4000 caracteres de cada elemento. Los archivos se comparan por su ruta legible.
- **6.4 Vista previa grande**: Espacio mantenido (con el buscador vacío o el foco en la lista) muestra una capa sobre la lista con la imagen a todo el ancho (nítida en HiDPI) o el texto completo. Al soltar se oculta. En el portapapeles, Espacio ya no copia: copia Enter.
- **6.6 Sonidos**: opción `sounds` (desactivada por defecto). Suena `message` del tema del sistema con `canberra-gtk-play` solo al guardar algo **nuevo**, con 150 ms entre sonidos. Lleva `--property=canberra.enable=1` para que suene aunque los sonidos de eventos del sistema estén apagados (en la máquina de Abel lo están): la opción la activa el usuario a propósito.
- **6.3 Junto al cursor de texto** (`src/caret.rs`, ADR-020): `open_at = "caret"`.
  - Toma el PID de la ventana activa (`_NET_WM_PID`) y busca la app de AT-SPI con ese PID; solo se le pregunta a esa, porque Cinnamon tarda más de 1 s en responder.
  - Pide `Cache.GetItems` (el árbol entero en una llamada) y busca el control enfocado con Text; luego `CaretOffset` y `GetCharacterExtents`. La ventana se abre debajo de la línea, o encima si no cabe.
  - Si la app no tiene Cache, recorre solo sus nodos visibles. Si falta algo o pasan 150 ms, usa el puntero.
  - Medido en la sesión real con xed: **10–13 ms**. El primer intento, recorriendo nodo a nodo, tardaba 106 ms. `Collection.GetMatches` devuelve vacío en GTK3, así que se descartó.
- e2e: 47 → 61 comprobaciones (14 nuevas): ranking y favoritos, Shift+Enter, vista previa de imagen y de texto, búsqueda difusa, restaurar al cerrar la app (y no restaurar con la opción apagada), sonido una sola vez, y junto al cursor de texto (con un bus AT-SPI propio y zenity con accesibilidad) con su caída al puntero. `CANBERRA_DRIVER=null` hace que los sonidos de prueba no se oigan.

**Falta a mano**
- Probar cada cosa en el uso real: Espacio para la vista previa, Shift+Enter con archivos de Nemo, `open_at = "caret"` en xed o en la terminal, y activar los sonidos para ver si gustan.

### 2026-12-17 — Fase 5: acciones personalizadas ✅
**Hecho**
- **5.1** `src/actions.rs` (puro, con tests): `[[actions]]` en config.toml con `name`, `kinds`, `matches` (expresión regular, `regex-lite`), `command`, `default` y dos claves más que necesitan las acciones de ejemplo:
  - **`stdin`:** el contenido va por la entrada estándar. No hay límite de tamaño, y un contenido que empiece por `-` no puede pasar por una opción del programa (inyección de argumentos).
  - **`output`:** `""` (lanzar y olvidar), `"copy"`, `"paste"` o `"image"` (PNG que se copia y se pega).
  - **Variables:** `{text}`, `{text_url}` (percent-encoding RFC 3986), `{path}`, `{uri}` y `{file}` (archivo temporal privado con el texto, en `$XDG_RUNTIME_DIR/canela/`; los de más de un día se borran).
  - Una acción no aplica si el tipo o la expresión no coinciden, si la expresión es inválida o si usa una variable que no tiene sentido para ese tipo (p. ej. `{path}` en un texto). Si falta su programa, no se muestra.
- Ejecución (`ui/clipboard.rs::run_action`): `gio::Subprocess` con argv, **nunca un shell** (ADR-018). Cuando hay salida, se espera en el bucle de GTK sin bloquear; si falla, aparece una notificación con el motivo.
- **5.2** Menú del elemento: debajo de la acción propia del tipo aparecen las acciones que aplican. La marcada `default` reemplaza la acción del tipo en Ctrl+Enter, y la del tipo sigue en el menú. Preferencias → **Acciones**: lista de solo lectura (tipos, Ctrl+Enter o menú, programa que falta) y botón "Editar acciones en config.toml".
- **5.3** Acciones de ejemplo (`actions::defaults()`, el valor por defecto de `actions`): Buscar en la web, Abrir en el editor de texto (`{file}`), Formatear JSON (`python3`, stdin, pega) y Código QR (`qrencode`, stdin, pega la imagen; no aparece mientras no esté instalado).
- **Fallos previos encontrados y arreglados:**
  - **El menú de clic derecho no se abría nunca (desde la 0.1.0):** se conectaba en la `ListBoxRow`, que no tiene ventana propia y no recibe eventos de botón. Ahora va en la `ListBox` con `row_at_y`. Comprobado con el binario de la 0.1.0: tampoco se abría.
  - **Dentro de un menú, Enter activaba la fila en vez del botón:** `on_key_press` de la ventana corría antes. Ahora deja pasar las teclas si el foco está dentro de un `Popover`.
  - Nuevo: **tecla Menú o Shift+F10** abre el menú del elemento.
  - **Fuga del menú del elemento:** con el menú abriéndose de verdad, `make soak` subía 1,9 MB de RAM propia en 15 rondas (~120 KB por apertura). Cada `Popover` quedaba en un ciclo con sus botones, que guardan una referencia para cerrarlo. Ahora se destruye al cerrarse (`connect_closed` → `destroy` en idle), y la prueba da +0,3 MB en 15 rondas, estable en ~36 MB.
- Tests: `actions::tests` (8) y `config::acciones_en_toml`. Total 65.
- e2e, sección "Acciones personalizadas" (8 comprobaciones):
  - Ctrl+Enter con stdin y salida copiada;
  - `matches` que no coincide → la acción del tipo;
  - `{file}`;
  - **sin shell**: `$(touch …)` y `;` llegan tal cual y no se ejecuta nada;
  - Formatear JSON;
  - que la config por defecto trae las acciones de ejemplo;
  - menú con el teclado (Shift+F10 → «Formatear JSON»).
  - El e2e usa ahora un `XDG_RUNTIME_DIR` propio: en una corrida intermedia el archivo de `{file}` quedó en tu `/run/user/1000/canela/`. Se borró (solo estaba ese).

**Falta a mano**
- Clic derecho en un elemento en tu Cinnamon y usar una acción; instalar `qrencode` para ver la del QR.

### 2026-12-17 — Fase 4: icono en el panel ✅
**Hecho**
- **4.1** `src/ui/tray.rs`: StatusNotifierItem con `ksni` 0.3.9 (`default-features = false`, `async-io` + `blocking`: zbus sin tokio). Cinnamon lo muestra con `xapp-sn-watcher`.
  - Clic izquierdo: abrir/cerrar el portapapeles.
  - Menú: Portapapeles, Emoji, Caracteres, Modo incógnito (casilla), Limpiar historial, Preferencias… y Salir.
  - Icono simbólico `edit-paste-symbolic`; en incógnito, `view-conceal-symbolic`. El título y el tooltip cambian según el estado.
  - `ksni` corre en su hilo: cada clic manda un `Cmd` por `async_channel`, y un `spawn_local` en el hilo de GTK lo atiende (ARCHITECTURE: nunca se tocan widgets desde otro hilo). `set_incognito` actualiza el icono con `Handle::update`, así que el atajo, la ventana y el panel están siempre de acuerdo.
  - Sin StatusNotifierWatcher (otros escritorios), `spawn` falla y simplemente no hay icono, sin error.
- **4.2** `show_tray_icon` (por defecto `true`), en Preferencias → General. Se aplica en caliente: `shutdown` del handle o un `spawn` nuevo.
- **4.3** (applet nativo de Cinnamon): no hace falta, el icono SNI se ve bien con `xapp-sn-watcher`.
- Tests: `ui::tray::tests` (icono distinto en incógnito; menú completo; un clic en "Emoji" manda la orden por el canal).
- e2e: `scripts/e2e/sni.py` hace de panel en el bus de prueba: un StatusNotifierWatcher falso, más llamadas a las propiedades del icono, `Activate` y `com.canonical.dbusmenu` (`GetLayout` y `Event clicked` por etiqueta). Sección "Icono del panel", 10 comprobaciones:
  - el icono se registra, con su icono normal y el menú completo;
  - el clic abre el portapapeles;
  - incógnito desde el menú cambia el icono, marca la casilla y no guarda, y se puede desactivar;
  - `show_tray_icon = false/true` en caliente.
- **En tu sesión real** (instancia dev, unos segundos): `xapp-sn-watcher` registró `io.github.canela.Canela.Devel` con `edit-paste-symbolic`; un `Activate` por D-Bus abrió la ventana, y al cerrar la instancia el icono salió de la lista.

- Tamaño y memoria: `ksni` + zbus suman 54 crates. El binario sin símbolos pasa de 4,1 a 7,4 MB, y el icono suma ~0,1 MB de RAM propia y 2 hilos (medido en Xvfb con y sin panel). Para compensar: `[profile.release]` con `strip` y LTO "thin" (7,2 MB, recompila en ~10 s; lo usa `make e2e`) y un perfil nuevo `[profile.dist]` con LTO completo (6,0 MB) para `install.sh` y `make deb` (`target/dist/canela`).

**Falta a mano**
- Ver el icono en tu panel y usar su menú con el ratón (y probar incógnito: el icono cambia). Hace falta reinstalar (`./install.sh`): la Canela instalada todavía no tiene icono.

### 2026-12-17 — Fase 3: preferencias ✅
**Hecho**
- **Config** (`config.rs`): claves nuevas `excluded_apps` y `shortcuts` (atajo elegido por opción, p. ej. `--clipboard = "<Alt><Super>v"`).
  - `Config::try_load`: si el archivo tiene un error, no cae a los valores por defecto.
  - `Config::sanitized`: acota valores absurdos escritos a mano (historial ≥ 10, ancho ≥ 320, tono ≤ 5…).
  - `parse_list`: lee listas una por línea, sin repetidos.
- **3.2 Recarga en caliente** (`ui/prefs.rs`): un `gio::FileMonitor` vigila `config.toml` y agrupa los cambios 300 ms. Si el archivo tiene un error, se conserva la configuración actual y se anota en el log. Casi todo se lee con `cfg.borrow()` en el momento de usarse, así que basta reemplazar `cfg`; además se aplican al instante el tono del botón, el recorte del historial si bajó el límite y el tamaño y refresco de la ventana visible.
- **3.4 Lista de exclusión** (`clip::is_excluded`): al cambiar el portapapeles, si `WM_CLASS` de la ventana activa contiene alguna entrada de `excluded_apps` (sin distinguir mayúsculas), no se guarda.
- **3.1 Ventana de preferencias**: ventana normal con barra lateral y 6 páginas: General, Portapapeles, Emoji, Pegado, Atajos y Avanzado.
  - Cada control guarda al momento en `config.toml` y se aplica sin reiniciar. Las listas (terminales, apps excluidas) se editan una por línea.
  - "Restablecer" pide dos clics, sin diálogos modales, y conserva los atajos.
  - Se abre desde ☰ → Preferencias…, con `canela --preferences [PÁGINA]` o con la acción D-Bus `preferences`. Con PÁGINA abre en esa página con el foco en su primer control, recordado al construir la ventana: `child_focus` en una página nunca mostrada elegía cualquiera, como se vio en el e2e.
- **3.3 Atajos editables**: en la página Atajos, cada botón espera la combinación nueva (Esc cancela).
  - Exige Ctrl, Alt o Super (`accel_from`) y se rechaza si la usa otro atajo de Cinnamon, uno personalizado ajeno u otro de Canela (`check_binding`).
  - Lo elegido se guarda en `config.toml` y se vuelven a registrar todos (`install` es idempotente); `--setup-shortcuts` y el primer arranque lo respetan.
  - En dev no se puede editar, salvo con el GSettings de prueba (`shortcuts::editable`).
- Tests: config (7), clip (`apps_excluidas`), shortcuts (`atajos_elegidos_por_el_usuario`, `tecla_pulsada_a_atajo`, `atajo_legible`, `comprueba_conflictos_al_cambiar`). Total 54.
- e2e: secciones "Configuración en vivo" y "Preferencias".
  - Recarga con `sed -i` (reemplaza el archivo): `max_history = 10` recorta el historial.
  - Reescritura en el sitio con `excluded_apps = ["zenity"]`: no guarda con zenity activa, sí sin ella.
  - Config rota: se conserva la anterior.
  - `--preferences` abre la ventana.
  - Atajo cambiado a Super+Alt+V solo con teclado: lo comprueba en GSettings de prueba y en `config.toml`.
  - Rechazo de Ctrl+Super+V (ya es de emoji) y cierre de la ventana.

**Límite conocido**
- Con una combinación que Cinnamon ya tiene asignada como atajo global, Cinnamon la intercepta antes de que llegue a la ventana de preferencias: no se puede capturar. Primero hay que liberarla en Configuración → Teclado. Pasa igual en cualquier app.

**Falta a mano**
- En Cinnamon real: cambiar un atajo desde Preferencias → Atajos y comprobar que funciona al momento y que aparece en Configuración → Teclado → Atajos → Personalizados.

### 2026-12-17 — Fase 2: atajos nativos, conflictos y primer arranque ✅
**Hecho**
- **2.1** `src/shortcuts.rs`: registra y quita los atajos personalizados de Cinnamon con `gio::Settings`, sin Python. Antes de abrir nada comprueba que existan los esquemas (`SettingsSchemaSource::lookup`), porque `Settings::new` aborta el proceso si falta. Lo puro va aparte con tests (`plan`, `normalize`, `is_ours`, `valid_id`): qué entradas viejas borrar, qué `customN` libres usar, el `custom-list` final y la desinstalación.
  - CLI: `canela --setup-shortcuts [RUTA]` y `canela --remove-shortcuts`. Corren antes de crear la `gtk::Application`, así que no necesitan la instancia ni la pantalla.
  - `install.sh` y `uninstall.sh` usan el binario. `packaging/shortcuts.py` se borró. `is_ours` también reconoce las entradas que creó el viejo script.
  - Robustez: un id inválido en `custom-list` (vacío o con `/`) hacía abortar a GLib al abrir la ruta. Ahora se conserva en la lista sin abrirlo. Se encontró con el e2e.
- **2.2** Conflictos: antes de registrar se leen todos los atajos de tipo `as` de `org.cinnamon.desktop.keybindings`, `.wm`, `.media-keys` y `org.cinnamon.muffin.keybindings`, más los personalizados ajenos. Se comparan normalizados (`<Primary><Super>V` = `<Super><Control>v`). Si choca, ese atajo no se registra y se avisa con quién choca; los demás sí se registran.
- **2.3** Primer arranque (no existe `config.toml`): una compilación **release** registra los atajos con la ruta del propio binario y muestra la notificación "Canela está lista", con los atajos o con los que quedaron en conflicto. En dev nunca se registran atajos, porque apuntarían a `target/debug` y reemplazarían a los de la instalada.
- e2e: sección "Atajos" (8 comprobaciones en release, 7 en dev) en **GSettings de prueba**: `GSETTINGS_BACKEND=keyfile` en el HOME temporal, nunca el dconf real. Cubre el primer arranque, Super+V, el conflicto con un atajo personalizado ajeno y con uno de Cinnamon (`show-desktop`), la idempotencia, que el ajeno no se toque y `--remove-shortcuts`. Todos los scripts en Xvfb fijan ahora `GSETTINGS_BACKEND=keyfile`. La CI instala `cinnamon-desktop-data` (los esquemas) para correr esta parte.

**Falta a mano**
- Ver la notificación de bienvenida en Cinnamon real: con el `.deb`, o moviendo temporalmente `~/.config/canela/config.toml`.

### 2026-12-17 — 1.6 Uso prolongado (parcial)
**Hecho**
- `scripts/soak-test.sh` / `make soak` (Xvfb): 30 rondas de 20 textos + 2 imágenes nuevas, con abrir, buscar y cerrar, menú de clic derecho, emoji y caracteres. Mide la RAM y revisa `images/` contra la BD.
  - **RAM propia (anónima):** 28 → 35 MB mientras se llena el historial (filas y miniaturas). Desde la ronda 14 (300 elementos, el límite) queda estable: +0,4 MB entre las rondas 15 y 30. ~~El menú de clic derecho no pierde memoria~~: **falso**, el menú nunca llegaba a abrirse (ver Fase 5). Con el menú arreglado había una fuga de ~120 KB por apertura, ya corregida.
  - **`images/`:** el borrado de los más antiguos elimina también sus PNG, que se quedan en 28. 0 PNG huérfanos y 0 filas sin PNG en las 30 rondas.
  - La RSS en Xvfb llega a 124 MB porque cuenta enteras las bibliotecas y fuentes compartidas, ya que casi no hay otros procesos. No se usa como criterio.
- Medida de memoria aclarada: en la sesión real la Canela instalada tiene RSS 57 MB, pero su costo real (PSS) es ≈ 20 MB y su memoria propia 13 MB. Lo demás son GTK, librsvg y fuentes, compartidas con el escritorio. El criterio "< 80 MB" de NF-02 se mide como PSS.
- `scripts/mem-log.sh` / `make memlog`: registra cada 5 min el RSS, PSS y RAM propia de la Canela instalada, más la cantidad de elementos e imágenes y el tamaño de `images/`, en `target/mem/real.csv`. Resumen con `scripts/mem-log.sh --report`. Solo lee `/proc` y cuenta filas (BD en solo lectura).
- Sin cambios en el código de la app.

**Falta para cerrar 1.6 (Abel)**
- Dejar `make memlog` corriendo un día de uso normal y luego `scripts/mem-log.sh --report`: PSS < 80 MB y sin crecimiento sostenido.

**Nota**
- El tamaño de `images/` está acotado por `max_history` (300), salvo las imágenes fijadas o etiquetadas, que no se borran nunca. Con capturas de pantalla grandes (1–3 MB cada una) puede ocupar varios cientos de MB: es lo esperado.

### 2026-12-17 — 1.5 Tema oscuro ✅
**Hecho**
- `scripts/themes/contrast.py`: mide el contraste WCAG con los colores reales de cada tema (`theme_base_color`, `theme_selected_bg_color`…). Aplica las opacidades del CSS y la paleta de etiquetas, leídas de `src/ui/mod.rs`.
- `scripts/themes-test.sh` / `make themes` (Xvfb, `settings.ini` con el tema y los iconos Mint-Y-Sand): mide el contraste y deja capturas de las 3 pestañas por tema, más `target/themes/resumen.png`. Probados Mint-Y, Mint-Y-Dark, **Mint-Y-Dark-Aqua (el de Abel)**, Mint-X, Mint-L-Dark, Mint-L-Darker y Adwaita-dark: **7/7 AA**.
- Problemas encontrados y corregidos:
  - **Etiquetas:** con un solo color por etiqueta, en temas oscuros fallaban rojo, morado y marrón (≈2,3–2,9:1), y en claros naranja, amarillo, verde y gris (hasta 1,37:1). Ahora `TAG_COLORS` tiene una variante para fondo claro y otra para fondo oscuro, las dos ≥ 3:1. `ui/theme.rs` elige según la luminancia de `theme_base_color` y genera el CSS de `.tag-N`. El menú de etiquetas usa el mismo color. Si cambia `gtk-theme-name` o `gtk-application-prefer-dark-theme`, se vuelve a aplicar (ADR-015).
  - **Fila seleccionada:** el subtítulo (opacidad 0,75) y el número (0,55) bajaban a 1,6–2,4:1 sobre el color de acento. Ahora van con opacidad 1, igual que el texto del tema.
  - **Icono de código:** `text-x-script-symbolic` no existe en Mint-Y ni en Adwaita, y GTK caía a un icono de color. Ahora usa `utilities-terminal-symbolic`, con respaldo `text-x-generic-symbolic`.
- Tests: `theme::tests` comprueba las 9 etiquetas contra los fondos reales de los temas claros y oscuros, la detección de tema oscuro y el CSS generado.

**Límite (del tema, no de Canela)**
- El texto de la fila seleccionada (blanco sobre el acento) da 2,2–3,05:1 en los temas Mint. Lo define el tema y es igual en todas las apps de Mint; Canela no lo cambia (ADR-015).

**Falta a mano**
- Cambiar de tema en Configuración → Temas con Canela abierta: las franjas de etiqueta deben pasar a la paleta clara u oscura sin reiniciar. En Xvfb no hay `xsettings` para probarlo.

### 2026-12-17 — 1.4 Multimonitor y HiDPI ✅
**Hecho**
- La posición de la ventana pasa a una función pura, `ui::place`, con tests que usan la disposición real de Abel: 1366×768+0+259, 1920×1080+1366+81 y 1920×1080+3286+0. Se prueba que la ventana nunca se salga del monitor, ni siquiera desde las 4 esquinas de cada uno.
- `ui::nearest_rect`: si el puntero cae en un hueco entre monitores, se elige el monitor más cercano. Antes `gdk::Display::monitor_at_point` devolvía uno cualquiera; con xdotool se vio abrir en el monitor del extremo opuesto. Con un ratón físico no pasa, porque Muffin no deja el puntero en los huecos.
- `scripts/screens-test.sh` / `make screens`: en la sesión real, con la instancia dev, lleva el puntero al centro y a las 4 esquinas de cada monitor, más los huecos. En cada punto abre Canela y comprueba que la ventana quede entera en el monitor del puntero. Al final devuelve el puntero a su sitio, sin clics ni teclas. Resultado: **18/18**, siempre por encima del panel (respeta el área de trabajo).
- HiDPI: las miniaturas de imagen salían borrosas con escala 2, porque eran 96×48 px estirados. Ahora se cargan a 96N×48N px y se dibujan como superficie de cairo con escala N (`GdkPixbufExt::create_surface`); la caché va por (id, escala).
- `scripts/hidpi-test.sh` (dentro de `make e2e` y la CI): Xvfb con `GDK_SCALE=2`. Comprueba el tamaño físico de la ventana y deja capturas en `target/hidpi/`. La ventana pide 447 px lógicos de ancho (la cabecera no entra en 440), así que GTK la ensancha un poco; no se corta nada.

**Limitaciones**
- Xvfb no sirve para simular varios monitores: ignora `xrandr --setmonitor` y con Xinerama solo aparece uno. Por eso la prueba multimonitor corre en la sesión real.
- No hay un monitor HiDPI real; la escala 2× solo se probó en Xvfb.
- La Canela instalada no tiene estos arreglos hasta reinstalarla (`./install.sh`).

### 2026-12-17 — Atajo del portapapeles: Super+V
- Pedido de Abel: el portapapeles pasa de Super+Shift+V a **Super+V** (como Win+V en Windows). Antes se comprobó que Super+V no estaba asignado en Cinnamon (`gsettings list-recursively`) ni en los atajos personalizados.
- Cambiado en `packaging/shortcuts.py`, `install.sh`, README, ARCHITECTURE y REQUIREMENTS. Emoji, caracteres e incógnito siguen igual.
- Quien ya tenga Canela instalada debe volver a registrar los atajos: `canela --setup-shortcuts` (o `./install.sh`).

### 2026-12-17 — 1.3 Captura real ✅
**Hecho**
- `scripts/capture-test.sh` / `make capture` (Xvfb aislado, perfiles temporales, sin red): copia desde apps reales y mira qué guardó Canela en la BD de prueba. Resultado 4/4, estable en 2 corridas:
  - gnome-screenshot `-c` → imagen 1280×800. gnome-screenshot termina en cuanto copia y deja la imagen al gestor del portapapeles (`SAVE_TARGETS`); sin él la imagen se pierde antes de que Canela la lea. En Cinnamon ese gestor es `csd-clipboard` (en tu sesión es el dueño de `CLIPBOARD_MANAGER`), así que la prueba lo arranca también.
  - Firefox, clic derecho → Copy Image → imagen 200×120. Firefox ofrece `text/html` + `image/*` sin `text/plain`, así que se guarda como imagen (correcto).
  - Nemo, 2 archivos (uno con espacio y ñ) + Ctrl+C → un elemento de tipo archivo con las 2 URIs.
  - OnlyOffice (en lugar de LibreOffice), texto en negrita → texto.
- Gestores de contraseñas en `make e2e` (ahora 12 comprobaciones): `scripts/e2e/copy-secret.py` copia como KeePassXC (con `x-kde-passwordManagerHint`) y no se guarda; el control sin la pista sí se guarda. Necesita `python3-gi` (agregado a `make setup` y a la CI).
- Sin cambios en el código de la app.

**Pruebas a mano (Abel, Cinnamon real)**
- ~~**Flameshot**~~ ✓ a mano (2026-12-17, Cinnamon real, Flameshot 12.1): la captura copiada (targets de Qt: `application/x-qt-image`, `image/png`…) se guardó como imagen, y al elegirla en Canela se pegó bien. No se automatizó: Flameshot es instancia única por usuario y la orden de la prueba podía llegar al Flameshot de la sesión.
- ~~**KeePassXC real**~~ ✓ a mano (KeePassXC 2.8.0, Flatpak): la copia trae `x-kde-passwordManagerHint` y Canela no la guardó; al vencer el tiempo, KeePassXC vacía el portapapeles (`targets = []`) y no pasa nada.
- LibreOffice no está instalado; el texto con formato se cubrió con OnlyOffice.

**Problemas conocidos nuevos**
- Sin gestor del portapapeles (otros escritorios), lo que copian las apps que terminan enseguida (gnome-screenshot) no llega al historial. En Cinnamon no pasa. Relacionado con ADR-009 / tarea 6.1: Canela podría hacer de `CLIPBOARD_MANAGER` si hace falta fuera de Cinnamon.

### 2026-12-17 — 1.2 Pegado real (parcial)
**Hecho**
- `scripts/paste-test.sh` / `make paste`: en Xvfb + Openbox con bus propio, abre las apps reales instaladas con HOME y perfiles temporales y sin red (proxy a 127.0.0.1:9), copia un texto con ñ, tildes y emoji (o una imagen, o un archivo), lo elige en Canela con Enter y lee el resultado real: archivo guardado (xed, VS Code), título de la página (Firefox, Chrome), bytes recibidos (gnome-terminal) o archivo copiado (Nemo).
- Resultado: **8/8**, estable en 2 corridas seguidas. Luego se agregó OnlyOffice (Flatpak, `--unshare=network`; se lee con Ctrl+A/Ctrl+C dentro del X virtual): texto e imagen ✓. El script solo cierra la instancia de OnlyOffice que abrió, nunca las tuyas. No hizo falta cambiar `paste_delay_ms` (120 ms) ni `terminal_classes`. Tabla abajo.
- No corre en CI (necesita esas apps instaladas).

**Falta para cerrar 1.2**
- LibreOffice Writer y Tilix: no están instalados en esta máquina (OnlyOffice cubre el caso de un procesador de textos). `paste-test.sh` no tiene prueba para ellos todavía.
- A mano en Cinnamon real (Abel): pegar con Super+V → Enter en Firefox, LibreOffice, una terminal y VS Code (editor y terminal integrada). Es lo único que el X virtual no cubre: que Muffin devuelva el foco a la app antes de los 120 ms.

### 2026-12-17 — 1.1 Foco con Muffin (parcial)
**Hecho**
- `scripts/focus-test.sh` / `make focus`: en la sesión real, con la instancia dev, activa cada app abierta, abre Canela y comprueba ventana activa (`_NET_ACTIVE_WINDOW`), foco de teclado y que no tenga `_NET_WM_STATE_DEMANDS_ATTENTION` (la notificación "está lista"). No envía teclas.
- Resultado: **60/60 con foco** (20 × Nemo, gnome-terminal, xed). Control negativo: al activar otra ventana, Canela se oculta y el detector lo ve (además confirma `hide_on_focus_out` en Muffin).
- No hizo falta cambiar código: ADR-007 (`present_with_time` + `_NET_ACTIVE_WINDOW` con fuente pager) funciona en Muffin.

**Falta para cerrar 1.1 (a mano, Abel)**
- Probar con los **atajos reales** (Super+V, Super+Ctrl+V, Super+Ctrl+C) desde Firefox, LibreOffice, Nemo y una terminal: ~20 veces, que se pueda escribir de inmediato en el buscador y no aparezca "Canela está lista". La Canela instalada (0.1.0) tiene el mismo código de foco, así que sirve sin reinstalar.
- `make focus` con Firefox y LibreOffice abiertos (aquí no lo estaban).

### 2026-12-17 — Paso 0: reconstruir el kit de desarrollo
El commit inicial (`0864da9`) mezclaba código de **antes** del kit con docs de **después**: no compilaba
(`src/ui.rs` y `src/ui/mod.rs` a la vez), no tenía `Makefile`, CI, tests, instancia dev, `debug!` ni migraciones,
y traía un binario en `bin/`. Todo lo que este archivo decía de la sesión inicial sobre esas piezas era falso.

**Hecho**
- Borrado `src/ui.rs` (copia vieja de antes de dividir `ui/`). `bin/` fuera del repo y en `.gitignore`; `install.sh` ahora siempre compila.
- 2 errores de clippy (`collapsible_if`) en `chars.rs` y `db.rs`.
- Instancia dev (ADR-010): en debug `APP_ID = io.github.canela.Canela.Devel` y carpetas `canela-dev` (`DIR_NAME` en `main.rs`).
- Macro `crate::debug!` + `debug_enabled()`; logs en arranque, órdenes, captura y pegado.
- Migraciones versionadas (`MIGRATIONS` + `PRAGMA user_version`) y `Db::open_at`. La migración 1 es el esquema 0.1.0 con `IF NOT EXISTS`, así que las BD existentes se migran sin pérdida (test `migra_bd_de_la_0_1_0`).
- 26 tests unitarios: clip (6), db (10), emoji (5), chars (3), config (3).
- `convert_color` no convertía `#rgba` / `#rrggbbaa` (GTK3 no los entiende) aunque `is_color` los acepta: ahora sí.
- `Makefile` (setup, check, e2e, dev, open-*, install, deb, emoji-data), `[package.metadata.deb]` en `Cargo.toml`, CI en `.github/workflows/ci.yml`, comandos en `.claude/commands/`.
- **e2e:** fallaba 5/10 porque el historial quedaba vacío. No era la captura: en el bus de prueba
  (`dbus-run-session`) GTK activa `xdg-desktop-portal`, que espera 25 s a `org.freedesktop.secrets`, y el script copiaba
  a los 1,5 s, antes de que la instancia arrancara. Ahora el e2e usa un bus sin activación de servicios
  (`scripts/e2e/session-bus.conf`, ADR-013) y espera a que exista la BD: arranque en ~100 ms, 10/10 estable.

**Sin verificar**
- La CI de GitHub no se ha ejecutado (no hay remoto configurado).
- `make deb` (falta `cargo-deb`) e `install.sh` (toca la sesión real; no se ejecutó).
- Las cifras de rendimiento de ARCHITECTURE/README (~35 ms, ~45 MB) vienen de la sesión anterior; no se volvieron a medir.

**Problemas conocidos nuevos**
- En una sesión real el portal ya está corriendo, así que no debería haber demora; si al iniciar sesión Canela tarda
  en responder, sospechar de la misma activación de portales (revisar en 1.1).
- La Canela instalada en esta máquina (`~/.local/bin/canela`) es la 0.1.0 vieja y usa el mismo ID que la release nueva.

### 2026-12-17 — Sesión inicial (MVP + kit de desarrollo)
**Hecho**
- MVP completo (Fase 0): portapapeles, emoji, caracteres, pegado automático, incógnito, D-Bus, CLI.
- Instalador de usuario, atajos de Cinnamon (`packaging/shortcuts.py`), autostart, `.deb` con cargo-deb.
- Instancia dev separada, `debug!`, migraciones versionadas, `Db::open_at`.
- `ui.rs` dividido en `ui/{mod,clipboard,emoji_page,chars_page,keys}.rs`.
- ~~Tests unitarios, Makefile, CI de GitHub~~ — no estaban en el commit; se hicieron en el Paso 0 (arriba).
- Docs: CLAUDE.md, ARCHITECTURE, EXTENDING, REQUIREMENTS, PHASES, DECISIONS, PROMPTS.

**Verificado solo en Xvfb + Openbox (Ubuntu 24.04)**, no en Cinnamon real: foco, pegado, multimonitor y tema oscuro quedan para la Fase 1.

**Problemas conocidos**
- ~~Buscar "corazon" pone 💔 antes que ❤️~~: resuelto en 6.8.
- ~~Los cambios en `config.toml` requieren reiniciar~~: recarga en caliente desde la 3.2.
- ~~Si la app de origen se cierra, lo copiado deja de estar en el portapapeles~~: resuelto en 6.1 (ADR-019).
- ~~Iconos simbólicos que caen a color~~: verificado en 1.5 con Mint-Y-Sand; solo fallaba el de código (`text-x-script-symbolic` no existe en ningún tema), cambiado.

## Tabla de pegado por app (Fase 1.2)

Automático = `make paste` (Xvfb + Openbox, apps reales con perfil temporal). A mano = en Cinnamon real (pendiente).

| App | Texto | Imagen | Archivos | Notas |
|---|---|---|---|---|
| Firefox | ✓ auto | ✓ auto | — | textarea / contenteditable |
| Chrome | ✓ auto | ✓ auto | — | |
| LibreOffice Writer | sin probar | sin probar | — | no instalado aquí; se probó OnlyOffice en su lugar |
| OnlyOffice (Flatpak) | ✓ auto | ✓ auto | — | documento de texto; el 🌮 se pega bien pero la fuente del Flatpak lo dibuja como cuadro |
| xed | ✓ auto | — | — | |
| gnome-terminal | ✓ auto | — | — | Ctrl+Shift+V (clase `gnome-terminal-server`) |
| Tilix | sin probar | — | — | no instalado; la clase `tilix` ya está en `terminal_classes` |
| VS Code | ✓ auto | — | — | editor; la terminal integrada (clase `code`) recibe Ctrl+V: probar a mano |
| Nemo | — | sin probar | ✓ auto | pega el archivo como copia |
