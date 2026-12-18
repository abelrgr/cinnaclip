# Fases de desarrollo

Regla: se trabaja **una fase a la vez**, en orden, salvo que el usuario indique otra cosa. Cada tarea se marca `[x]` solo cuando cumple sus criterios y `make check` pasa (y `make e2e` si toca UI). Fase activa: ver `PROGRESS.md`.

---

## Fase 0 — MVP ✅

- [x] Historial con 6 tipos, búsqueda, fijar, etiquetas, filtros, borrar, limpiar
- [x] Emoji (es/en, tonos, recientes) y mapa de caracteres (bloques, nombre/código, recientes)
- [x] Pegado automático con XTest; terminales con Ctrl+Shift+V
- [x] Incógnito, ignorar secretos, D-Bus, CLI
- [x] Instalador de usuario, atajos de Cinnamon, autostart, .deb
- [x] Paso 0 (2026-12-17): reconstruir el kit que faltaba en el commit — compila, `Makefile`, instancia dev, `debug!`, migraciones, 26 tests, e2e estable (10/10), CI (sin ejecutar aún)

---

## Fase 1 — Validación en Cinnamon real

Objetivo: confirmar en el escritorio real lo que en Xvfb no se puede probar, y corregir lo que falle.

- [ ] **1.1 Foco con Muffin.** Abrir con cada atajo desde Firefox, Nemo, terminal y LibreOffice: la ventana debe recibir el foco y el teclado de inmediato (sin notificación "está lista").
  *Criterio:* 20 aperturas seguidas, 0 fallos de foco. Si falla, documentar en DECISIONS y probar alternativas (`set_type_hint(Utility)`, `set_urgency_hint`, `gdk_window_focus`).
  *Estado (2026-12-17):* `make focus` → 60/60 con foco (Nemo, gnome-terminal, xed) abriendo por línea de comandos. **Falta (a mano):** con los atajos reales y desde Firefox y LibreOffice.
- [ ] **1.2 Pegado real.** Pegar en: Firefox, Chrome, LibreOffice Writer, gedit/xed, gnome-terminal, Tilix, VS Code, Nemo (archivos).
  *Criterio:* tabla en PROGRESS con ✓/✗ por app; `paste_delay_ms` ajustado si hace falta; clases de terminal faltantes agregadas a `terminal_classes`.
  *Estado (2026-12-17):* `make paste` → 10/10 (xed, gnome-terminal, VS Code, Firefox texto+imagen, Chrome texto+imagen, OnlyOffice texto+imagen, Nemo archivos), sin cambiar `paste_delay_ms`. **Falta:** LibreOffice y Tilix (no instalados; sin prueba en el script) y una pasada a mano en Cinnamon real (que la app recupere el foco a tiempo en Muffin).
- [x] **1.3 Captura real.** Imágenes desde Firefox y capturas de pantalla (gnome-screenshot / Flameshot), archivos desde Nemo, texto enriquecido desde LibreOffice, KeePassXC (no debe guardarse).
  *Estado (2026-12-17):* `make capture` → 4/4 estable (gnome-screenshot, Firefox "Copy Image", Nemo con 2 archivos, OnlyOffice con formato en lugar de LibreOffice). Secretos: `make e2e` simula la pista de KeePassXC (con control). Flameshot y KeePassXC ✓ a mano en Cinnamon real. LibreOffice no está instalado: el texto con formato se probó con OnlyOffice.
- [x] **1.4 Multimonitor y HiDPI.** La ventana aparece en el monitor del puntero y no se corta; con escalado 2× las miniaturas y la grilla se ven bien.
  *Estado (2026-12-17):* `make screens` en la sesión real (3 monitores desalineados) → 18/18 entera en el monitor del puntero, incluidas las esquinas. Escala 2× en Xvfb (`make e2e`): ventana al doble y miniaturas nítidas tras el arreglo; grillas bien. No hay monitor HiDPI real para probar.
- [x] **1.5 Tema oscuro.** Mint-Y-Dark y Mint-X: contraste correcto de filas, etiquetas y barra de estado (ajustar `CSS` en `ui/mod.rs`).
  *Estado (2026-12-17):* `make themes` → contraste WCAG AA en 7 temas (Mint-Y, Mint-Y-Dark, Mint-Y-Dark-Aqua, Mint-X, Mint-L-Dark, Mint-L-Darker, Adwaita-dark) y capturas revisadas. Etiquetas con paleta clara/oscura según el tema (ADR-015). Falta a mano: cambiar de tema con Canela abierta.
- [ ] **1.6 Uso prolongado.** 1 día de uso: RAM estable (< 80 MB), sin crecimiento de `images/` fuera de lo esperado.
  *Estado (2026-12-17):* `make soak` (660 textos + 60 imágenes, 30 rondas en Xvfb) → RAM propia estable en 35 MB una vez lleno el historial, 0 PNG huérfanos. **Falta:** un día real con `make memlog` (ahora PSS ≈ 20 MB).

---

## Fase 2 — Primer arranque y atajos nativos ✅ (2026-12-17; falta ver la notificación de bienvenida en Cinnamon real)

