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
**Estado:** verificado en Openbox; **pendiente de verificar en Muffin** (Fase 1.1).

### ADR-008 · Datos de emoji de emojibase embebidos, filtrados por versión
**Decisión:** `data/emoji.tsv` generado desde emojibase (CLDR es + en + shortcodes de GitHub), embebido con `include_str!`; `emoji_max_version` (15.1 en Mint 22) oculta los que la fuente no dibuja.

### ADR-009 · No re-tomar la propiedad del portapapeles al capturar
**Contexto:** algunos gestores copian el contenido y se vuelven dueños para que sobreviva al cierre de la app de origen.
**Decisión (por ahora):** no hacerlo, para no perder formatos ricos (HTML, LibreOffice). El contenido sí persiste cuando se elige desde el historial (ahí Canela es la dueña).
**Revisar en:** Fase 6.1 (como opción).

### ADR-010 · Instancia de desarrollo separada
Las compilaciones debug usan `io.github.canela.Canela.Devel` y carpetas `canela-dev`, para desarrollar con la versión instalada activa.

### ADR-011 · Licencia GPL-3.0-or-later — **pendiente de confirmar por Abel**
Misma familia que Glyphous/Copyous/Pano (no se copió su código). Cambiar en `Cargo.toml` y `LICENSE` si se prefiere MIT/Apache.

### ADR-012 · Nombre "Canela" — **provisional**
Ver receta 10 de `EXTENDING.md` para renombrar.
