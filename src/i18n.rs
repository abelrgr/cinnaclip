//! Idioma de la interfaz: español (el de las cadenas del código) o inglés (ADR-021).
//!
//! Cada texto visible se escribe en español dentro de `tr("…")` o `trf!("…", args)`; en inglés
//! se busca en la tabla `EN`. La prueba `todas_traducidas` lee el código y falla si alguna cadena
//! marcada no tiene traducción (o si la tabla tiene una que ya no se usa).
use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Es = 0,
    En = 1,
}

static LANG: AtomicU8 = AtomicU8::new(Lang::Es as u8);

pub fn current() -> Lang {
    if LANG.load(Ordering::Relaxed) == Lang::En as u8 {
        Lang::En
    } else {
        Lang::Es
    }
}

pub fn set(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

/// Idioma para el valor de `language` en config.toml: "es", "en" o "auto" (el del sistema).
pub fn resolve(setting: &str) -> Lang {
    match setting {
        "es" => Lang::Es,
        "en" => Lang::En,
        _ => from_env(|k| std::env::var(k).ok()),
    }
}

/// Idioma del sistema, como lo busca gettext: LANGUAGE (lista con «:»), LC_ALL, LC_MESSAGES, LANG.
/// Español si el primero que tenga valor empieza por «es»; si no, inglés.
fn from_env(var: impl Fn(&str) -> Option<String>) -> Lang {
    let first = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|k| var(k))
        .map(|v| v.split(':').next().unwrap_or("").trim().to_string())
        .find(|v| !v.is_empty());
    match first {
        Some(v) if v.starts_with("es") => Lang::Es,
        _ => Lang::En,
    }
}