- [x] **2.1 `canela --setup-shortcuts` en Rust** con `gio::Settings` (comprobar antes con `SettingsSchemaSource::default().lookup("org.cinnamon.desktop.keybindings", true)`, porque `Settings::new` aborta si el esquema no existe). Reemplaza a `shortcuts.py` en install.sh y en el .deb.
  *Criterio:* mismo resultado que `shortcuts.py` (idempotente, no duplica, `--remove-shortcuts` limpia); test e2e con `GSETTINGS_BACKEND=keyfile`.
- [x] **2.2 Detección de conflictos.** Antes de registrar, buscar el binding en `org.cinnamon.desktop.keybindings.*` y en los custom existentes; avisar y no pisar.
- [x] **2.3 Primer arranque.** Si no hay config, registrar atajos (si es Cinnamon) y mostrar una notificación de bienvenida con el atajo principal. Así el .deb funciona sin pasos manuales.

---

## Fase 3 — Preferencias ✅ (2026-12-17; falta probar a mano en Cinnamon real la captura de atajos)

- [x] **3.1 Ventana de preferencias** (ventana normal, no popover; se abre desde el menú ☰ y con `canela --preferences`): todas las claves de `Config` agrupadas (General, Portapapeles, Emoji, Pegado, Avanzado).
- [x] **3.2 Recarga en caliente:** `gio::FileMonitor` sobre `config.toml`; aplicar tamaño, posición, tono, etc. sin reiniciar.
- [x] **3.3 Atajos globales editables** desde preferencias (captura de tecla → reescribir el custom keybinding).
- [x] **3.4 Lista de exclusión:** no guardar lo copiado desde ciertas apps (por `WM_CLASS` de la ventana activa al copiar).

---

## Fase 4 — Indicador en el panel ✅ (2026-12-17; 4.3 opcional, no hizo falta)

- [x] **4.1 Icono de bandeja** con StatusNotifierItem (crate `ksni`; Cinnamon lo muestra vía `xapp-sn-watcher`). Menú: Portapapeles, Emoji, Caracteres, Incógnito (casilla), Limpiar, Preferencias, Salir. Icono distinto en incógnito.
  *Nota:* `ksni` corre en su propio hilo → comunicar con GTK por `async_channel` + `glib::MainContext::spawn_local`.
- [x] **4.2 Opción `show_tray_icon`** en config.
- [ ] **4.3 (Opcional)** Applet nativo de Cinnamon (JS, "spice") que hable por D-Bus, si el icono de bandeja no convence.

---

## Fase 5 — Acciones personalizadas ✅ (2026-12-17)

- [x] **5.1 Modelo en config:**
  ```toml
  [[actions]]
  name = "Buscar en Google"
  kinds = ["text"]            # vacío = todos
  matches = ""                # regex opcional
  command = ["xdg-open", "https://www.google.com/search?q={text_url}"]
  default = false
  ```
  Variables: `{text}`, `{text_url}`, `{path}`, `{uri}`. Ejecutar con `std::process::Command` pasando argumentos (nunca vía shell) para evitar inyección.
- [x] **5.2 UI:** acciones en el menú contextual; la marcada `default` reemplaza a la acción por defecto de Ctrl+Enter.
- [x] **5.3 Acciones de ejemplo** incluidas: buscar en la web, abrir en editor, QR del texto, formatear JSON.

---

## Fase 6 — Pulido ✅ (2026-12-17)

- [x] 6.1 Conservar contenido al cerrar la app de origen. *Hecho de otra forma (ADR-019):* no se re-toma la propiedad al capturar (perdería formatos ricos); se restaura lo último solo cuando el dueño desaparece y nadie más lo recupera.
- [x] 6.2 Pegar como texto plano (Shift+Enter).
- [x] 6.3 Abrir junto al cursor de texto (AT-SPI caret) con fallback al puntero.
- [x] 6.4 Vista previa grande (imagen / texto largo) con la barra espaciadora presionada.
- [x] 6.5 Búsqueda difusa en historial (crate `nucleo` o similar).
- [x] 6.6 Sonidos opcionales (`canberra-gtk-play`).
- [x] 6.7 Emoji favoritos fijados.
- [x] 6.8 Mejorar ranking de emoji (coincidencia exacta de etiqueta/tag antes que prefijo: "corazon" → ❤️).

---

## Fase 7 — Distribución

- [ ] 7.1 Release en GitHub con .deb al crear un tag `v*` (extender CI).
- [x] 7.2 Interfaz en español e inglés, configurable (`language`). Sin gettext: tabla propia (ADR-021). Nombres de emoji en inglés desde emojibase 18.0.0.
- [x] 7.3 Icono propio (SVG) en `packaging/icons/` e instalarlo en hicolor.
- [ ] 7.4 Publicar como "spice" / en el gestor de software de Mint (evaluar requisitos).

---

## Fase 8 — Wayland (investigación)

- [ ] 8.1 Evaluar el estado de Cinnamon Wayland (protocolos de portapapeles `ext-data-control`, atajos globales por portal, posicionamiento) y decidir alcance.
