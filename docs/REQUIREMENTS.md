# Requisitos

Objetivo: paridad funcional con [Glyphous](https://github.com/supSugam/glyphous) (portapapeles + emoji + mapa de caracteres de GNOME Shell) como **app nativa para Linux Mint / Cinnamon**, rápida y liviana.

Estados: ✅ hecho · 🟡 parcial · ⬜ pendiente. La columna "Fase" remite a `PHASES.md`.

## Portapapeles

| ID | Requisito | Estado | Fase |
|---|---|---|---|
| CB-01 | Guardar texto, código, enlaces, colores, imágenes y archivos | ✅ | 0 |
| CB-02 | Abrir junto al puntero del mouse | ✅ | 0 |
| CB-03 | Abrir junto al cursor de texto (caret) | ✅ (`open_at = "caret"`, AT-SPI) | 6 |
| CB-04 | Fijar elementos | ✅ | 0 |
| CB-05 | 9 etiquetas de color + filtro por etiqueta | ✅ | 0 |
| CB-06 | Acciones del portapapeles configurables por el usuario | ✅ (`[[actions]]`, menú y Ctrl+Enter) | 5 |
| CB-07 | Acción por defecto por tipo (abrir enlace/archivo, convertir color) | ✅ | 0 |
| CB-08 | Modo incógnito (no guardar) con aviso | ✅ | 0 |
| CB-09 | Búsqueda en el historial | ✅ | 0 |
| CB-10 | Filtrar por tipo (Ctrl+Tab) y solo fijados (Alt) | ✅ | 0 |
| CB-11 | Borrar elemento; los fijados/etiquetados piden Shift | ✅ | 0 |
| CB-12 | Pegar automáticamente en la app anterior (en terminales, Ctrl+Shift+V, Shift+Insert o Ctrl+V, configurable) | ✅ | 0 |
| CB-13 | Ignorar contenido marcado como secreto por gestores de contraseñas | ✅ | 0 |
| CB-14 | Límite de historial configurable (fijados/etiquetados no cuentan) | ✅ | 0 |
| CB-15 | Limpiar historial (todo / conservar fijados y etiquetados) | ✅ | 0 |
| CB-16 | Conservar el contenido cuando la app de origen se cierra | ✅ (`keep_clipboard`) | 6 |
| CB-17 | Pegar como texto plano | ✅ (Shift+Enter) | 6 |
| CB-18 | Sonidos de copiado (opcional) | ✅ (`sounds`) | 6 |
| CB-19 | No guardar lo copiado desde ciertas apps (lista de exclusión por WM_CLASS) | ✅ | 3 |

## Emoji

| ID | Requisito | Estado | Fase |
|---|---|---|---|
| EM-01 | Todo el set Unicode por categorías | ✅ | 0 |
| EM-02 | Búsqueda (español e inglés, sin tildes, shortcodes) | ✅ | 0 |
| EM-03 | Tono de piel persistente | ✅ | 0 |
| EM-04 | Recientes | ✅ | 0 |
| EM-05 | Copiar o insertar directamente | ✅ | 0 |
| EM-06 | Ocultar emoji que la fuente instalada no dibuja | ✅ | 0 (por versión) |
| EM-07 | Favoritos fijados | ✅ (Ctrl+S, ★) | 6 |

## Mapa de caracteres

| ID | Requisito | Estado | Fase |
|---|---|---|---|
| CH-01 | Navegar por categorías (bloques Unicode) | ✅ | 0 |
| CH-02 | Buscar por nombre o código | ✅ | 0 |
| CH-03 | Recientes | ✅ | 0 |
| CH-04 | Copiar carácter o su código | ✅ | 0 |

## Integración y control

| ID | Requisito | Estado | Fase |
|---|---|---|---|
| IN-01 | Atajos globales Super+V, Super+Ctrl+V, Super+Ctrl+C, Super+Ctrl+Shift+V | ✅ | 0 |
| IN-02 | Atajos editables | ✅ (en Configuración de Cinnamon) | 0 |
| IN-03 | Atajos globales editables desde la app | ✅ (Preferencias → Atajos) | 3 |
| IN-04 | Interfaz D-Bus: Toggle, Show, Hide, ClearHistory(b) | ✅ (`org.gtk.Actions`) | 0 |
| IN-05 | Indicador en el panel | ✅ (StatusNotifierItem; `show_tray_icon`) | 4 |
| IN-06 | Ventana de preferencias | ✅ (`canela --preferences`) | 3 |
| IN-07 | Arranque automático | ✅ | 0 |
| IN-08 | Instalación sin root para el usuario | ✅ | 0 |
| IN-09 | Paquete .deb | ✅ | 0 |
| IN-10 | Registro de atajos sin Python (nativo) | ⬜ | 2 |
| IN-11 | Recarga de configuración sin reiniciar | ✅ | 3 |

## No funcionales

| ID | Requisito | Estado |
|---|---|---|
| NF-01 | Abrir la ventana en < 100 ms | ✅ ~35 ms |
| NF-02 | RAM < 80 MB (PSS: costo real, sin contar enteras las bibliotecas compartidas) | ✅ ~20 MB PSS en sesión real; 35 MB de RAM propia con el historial lleno (`make soak`) |
| NF-03 | Usa el tema del sistema (Mint-Y/X, claro/oscuro) | ✅ GTK3 |
| NF-04 | Interfaz en español | ✅ |
| NF-05 | Interfaz en español e inglés, configurable (tabla propia, ADR-021) | ✅ |
| NF-06 | Wayland | ⬜ Fase 8 |
| NF-07 | Funciona con distribución de teclado latinoamericana/española | ✅ (alternativas a `` ` ``) |