/// Traduce un texto escrito en español al idioma actual.
pub fn tr(es: &'static str) -> &'static str {
    match current() {
        Lang::Es => es,
        Lang::En => EN_MAP.get(es).copied().unwrap_or(es),
    }
}

/// Reemplaza cada `{}` de la plantilla por el argumento que le toca, en orden.
pub fn fill(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut args = args.iter();
    let mut rest = template;
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        match args.next() {
            Some(a) => out.push_str(&a.to_string()),
            None => out.push_str("{}"),
        }
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

/// `trf!("Salir de {}", nombre)`: traduce la plantilla y luego rellena los `{}`.
#[macro_export]
macro_rules! trf {
    ($t:literal $(, $a:expr)* $(,)?) => {
        $crate::i18n::fill($crate::i18n::tr($t), &[$(&$a as &dyn std::fmt::Display),*])
    };
}

static EN_MAP: LazyLock<HashMap<&'static str, &'static str>> =
    LazyLock::new(|| EN.iter().copied().collect());

/// (español, inglés). Agrupado por archivo.
const EN: &[(&str, &str)] = &[
    // main.rs
    (
        "Super+V abre el historial del portapapeles, Super+Ctrl+V los emoji y Super+Ctrl+C los caracteres.",
        "Super+V opens the clipboard history, Super+Ctrl+V the emoji and Super+Ctrl+C the characters.",
    ),
    (
        "Algunos atajos ya estaban ocupados y no se tocaron: {}. Asígnalos en Configuración del sistema → Teclado → Atajos → Personalizados.",
        "Some shortcuts were already taken and were left alone: {}. Assign them in System Settings → Keyboard → Shortcuts → Custom Shortcuts.",
    ),
    (
        "Crea un atajo de teclado que ejecute «canela --clipboard» para abrir el historial.",
        "Create a keyboard shortcut that runs “canela --clipboard” to open the history.",
    ),
    ("Canela está lista", "Canela is ready"),
    (
        "Crea los atajos a mano con los comandos del README.",
        "Create the shortcuts by hand with the commands in the README.",
    ),
    (
        "Cambia esos atajos en Configuración del sistema → Teclado → Atajos.",
        "Change those shortcuts in System Settings → Keyboard → Shortcuts.",
    ),
    (
        "No se pudo saber la ruta de canela; pásala: --setup-shortcuts RUTA",
        "Could not find canela's path; pass it: --setup-shortcuts PATH",
    ),
    (
        "Opción desconocida: {} (usa --help)",
        "Unknown option: {} (see --help)",
    ),
    (
        "Atajos de Canela quitados: {}",
        "Canela shortcuts removed: {}",
    ),
    (
        "{}: NO registrado, ya lo usa {}",
        "{}: NOT registered, already used by {}",
    ),
    // shortcuts.rs
    ("Canela: portapapeles", "Canela: clipboard"),
    ("Canela: emoji", "Canela: emoji"),
    ("Canela: mapa de caracteres", "Canela: character map"),
    ("Canela: modo incógnito", "Canela: incognito mode"),
    ("Sin atajo", "No shortcut"),
    ("atajo vacío", "empty shortcut"),
    (
        "no se encontró Cinnamon (esquema org.cinnamon.desktop.keybindings)",
        "Cinnamon was not found (schema org.cinnamon.desktop.keybindings)",
    ),
    ("el atajo personalizado «{}»", "the custom shortcut “{}”"),
    ("«{}» de Cinnamon ({})", "Cinnamon's “{}” ({})"),
    // db.rs
    ("Texto", "Text"),
    ("Código", "Code"),
    ("Enlace", "Link"),
    ("Color", "Color"),
    ("Imagen", "Image"),
    ("Archivo", "File"),
    // actions.rs
    ("Buscar en la web", "Search the web"),
    ("Abrir en el editor de texto", "Open in the text editor"),
    ("Formatear JSON", "Format JSON"),
    (
        "Código QR (pegarlo como imagen)",
        "QR code (paste it as an image)",
    ),
    (
        "{} no aplica a un elemento de tipo {}",
        "{} does not apply to an item of type {}",
    ),
    // clip.rs
    ("Canela: copiado", "Canela: copied"),
    // chars.rs
    ("Latín básico", "Basic Latin"),
    ("Latín-1 (acentos, ñ, ¿¡)", "Latin-1 (accents, ñ, ¿¡)"),
    ("Latín extendido A", "Latin Extended-A"),
    ("Latín extendido B", "Latin Extended-B"),
    ("Alfabeto fonético (IPA)", "Phonetic alphabet (IPA)"),
    ("Diacríticos combinables", "Combining diacritics"),
    ("Griego", "Greek"),
    ("Cirílico", "Cyrillic"),
    ("Hebreo", "Hebrew"),
    ("Árabe", "Arabic"),
    ("Devanagari", "Devanagari"),
    ("Tailandés", "Thai"),
    ("Latín extendido adicional", "Latin Extended Additional"),
    ("Puntuación general", "General punctuation"),
    ("Superíndices y subíndices", "Superscripts and subscripts"),
    ("Monedas", "Currency symbols"),
    ("Símbolos tipo letra (™ ℃ №)", "Letterlike symbols (™ ℃ №)"),
    ("Formas numéricas (½ Ⅻ)", "Number forms (½ Ⅻ)"),
    ("Flechas", "Arrows"),
    ("Operadores matemáticos", "Mathematical operators"),
    ("Técnicos varios (⌘ ⌫ ⏎)", "Miscellaneous technical (⌘ ⌫ ⏎)"),
    (
        "Alfanuméricos encerrados (① ⓐ)",
        "Enclosed alphanumerics (① ⓐ)",
    ),
    ("Dibujo de cajas", "Box drawing"),
    ("Elementos de bloque", "Block elements"),
    ("Formas geométricas", "Geometric shapes"),
    ("Símbolos varios (☀ ♥ ♫)", "Miscellaneous symbols (☀ ♥ ♫)"),
    ("Dingbats (✓ ✗ ❤)", "Dingbats (✓ ✗ ❤)"),
    ("Flechas suplementarias A", "Supplemental arrows A"),
    ("Braille", "Braille"),
    ("Flechas suplementarias B", "Supplemental arrows B"),
    (
        "Matemáticos varios B",
        "Miscellaneous mathematical symbols B",
    ),
    (
        "Símbolos y flechas varios",
        "Miscellaneous symbols and arrows",
    ),
    ("Puntuación suplementaria", "Supplemental punctuation"),
    ("Símbolos y puntuación CJK", "CJK symbols and punctuation"),
    ("Hiragana", "Hiragana"),
    ("Katakana", "Katakana"),
    ("Formas de ancho completo", "Fullwidth forms"),
    (
        "Alfanuméricos matemáticos (𝐀 𝔸 𝓐)",
        "Mathematical alphanumerics (𝐀 𝔸 𝓐)",
    ),
    ("Fichas de dominó", "Domino tiles"),
    ("Naipes", "Playing cards"),
    (
        "Símbolos y pictogramas varios",
        "Miscellaneous symbols and pictographs",
    ),
    ("Formas geométricas extendidas", "Geometric shapes extended"),
    ("Flechas suplementarias C", "Supplemental arrows C"),
    (
        "Símbolos para computación antigua",
        "Symbols for legacy computing",
    ),
    // emoji.rs
    ("Caritas y emociones", "Smileys and emotion"),
    ("Personas y cuerpo", "People and body"),
    ("Animales y naturaleza", "Animals and nature"),
    ("Comida y bebida", "Food and drink"),
    ("Viajes y lugares", "Travel and places"),
    ("Actividades", "Activities"),
    ("Objetos", "Objects"),
    ("Símbolos", "Symbols"),
    ("Banderas", "Flags"),
    // ui/mod.rs
    ("Rojo", "Red"),
    ("Naranja", "Orange"),
    ("Amarillo", "Yellow"),
    ("Verde", "Green"),
    ("Azul", "Blue"),
    ("Morado", "Purple"),
    ("Rosa", "Pink"),
    ("Marrón", "Brown"),
    ("Gris", "Gray"),
    ("Portapapeles", "Clipboard"),
    ("Emoji", "Emoji"),
    ("Caracteres", "Characters"),
    (
        "Enter copiar · Ctrl+Enter acción · ⇧Enter texto · Ctrl+S fijar · Ctrl+` etiqueta · Supr borrar",
        "Enter copy · Ctrl+Enter action · ⇧Enter text · Ctrl+S pin · Ctrl+` tag · Del delete",
    ),
    ("Menú", "Menu"),
    (
        "Modo incógnito: no guardar lo que se copie (Super+Ctrl+Shift+V)",
        "Incognito mode: don't save what you copy (Super+Ctrl+Shift+V)",
    ),
    (
        "Nada por aquí todavía.\nCopia algo y aparecerá en esta lista.",
        "Nothing here yet.\nCopy something and it will show up in this list.",
    ),
    ("Recientes", "Recent"),
    (
        "Favoritos (Ctrl+S sobre un emoji)",
        "Favorites (Ctrl+S on an emoji)",
    ),
    ("Tono de piel", "Skin tone"),
    (
        "Limpiar historial (conserva fijados y etiquetados)",
        "Clear history (keeps pinned and tagged items)",
    ),
    ("Borrar TODO el historial…", "Delete the WHOLE history…"),
    ("Preferencias…", "Preferences…"),
    ("Abrir config.toml", "Open config.toml"),
    (
        "¿Seguro? Haz clic otra vez para borrar todo",
        "Sure? Click again to delete everything",
    ),
    ("Buscar en el historial…", "Search the history…"),
    (
        "Buscar emoji (español o inglés)…",
        "Search emoji (English or Spanish)…",
    ),
    (
        "Buscar por nombre o código (U+00E9)…",
        "Search by name or code (U+00E9)…",
    ),
    ("Modo incógnito activado", "Incognito mode on"),
    ("Modo incógnito desactivado", "Incognito mode off"),
    (
        "Lo que copies no se guardará en el historial.",
        "What you copy won't be saved in the history.",
    ),
    (
        "El historial vuelve a guardar lo que copies.",
        "The history saves what you copy again.",
    ),
    ("Salir de {}", "Quit {}"),
    // ui/clipboard.rs
    ("ahora", "now"),
    ("hace {} min", "{} min ago"),
    ("hace {} h", "{} h ago"),
    ("hace {} d", "{} d ago"),
    ("{} archivos: {}", "{} files: {}"),
    ("Etiqueta: {}", "Tag: {}"),
    ("🕶 Incógnito", "🕶 Incognito"),
    ("Imagen {}×{}", "Image {}×{}"),
    ("Copiar", "Copy"),
    ("Abrir enlace", "Open link"),
    ("Abrir archivo", "Open file"),
    (
        "Copiar en otro formato (hex ↔ rgb)",
        "Copy in another format (hex ↔ rgb)",
    ),
    (
        "Pegar como texto (rutas)  ·  Shift+Enter",
        "Paste as text (paths)  ·  Shift+Enter",
    ),
    ("Quitar fijado", "Unpin"),
    ("Fijar", "Pin"),
    ("Sin etiqueta", "No tag"),
    ("Eliminar", "Delete"),
    (
        "Está fijado o etiquetado: usa Shift+Supr para borrarlo.",
        "It is pinned or tagged: use Shift+Del to delete it.",
    ),
    ("no se encontró el programa «{}»", "program “{}” not found"),
    (
        "el programa terminó con error",
        "the program ended with an error",
    ),
    ("la salida no es una imagen", "the output is not an image"),
    ("No se pudo ejecutar «{}»", "Could not run “{}”"),
    // ui/emoji_page.rs
    (
        "{}  {}{}   ·   Enter: copiar y pegar · Ctrl+S: {}",
        "{}  {}{}   ·   Enter: copy and paste · Ctrl+S: {}",
    ),
    ("quitar de favoritos", "remove from favorites"),
    ("favorito", "favorite"),
    ("Sin resultados", "No results"),
    (
        "Sin favoritos: Ctrl+S sobre un emoji para agregarlo",
        "No favorites: Ctrl+S on an emoji to add it",
    ),
    ("Aún no hay emoji recientes", "No recent emoji yet"),
    // ui/chars_page.rs
    (
        "{}   {}   {}   ·   Ctrl+Enter: copiar código",
        "{}   {}   {}   ·   Ctrl+Enter: copy code",
    ),
    (
        "Aún no hay caracteres recientes",
        "No recent characters yet",
    ),
    ("Últimos:", "Last used:"),
    // ui/tray.rs
    ("{} (incógnito)", "{} (incognito)"),
    (
        "Modo incógnito: no se guarda lo que copies",
        "Incognito mode: what you copy is not saved",
    ),
    (
        "Clic: historial del portapapeles",
        "Click: clipboard history",
    ),
    ("Modo incógnito", "Incognito mode"),
    // ui/prefs.rs
    ("Preferencias de {}", "{} Preferences"),
    ("General", "General"),
    ("Junto al puntero", "Next to the pointer"),
    ("Centrada en el monitor", "Centered on the monitor"),
    ("Junto al cursor de texto", "Next to the text cursor"),
    ("Dónde abrir la ventana", "Where to open the window"),
    (
        "«Cursor de texto» funciona en las apps que exponen accesibilidad (GTK: xed, Nemo, terminal…); en las demás se usa el puntero.",
        "“Text cursor” works in apps that expose accessibility (GTK: xed, Nemo, terminal…); elsewhere the pointer is used.",
    ),
    ("Ancho de la ventana", "Window width"),
    ("Alto de la ventana", "Window height"),
    ("Icono en el panel", "Panel icon"),
    (
        "Clic: historial. Menú: emoji, caracteres, incógnito, limpiar y preferencias.",
        "Click: history. Menu: emoji, characters, incognito, clear and preferences.",
    ),
    ("Ocultar al perder el foco", "Hide when focus is lost"),
    (
        "Al hacer clic en otra ventana, Canela se cierra.",
        "Clicking another window closes Canela.",
    ),
    ("Nombres en las pestañas", "Tab names"),
    (
        "«Portapapeles», «Emoji» y «Caracteres» junto a su icono. Apagado: solo el icono.",
        "“Clipboard”, “Emoji” and “Characters” next to their icon. Off: icon only.",
    ),
    ("Idioma", "Language"),
    ("El del sistema", "System language"),
    (
        "Se aplica al reiniciar Canela.",
        "Applied when Canela restarts.",
    ),
    ("Reiniciar Canela", "Restart Canela"),
    ("Elementos en el historial", "Items in the history"),
    ("Búsqueda", "Search"),
    ("Por letras", "By letters"),
    ("Por palabras", "By words"),
    (
        "Por letras: basta con las letras en orden («glphus» encuentra «glyphous»). Por palabras: cada palabra tiene que estar tal cual, en cualquier orden. En las dos da igual usar mayúsculas o tildes.",
        "By letters: the letters in order are enough (“glphus” finds “glyphous”). By words: each word has to appear as written, in any order. Either way, case and accents don't matter.",
    ),
    (
        "Los fijados y etiquetados no cuentan ni se borran.",
        "Pinned and tagged items don't count and are never deleted.",
    ),
    (
        "Conservar lo copiado al cerrar la app",
        "Keep copied content when the app closes",
    ),
    (
        "Si cierras la app de la que copiaste, lo copiado sigue disponible para pegar.",
        "If you close the app you copied from, what you copied can still be pasted.",
    ),
    ("Sonido al copiar", "Sound when copying"),
    (
        "Un aviso suave al guardar algo nuevo, con el tema de sonido del sistema.",
        "A soft sound when something new is saved, from the system sound theme.",
    ),
    (
        "Necesita canberra-gtk-play (paquete gnome-session-canberra).",
        "Needs canberra-gtk-play (package gnome-session-canberra).",
    ),
    ("Canela: sonido activado", "Canela: sound on"),
    ("Guardar imágenes", "Save images"),
    ("No guardar contraseñas", "Don't save passwords"),
    (
        "Lo que KeePassXC y otros gestores marcan como secreto.",
        "What KeePassXC and other managers mark as secret.",
    ),
    ("Tamaño máximo de un texto (KB)", "Maximum text size (KB)"),
    (
        "Los textos más grandes no se guardan.",
        "Larger texts are not saved.",
    ),
    (
        "No guardar lo copiado desde estas apps",
        "Don't save what is copied from these apps",
    ),
    (
        "Una por línea: el nombre de su clase de ventana (p. ej. keepassxc, bitwarden). Para ver la de una ventana, ejecuta «xprop WM_CLASS» y haz clic en ella.",
        "One per line: its window class name (e.g. keepassxc, bitwarden). To see a window's class, run “xprop WM_CLASS” and click on it.",
    ),
    ("Versión máxima de emoji", "Highest emoji version"),
    (
        "Oculta los emoji que tu fuente todavía no dibuja (Linux Mint 22 llega a 15.1).",
        "Hides the emoji your font can't draw yet (Linux Mint 22 goes up to 15.1).",
    ),
    ("Pegado", "Pasting"),
    ("Pegar automáticamente", "Paste automatically"),
    (
        "Al elegir un elemento, pegarlo en la ventana anterior.",
        "When you choose an item, paste it into the previous window.",
    ),
    ("Espera antes de pegar (ms)", "Delay before pasting (ms)"),
    (
        "Súbela si alguna app no recibe lo pegado.",
        "Raise it if some app doesn't receive the paste.",
    ),
    ("Terminales", "Terminals"),
    (
        "En estas apps se pega con la combinación de arriba. Una clase de ventana por línea.",
        "These apps get the combination above to paste. One window class per line.",
    ),
    (
        "Combinación para pegar en terminales",
        "Key combination to paste in terminals",
    ),
    (
        "La que usa tu terminal. Con Shift+Insert, Canela también llena la selección primaria (la del clic central), que es la que pegan xterm o kitty.",
        "The one your terminal uses. With Shift+Insert, Canela also fills the primary selection (the middle-click one), which is what xterm or kitty paste.",
    ),
    ("Atajos", "Shortcuts"),
    ("Acciones", "Actions"),
    ("pegar", "paste"),
    ("acción", "action"),
    ("Espacio", "Space"),
    ("ver", "view"),
    ("fijar", "pin"),
    ("Todo", "All"),
    ("Ventana", "Window"),
    ("Sistema", "System"),
    ("Historial", "History"),
    ("Al copiar", "When copying"),
    ("Privacidad", "Privacy"),
    ("Filtrar por tipo (Ctrl+Tab)", "Filter by type (Ctrl+Tab)"),
    ("Solo fijados (Alt)", "Pinned only (Alt)"),
    ("Agregar acción", "Add action"),
    ("Recuperar las de ejemplo", "Restore the examples"),
    (
        "Vuelve a agregar las acciones de ejemplo que hayas borrado",
        "Adds back the example actions you deleted",
    ),
    ("Subir", "Move up"),
    ("Bajar", "Move down"),
    ("Editar", "Edit"),
    ("Borrar", "Delete"),
    ("¿Borrar?", "Delete?"),
    ("Cambiar acción", "Change action"),
    ("Acción nueva", "New action"),
    ("Nombre", "Name"),
    ("El que verás en el menú.", "What you will see in the menu."),
    ("Comando", "Command"),
    (
        "El programa y sus argumentos. Si un argumento lleva espacios, ponlo entre comillas. Con estos botones insertas los datos del elemento:",
        "The program and its arguments. If an argument has spaces, put it in quotes. These buttons insert the item's data:",
    ),
    ("El texto, tal cual", "The text, as is"),
    ("Texto para URL", "Text for URL"),
    (
        "El texto, codificado para ponerlo en una dirección web",
        "The text, encoded to go in a web address",
    ),
    ("Ruta", "Path"),
    (
        "La ruta del archivo o la imagen",
        "The path of the file or image",
    ),
    ("Dirección", "Address"),
    (
        "El enlace, o la dirección file:// del archivo o la imagen",
        "The link, or the file:// address of the file or image",
    ),
    ("Archivo con el texto", "File with the text"),
    (
        "La ruta de un archivo temporal que contiene el texto",
        "The path of a temporary file containing the text",
    ),
    ("Aparece en", "Shown for"),
    (
        "Los tipos de elemento que muestran esta acción.",
        "The item types that show this action.",
    ),
    (
        "Solo si el texto coincide con (opcional)",
        "Only if the text matches (optional)",
    ),
    (
        "Una expresión regular. Por ejemplo, ^[0-9]+$ la muestra solo en números.",
        "A regular expression. For example, ^[0-9]+$ shows it only for numbers.",
    ),
    ("Nada", "Nothing"),
    ("Copiarlo", "Copy it"),
    ("Copiarlo y pegarlo", "Copy and paste it"),
    ("Pegarlo como imagen PNG", "Paste it as a PNG image"),
    ("Qué hacer con el resultado", "What to do with the result"),
    (
        "Con lo que imprime el programa al terminar.",
        "With what the program prints when it ends.",
    ),
    (
        "Enviar el texto por la entrada estándar",
        "Send the text through standard input",
    ),
    (
        "Para programas que leen de ahí, como jq, sort o wc.",
        "For programs that read from it, such as jq, sort or wc.",
    ),
    ("Ejecutar con Ctrl+Enter", "Run with Ctrl+Enter"),
    (
        "Reemplaza lo que hace Ctrl+Enter en esos elementos. Si varias coinciden, gana la primera de la lista.",
        "Replaces what Ctrl+Enter does for those items. If several match, the first one in the list wins.",
    ),
    ("Cancelar", "Cancel"),
    ("Guardar", "Save"),
    (
        "Marca al menos un tipo de elemento.",
        "Check at least one item type.",
    ),
    (
        "Falta cerrar una comilla en el comando.",
        "A quote in the command is not closed.",
    ),
    ("Escribe un nombre.", "Enter a name."),
    ("Escribe el comando.", "Enter the command."),
    (
        "La expresión regular no es válida: {}",
        "The regular expression is not valid: {}",
    ),
    (
        "Nunca aparecería: ningún tipo marcado tiene los datos que usa el comando.",
        "It would never show up: no checked type has the data the command uses.",
    ),
    (
        "Las acciones hacen algo con un elemento del historial usando otro programa: buscar el texto en la web, abrirlo en el editor, ordenar un JSON, convertirlo en código QR…",
        "Actions do something with a history item using another program: search the text on the web, open it in the editor, format a JSON, turn it into a QR code…",
    ),
    (
        "Para usarlas, abre el portapapeles, haz clic derecho sobre un elemento (o pulsa Shift+F10) y elige la acción. Las marcadas con Ctrl+Enter se ejecutan directamente con esa tecla.",
        "To use them, open the clipboard, right-click an item (or press Shift+F10) and choose the action. The ones marked Ctrl+Enter run directly with that key.",
    ),
    ("cualquier elemento", "any item"),
    ("Aparece en: {}", "Shown for: {}"),
    (
        " · solo si el texto coincide con «{}»",
        " · only if the text matches “{}”",
    ),
    (
        " · no disponible: falta instalar «{}»",
        " · not available: “{}” is not installed",
    ),
    ("No hay acciones", "No actions"),
    ("Avanzado", "Advanced"),
    ("Acerca de", "About"),
    ("Acerca de {}", "About {}"),
    ("Versión {}", "Version {}"),
    (
        "Historial del portapapeles, emoji y mapa de caracteres para Linux Mint / Cinnamon.",
        "Clipboard history, emoji and character map for Linux Mint / Cinnamon.",
    ),
    (
        "Software libre, con licencia GPL 3.0 o posterior.",
        "Free software, licensed under the GPL 3.0 or later.",
    ),
    ("Creada por", "Created by"),
    ("Archivo de configuración", "Configuration file"),
    ("Restablecer…", "Reset…"),
    ("¿Seguro? Clic otra vez", "Sure? Click again"),
    (
        "Restablecido: cierra y vuelve a abrir esta ventana",
        "Reset: close and reopen this window",
    ),
    ("Valores por defecto", "Defaults"),
    (
        "Vuelve todas las opciones a su valor inicial (no toca el historial ni los atajos).",
        "Puts every option back to its initial value (the history and shortcuts are not touched).",
    ),
    (
        "Pulsa la combinación… (Esc cancela)",
        "Press the combination… (Esc cancels)",
    ),
    (
        "Volver a los atajos por defecto",
        "Back to the default shortcuts",
    ),
    (
        "No se encontró Cinnamon: crea los atajos a mano en tu escritorio con «canela --clipboard», etc.",
        "Cinnamon was not found: create the shortcuts by hand in your desktop with “canela --clipboard”, etc.",
    ),
    (
        "En la versión de desarrollo no se cambian los atajos de tu sesión (apuntarían a target/debug).",
        "The development build doesn't change your session's shortcuts (they would point to target/debug).",
    ),
    (
        "Los atajos se aplican al momento en Configuración → Teclado → Atajos → Personalizados.",
        "Shortcuts apply right away in Settings → Keyboard → Shortcuts → Custom Shortcuts.",
    ),
    (
        "{} ya lo usa {}. Elige otra combinación.",
        "{} is already used by {}. Choose another combination.",
    ),
    ("sin ruta del binario", "no path to the binary"),
    ("Atajos actualizados.", "Shortcuts updated."),
    (
        "Atajos actualizados, salvo: {}",
        "Shortcuts updated, except: {}",
    ),
    ("{} ({}, lo usa {})", "{} ({}, used by {})"),
    (
        "No se pudieron actualizar los atajos: {}",
        "Could not update the shortcuts: {}",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn idioma_del_sistema() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| v.to_string())
            }
        };
        assert_eq!(from_env(env(&[("LANG", "es_MX.UTF-8")])), Lang::Es);
        assert_eq!(from_env(env(&[("LANG", "en_US.UTF-8")])), Lang::En);
        assert_eq!(
            from_env(env(&[("LANGUAGE", "es:en"), ("LANG", "en_US.UTF-8")])),
            Lang::Es
        );
        assert_eq!(
            from_env(env(&[("LANGUAGE", ""), ("LC_ALL", "es_ES.UTF-8")])),
            Lang::Es
        );
        assert_eq!(from_env(env(&[("LANG", "C")])), Lang::En);
        assert_eq!(from_env(env(&[])), Lang::En);
        assert_eq!(resolve("es"), Lang::Es);
        assert_eq!(resolve("en"), Lang::En);
    }

    #[test]
    fn rellenar() {
        assert_eq!(fill("a {} b {}", &[&1, &"x"]), "a 1 b x");
        assert_eq!(fill("sin args {}", &[]), "sin args {}");
        assert_eq!(fill("nada", &[&1]), "nada");
    }

    /// Lee los literales de cadena de Rust de `src` que siguen a `prefix` (sin cadenas crudas).
    fn literals_after(src: &str, prefix: &str) -> Vec<String> {
        let mut out = vec![];
        let mut rest = src;
        while let Some(i) = rest.find(prefix) {
            // `tr(` dentro de otro identificador (p. ej. `attr(`) no cuenta.
            let before = rest[..i].chars().last();
            rest = &rest[i + prefix.len()..];
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let body = rest.trim_start();
            let Some(body) = body.strip_prefix('"') else {
                continue;
            };
            let mut s = String::new();
            let mut chars = body.chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => match chars.next() {
                        Some('n') => s.push('\n'),
                        Some('t') => s.push('\t'),
                        Some('"') => s.push('"'),
                        Some('\\') => s.push('\\'),
                        Some('\n') => {
                            while chars.peek().is_some_and(|c| c.is_whitespace()) {
                                chars.next();
                            }
                        }
                        Some(o) => {
                            s.push('\\');
                            s.push(o)
                        }
                        None => {}
                    },
                    c => s.push(c),
                }
            }
            out.push(s);
        }
        out
    }

    fn sources() -> Vec<(String, String)> {
        let mut files = vec![];
        let mut dirs = vec![std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src"
        ))];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("i18n.rs") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    // Solo el código, no las pruebas.
                    let code = text.split("#[cfg(test)]").next().unwrap_or("").to_string();
                    files.push((p.display().to_string(), code));
                }
            }
        }
        files
    }

    /// Cadenas que se traducen desde constantes (no aparecen como `tr("…")`).
    fn from_constants() -> Vec<&'static str> {
        let mut v: Vec<&str> = vec![];
        v.extend(crate::chars::BLOCKS.iter().map(|b| b.0));
        v.extend(crate::emoji::GROUPS.iter().map(|g| g.2));
        v.extend(crate::ui::TAG_COLORS.iter().map(|t| t.0));
        v.extend(crate::shortcuts::SHORTCUTS.iter().map(|s| s.0));
        v.extend(crate::actions::DEFAULT_NAMES);
        v.extend(crate::ui::TABS.iter().map(|t| t.1));
        v.push(crate::ui::CLIP_HINT);
        v
    }

    #[test]
    fn todas_traducidas() {
        let keys: HashSet<&str> = EN.iter().map(|p| p.0).collect();
        assert_eq!(keys.len(), EN.len(), "hay cadenas repetidas en la tabla EN");
        let mut used: HashSet<String> = HashSet::new();
        let mut missing = vec![];
        for (file, code) in sources() {
            for prefix in ["tr(", "trf!("] {
                for s in literals_after(&code, prefix) {
                    if !keys.contains(s.as_str()) {
                        missing.push(format!("{file}: {s:?}"));
                    }
                    used.insert(s);
                }
            }
        }
        for s in from_constants() {
            if !keys.contains(s) {
                missing.push(format!("(constante): {s:?}"));
            }
            used.insert(s.to_string());
        }
        assert!(
            missing.is_empty(),
            "sin traducción:\n{}",
            missing.join("\n")
        );
        let unused: Vec<&&str> = keys.iter().filter(|k| !used.contains(**k)).collect();
        assert!(
            unused.is_empty(),
            "traducciones que ya no se usan: {unused:?}"
        );
    }

    #[test]
    fn mismos_huecos() {
        for (es, en) in EN {
            assert_eq!(
                es.matches("{}").count(),
                en.matches("{}").count(),
                "«{es}» y «{en}» no tienen los mismos {{}}"
            );
        }
    }
}
