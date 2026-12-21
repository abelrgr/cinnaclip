//! Interface language: English (the language of the strings in the code) or Spanish (ADR-021).
//!
//! Every visible text is written in English inside `tr("…")` or `trf!("…", args)`; for Spanish it
//! is looked up in the `ES` table. The `all_translated` test reads the code and fails if a marked
//! string has no translation (or if the table has one that is no longer used).
use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Es = 0,
    En = 1,
}

static LANG: AtomicU8 = AtomicU8::new(Lang::En as u8);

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

/// Language for the value of `language` in config.toml: "es", "en" or "auto" (the system's).
pub fn resolve(setting: &str) -> Lang {
    match setting {
        "es" => Lang::Es,
        "en" => Lang::En,
        _ => from_env(|k| std::env::var(k).ok()),
    }
}

/// System language, looked up like gettext does: LANGUAGE (a ":"-separated list), LC_ALL,
/// LC_MESSAGES, LANG. Spanish if the first one with a value starts with "es"; otherwise, English.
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

/// Translates a text written in English into the current language.
pub fn tr(en: &'static str) -> &'static str {
    match current() {
        Lang::En => en,
        Lang::Es => ES_MAP.get(en).copied().unwrap_or(en),
    }
}

/// Replaces each `{}` in the template with its corresponding argument, in order.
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

/// `trf!("Quit {}", name)`: translates the template and then fills in the `{}`.
#[macro_export]
macro_rules! trf {
    ($t:literal $(, $a:expr)* $(,)?) => {
        $crate::i18n::fill($crate::i18n::tr($t), &[$(&$a as &dyn std::fmt::Display),*])
    };
}

static ES_MAP: LazyLock<HashMap<&'static str, &'static str>> =
    LazyLock::new(|| ES.iter().copied().collect());

/// (English, Spanish). Grouped by file.
const ES: &[(&str, &str)] = &[
    // main.rs
    (
        "Super+V opens the clipboard history, Super+Ctrl+V the emoji and Super+Ctrl+C the characters.",
        "Super+V abre el historial del portapapeles, Super+Ctrl+V los emoji y Super+Ctrl+C los caracteres.",
    ),
    (
        "Some shortcuts were already taken and were left alone: {}. Assign them in System Settings → Keyboard → Shortcuts → Custom Shortcuts.",
        "Algunos atajos ya estaban ocupados y no se tocaron: {}. Asígnalos en Configuración del sistema → Teclado → Atajos → Personalizados.",
    ),
    (
        "Create a keyboard shortcut that runs “cinnaclip --clipboard” to open the history.",
        "Crea un atajo de teclado que ejecute «cinnaclip --clipboard» para abrir el historial.",
    ),
    ("CinnaClip is ready", "CinnaClip está lista"),
    (
        "Create the shortcuts by hand with the commands in the README.",
        "Crea los atajos a mano con los comandos del README.",
    ),
    (
        "Change those shortcuts in System Settings → Keyboard → Shortcuts.",
        "Cambia esos atajos en Configuración del sistema → Teclado → Atajos.",
    ),
    (
        "Could not find cinnaclip's path; pass it: --setup-shortcuts PATH",
        "No se pudo saber la ruta de cinnaclip; pásala: --setup-shortcuts RUTA",
    ),
    (
        "Unknown option: {} (see --help)",
        "Opción desconocida: {} (usa --help)",
    ),
    (
        "CinnaClip shortcuts removed: {}",
        "Atajos de CinnaClip quitados: {}",
    ),
    (
        "{}: NOT registered, already used by {}",
        "{}: NO registrado, ya lo usa {}",
    ),
    // shortcuts.rs
    ("CinnaClip: clipboard", "CinnaClip: portapapeles"),
    ("CinnaClip: emoji", "CinnaClip: emoji"),
    ("CinnaClip: character map", "CinnaClip: mapa de caracteres"),
    ("CinnaClip: incognito mode", "CinnaClip: modo incógnito"),
    ("No shortcut", "Sin atajo"),
    ("another program", "otro programa"),
    (
        "Shortcuts apply right away, and work while CinnaClip is running.",
        "Los atajos se aplican al momento y funcionan mientras CinnaClip está abierta.",
    ),
    (
        "This isn't a Cinnamon session: CinnaClip listens for its shortcuts by itself while it is running.",
        "Esta no es una sesión de Cinnamon: CinnaClip escucha sus atajos por su cuenta mientras está abierta.",
    ),
    (
        "Some shortcuts are used by another program: {}. Choose others in Preferences → Shortcuts.",
        "Otro programa usa algunos atajos: {}. Elige otros en Preferencias → Atajos.",
    ),
    (
        "To save what you copy, CinnaClip has to be running.",
        "Para guardar lo que copias, CinnaClip tiene que estar abierta.",
    ),
    ("“{}”", "«{}»"),
    ("empty shortcut", "atajo vacío"),
    (
        "Cinnamon was not found (schema org.cinnamon.desktop.keybindings)",
        "no se encontró Cinnamon (esquema org.cinnamon.desktop.keybindings)",
    ),
    ("the custom shortcut “{}”", "el atajo personalizado «{}»"),
    ("Cinnamon's “{}” ({})", "«{}» de Cinnamon ({})"),
    // db.rs
    ("Text", "Texto"),
    ("Code", "Código"),
    ("Link", "Enlace"),
    ("Color", "Color"),
    ("Image", "Imagen"),
    ("File", "Archivo"),
    // actions.rs
    ("Search the web", "Buscar en la web"),
    ("Open in the text editor", "Abrir en el editor de texto"),
    ("Format JSON", "Formatear JSON"),
    (
        "QR code (paste it as an image)",
        "Código QR (pegarlo como imagen)",
    ),
    (
        "{} does not apply to an item of type {}",
        "{} no aplica a un elemento de tipo {}",
    ),
    // clip.rs
    ("CinnaClip: copied", "CinnaClip: copiado"),
    // chars.rs
    ("Basic Latin", "Latín básico"),
    ("Latin-1 (accents, ñ, ¿¡)", "Latín-1 (acentos, ñ, ¿¡)"),
    ("Latin Extended-A", "Latín extendido A"),
    ("Latin Extended-B", "Latín extendido B"),
    ("Phonetic alphabet (IPA)", "Alfabeto fonético (IPA)"),
    ("Combining diacritics", "Diacríticos combinables"),
    ("Greek", "Griego"),
    ("Cyrillic", "Cirílico"),
    ("Hebrew", "Hebreo"),
    ("Arabic", "Árabe"),
    ("Devanagari", "Devanagari"),
    ("Thai", "Tailandés"),
    ("Latin Extended Additional", "Latín extendido adicional"),
    ("General punctuation", "Puntuación general"),
    ("Superscripts and subscripts", "Superíndices y subíndices"),
    ("Currency symbols", "Monedas"),
    ("Letterlike symbols (™ ℃ №)", "Símbolos tipo letra (™ ℃ №)"),
    ("Number forms (½ Ⅻ)", "Formas numéricas (½ Ⅻ)"),
    ("Arrows", "Flechas"),
    ("Mathematical operators", "Operadores matemáticos"),
    ("Miscellaneous technical (⌘ ⌫ ⏎)", "Técnicos varios (⌘ ⌫ ⏎)"),
    (
        "Enclosed alphanumerics (① ⓐ)",
        "Alfanuméricos encerrados (① ⓐ)",
    ),
    ("Box drawing", "Dibujo de cajas"),
    ("Block elements", "Elementos de bloque"),
    ("Geometric shapes", "Formas geométricas"),
    ("Miscellaneous symbols (☀ ♥ ♫)", "Símbolos varios (☀ ♥ ♫)"),
    ("Dingbats (✓ ✗ ❤)", "Dingbats (✓ ✗ ❤)"),
    ("Supplemental arrows A", "Flechas suplementarias A"),
    ("Braille", "Braille"),
    ("Supplemental arrows B", "Flechas suplementarias B"),
    (
        "Miscellaneous mathematical symbols B",
        "Matemáticos varios B",
    ),
    (
        "Miscellaneous symbols and arrows",
        "Símbolos y flechas varios",
    ),
    ("Supplemental punctuation", "Puntuación suplementaria"),
    ("CJK symbols and punctuation", "Símbolos y puntuación CJK"),
    ("Hiragana", "Hiragana"),
    ("Katakana", "Katakana"),
    ("Fullwidth forms", "Formas de ancho completo"),
    (
        "Mathematical alphanumerics (𝐀 𝔸 𝓐)",
        "Alfanuméricos matemáticos (𝐀 𝔸 𝓐)",
    ),
    ("Domino tiles", "Fichas de dominó"),
    ("Playing cards", "Naipes"),
    (
        "Miscellaneous symbols and pictographs",
        "Símbolos y pictogramas varios",
    ),
    ("Geometric shapes extended", "Formas geométricas extendidas"),
    ("Supplemental arrows C", "Flechas suplementarias C"),
    (
        "Symbols for legacy computing",
        "Símbolos para computación antigua",
    ),
    // emoji.rs
    ("Smileys and emotion", "Caritas y emociones"),
    ("People and body", "Personas y cuerpo"),
    ("Animals and nature", "Animales y naturaleza"),
    ("Food and drink", "Comida y bebida"),
    ("Travel and places", "Viajes y lugares"),
    ("Activities", "Actividades"),
    ("Objects", "Objetos"),
    ("Symbols", "Símbolos"),
    ("Flags", "Banderas"),
    // ui/mod.rs
    ("Red", "Rojo"),
    ("Orange", "Naranja"),
    ("Yellow", "Amarillo"),
    ("Green", "Verde"),
    ("Blue", "Azul"),
    ("Purple", "Morado"),
    ("Pink", "Rosa"),
    ("Brown", "Marrón"),
    ("Gray", "Gris"),
    ("Clipboard", "Portapapeles"),
    ("Emoji", "Emoji"),
    ("Characters", "Caracteres"),
    (
        "Enter copy · Ctrl+Enter action · ⇧Enter text · Ctrl+S pin · Ctrl+` tag · Del delete",
        "Enter copiar · Ctrl+Enter acción · ⇧Enter texto · Ctrl+S fijar · Ctrl+` etiqueta · Supr borrar",
    ),
    ("Menu", "Menú"),
    (
        "Incognito mode: don't save what you copy (Super+Ctrl+Shift+V)",
        "Modo incógnito: no guardar lo que se copie (Super+Ctrl+Shift+V)",
    ),
    (
        "Nothing here yet.\nCopy something and it will show up in this list.",
        "Nada por aquí todavía.\nCopia algo y aparecerá en esta lista.",
    ),
    ("Recent", "Recientes"),
    (
        "Favorites (Ctrl+S on an emoji)",
        "Favoritos (Ctrl+S sobre un emoji)",
    ),
    ("Skin tone", "Tono de piel"),
    (
        "Clear history (keeps pinned and tagged items)",
        "Limpiar historial (conserva fijados y etiquetados)",
    ),
    ("Delete the WHOLE history…", "Borrar TODO el historial…"),
    ("Preferences…", "Preferencias…"),
    ("Open config.toml", "Abrir config.toml"),
    (
        "Sure? Click again to delete everything",
        "¿Seguro? Haz clic otra vez para borrar todo",
    ),
    ("Search the history…", "Buscar en el historial…"),
    (
        "Search emoji (English or Spanish)…",
        "Buscar emoji (español o inglés)…",
    ),
    (
        "Search by name or code (U+00E9)…",
        "Buscar por nombre o código (U+00E9)…",
    ),
    ("Incognito mode on", "Modo incógnito activado"),
    ("Incognito mode off", "Modo incógnito desactivado"),
    (
        "What you copy won't be saved in the history.",
        "Lo que copies no se guardará en el historial.",
    ),
    (
        "The history saves what you copy again.",
        "El historial vuelve a guardar lo que copies.",
    ),
    ("Quit {}", "Salir de {}"),
    // ui/clipboard.rs
    ("now", "ahora"),
    ("{} min ago", "hace {} min"),
    ("{} h ago", "hace {} h"),
    ("{} d ago", "hace {} d"),
    ("{} files: {}", "{} archivos: {}"),
    ("Tag: {}", "Etiqueta: {}"),
    ("🕶 Incognito", "🕶 Incógnito"),
    ("Image {}×{}", "Imagen {}×{}"),
    ("Copy", "Copiar"),
    ("Open link", "Abrir enlace"),
    ("Open file", "Abrir archivo"),
    (
        "Copy in another format (hex ↔ rgb)",
        "Copiar en otro formato (hex ↔ rgb)",
    ),
    (
        "Paste as text (paths)  ·  Shift+Enter",
        "Pegar como texto (rutas)  ·  Shift+Enter",
    ),
    (
        "Paste without formatting  ·  Shift+Enter",
        "Pegar sin formato  ·  Shift+Enter",
    ),
    ("{} with formatting", "{} con formato"),
    ("Keep text formatting", "Conservar el formato del texto"),
    (
        "Bold, links, tables… Shift+Enter pastes without formatting.",
        "Negritas, enlaces, tablas… Shift+Enter pega sin formato.",
    ),
    ("Unpin", "Quitar fijado"),
    ("Pin", "Fijar"),
    ("No tag", "Sin etiqueta"),
    ("Delete", "Borrar"),
    (
        "It is pinned or tagged: use Shift+Del to delete it.",
        "Está fijado o etiquetado: usa Shift+Supr para borrarlo.",
    ),
    ("program “{}” not found", "no se encontró el programa «{}»"),
    (
        "the program ended with an error",
        "el programa terminó con error",
    ),
    ("the output is not an image", "la salida no es una imagen"),
    ("Could not run “{}”", "No se pudo ejecutar «{}»"),
    // ui/emoji_page.rs
    (
        "{}  {}{}   ·   Enter: copy and paste · Ctrl+S: {} · right click: more",
        "{}  {}{}   ·   Enter: copiar y pegar · Ctrl+S: {} · clic derecho: más",
    ),
    ("remove from favorites", "quitar de favoritos"),
    ("favorite", "favorito"),
    ("No results", "Sin resultados"),
    (
        "No favorites: Ctrl+S on an emoji to add it",
        "Sin favoritos: Ctrl+S sobre un emoji para agregarlo",
    ),
    ("No recent emoji yet", "Aún no hay emoji recientes"),
    // ui/chars_page.rs
    (
        "{}   {}   {}{}   ·   Ctrl+Enter: copy code · Ctrl+S: {} · right click: more",
        "{}   {}   {}{}   ·   Ctrl+Enter: copiar código · Ctrl+S: {} · clic derecho: más",
    ),
    ("Favorites", "Favoritos"),
    (
        "No favorites: Ctrl+S on a character to add it",
        "Sin favoritos: Ctrl+S sobre un carácter para agregarlo",
    ),
    ("Paste  ·  Enter", "Pegar  ·  Enter"),
    ("Copy without pasting", "Copiar sin pegar"),
    ("Paste in this skin tone", "Pegar con este tono de piel"),
    (
        "Add to favorites  ·  Ctrl+S",
        "Agregar a favoritos  ·  Ctrl+S",
    ),
    (
        "Remove from favorites  ·  Ctrl+S",
        "Quitar de favoritos  ·  Ctrl+S",
    ),
    ("Remove from recent", "Quitar de recientes"),
    ("Paste its name", "Pegar su nombre"),
    ("Paste its code (U+…)", "Pegar su código (U+…)"),
    (
        "Paste its code (U+…)  ·  Ctrl+Enter",
        "Pegar su código (U+…)  ·  Ctrl+Enter",
    ),
    (
        "Preview  ·  hold Space",
        "Vista previa  ·  mantener Espacio",
    ),
    (
        "No recent characters yet",
        "Aún no hay caracteres recientes",
    ),
    ("Last used:", "Últimos:"),
    // ui/tray.rs
    ("{} (incognito)", "{} (incógnito)"),
    (
        "Incognito mode: what you copy is not saved",
        "Modo incógnito: no se guarda lo que copies",
    ),
    (
        "Click: clipboard history",
        "Clic: historial del portapapeles",
    ),
    ("Incognito mode", "Modo incógnito"),
    // ui/prefs.rs
    ("{} Preferences", "Preferencias de {}"),
    ("General", "General"),
    ("Next to the pointer", "Junto al puntero"),
    ("Centered on the monitor", "Centrada en el monitor"),
    ("Next to the text cursor", "Junto al cursor de texto"),
    ("Where to open the window", "Dónde abrir la ventana"),
    (
        "“Text cursor” works in apps that expose accessibility (GTK: xed, Nemo, terminal…); elsewhere the pointer is used.",
        "«Cursor de texto» funciona en las apps que exponen accesibilidad (GTK: xed, Nemo, terminal…); en las demás se usa el puntero.",
    ),
    ("Window width", "Ancho de la ventana"),
    ("Window height", "Alto de la ventana"),
    ("Panel icon", "Icono en el panel"),
    (
        "Click: history. Menu: emoji, characters, incognito, clear and preferences.",
        "Clic: historial. Menú: emoji, caracteres, incógnito, limpiar y preferencias.",
    ),
    ("Hide when focus is lost", "Ocultar al perder el foco"),
    (
        "Clicking another window closes CinnaClip.",
        "Al hacer clic en otra ventana, CinnaClip se cierra.",
    ),
    ("Tab names", "Nombres en las pestañas"),
    (
        "“Clipboard”, “Emoji” and “Characters” next to their icon. Off: icon only.",
        "«Portapapeles», «Emoji» y «Caracteres» junto a su icono. Apagado: solo el icono.",
    ),
    ("Language", "Idioma"),
    ("System language", "El del sistema"),
    (
        "Applied when CinnaClip restarts.",
        "Se aplica al reiniciar CinnaClip.",
    ),
    ("Restart CinnaClip", "Reiniciar CinnaClip"),
    ("Items in the history", "Elementos en el historial"),
    ("Search", "Búsqueda"),
    ("By letters", "Por letras"),
    ("By words", "Por palabras"),
    (
        "By letters: the letters in order are enough (“glphus” finds “glyphous”). By words: each word has to appear as written, in any order. Either way, case and accents don't matter.",
        "Por letras: basta con las letras en orden («glphus» encuentra «glyphous»). Por palabras: cada palabra tiene que estar tal cual, en cualquier orden. En las dos da igual usar mayúsculas o tildes.",
    ),
    (
        "Pinned and tagged items don't count and are never deleted.",
        "Los fijados y etiquetados no cuentan ni se borran.",
    ),
    (
        "Keep copied content when the app closes",
        "Conservar lo copiado al cerrar la app",
    ),
    (
        "If you close the app you copied from, what you copied can still be pasted.",
        "Si cierras la app de la que copiaste, lo copiado sigue disponible para pegar.",
    ),
    ("Sound when copying", "Sonido al copiar"),
    (
        "A soft sound when something new is saved, from the system sound theme.",
        "Un aviso suave al guardar algo nuevo, con el tema de sonido del sistema.",
    ),
    (
        "Needs canberra-gtk-play (package gnome-session-canberra).",
        "Necesita canberra-gtk-play (paquete gnome-session-canberra).",
    ),
    ("CinnaClip: sound on", "CinnaClip: sonido activado"),
    ("Save images", "Guardar imágenes"),
    ("Don't save passwords", "No guardar contraseñas"),
    (
        "What KeePassXC and other managers mark as secret.",
        "Lo que KeePassXC y otros gestores marcan como secreto.",
    ),
    ("Maximum text size (KB)", "Tamaño máximo de un texto (KB)"),
    (
        "Larger texts are not saved.",
        "Los textos más grandes no se guardan.",
    ),
    (
        "Don't save what is copied from these apps",
        "No guardar lo copiado desde estas apps",
    ),
    (
        "One per line: its window class name (e.g. keepassxc, bitwarden). To see a window's class, run “xprop WM_CLASS” and click on it.",
        "Una por línea: el nombre de su clase de ventana (p. ej. keepassxc, bitwarden). Para ver la de una ventana, ejecuta «xprop WM_CLASS» y haz clic en ella.",
    ),
    ("Highest emoji version", "Versión máxima de emoji"),
    (
        "Hides the emoji your font can't draw yet (Linux Mint 22 goes up to 15.1).",
        "Oculta los emoji que tu fuente todavía no dibuja (Linux Mint 22 llega a 15.1).",
    ),
    ("Pasting", "Pegado"),
    ("Paste automatically", "Pegar automáticamente"),
    (
        "When you choose an item, paste it into the previous window.",
        "Al elegir un elemento, pegarlo en la ventana anterior.",
    ),
    ("Delay before pasting (ms)", "Espera antes de pegar (ms)"),
    (
        "Raise it if some app doesn't receive the paste.",
        "Súbela si alguna app no recibe lo pegado.",
    ),
    ("Terminals", "Terminales"),
    (
        "These apps get the combination above to paste. One window class per line.",
        "En estas apps se pega con la combinación de arriba. Una clase de ventana por línea.",
    ),
    (
        "Key combination to paste in terminals",
        "Combinación para pegar en terminales",
    ),
    (
        "The one your terminal uses. With Shift+Insert, CinnaClip also fills the primary selection (the middle-click one), which is what xterm or kitty paste.",
        "La que usa tu terminal. Con Shift+Insert, CinnaClip también llena la selección primaria (la del clic central), que es la que pegan xterm o kitty.",
    ),
    ("Shortcuts", "Atajos"),
    ("Actions", "Acciones"),
    ("paste", "pegar"),
    ("action", "acción"),
    ("Space", "Espacio"),
    ("view", "ver"),
    ("pin", "fijar"),
    ("All", "Todo"),
    ("Window", "Ventana"),
    ("System", "Sistema"),
    ("History", "Historial"),
    ("When copying", "Al copiar"),
    ("Privacy", "Privacidad"),
    ("Filter by type (Ctrl+Tab)", "Filtrar por tipo (Ctrl+Tab)"),
    ("Pinned only (Alt)", "Solo fijados (Alt)"),
    ("Add action", "Agregar acción"),
    ("Restore the examples", "Recuperar las de ejemplo"),
    (
        "Adds back the example actions you deleted",
        "Vuelve a agregar las acciones de ejemplo que hayas borrado",
    ),
    ("Move up", "Subir"),
    ("Move down", "Bajar"),
    ("Edit", "Editar"),
    ("Delete?", "¿Borrar?"),
    ("Change action", "Cambiar acción"),
    ("New action", "Acción nueva"),
    ("Name", "Nombre"),
    ("What you will see in the menu.", "El que verás en el menú."),
    ("Command", "Comando"),
    (
        "The program and its arguments. If an argument has spaces, put it in quotes. These buttons insert the item's data:",
        "El programa y sus argumentos. Si un argumento lleva espacios, ponlo entre comillas. Con estos botones insertas los datos del elemento:",
    ),
    ("The text, as is", "El texto, tal cual"),
    ("Text for URL", "Texto para URL"),
    (
        "The text, encoded to go in a web address",
        "El texto, codificado para ponerlo en una dirección web",
    ),
    ("Path", "Ruta"),
    (
        "The path of the file or image",
        "La ruta del archivo o la imagen",
    ),
    ("Address", "Dirección"),
    (
        "The link, or the file:// address of the file or image",
        "El enlace, o la dirección file:// del archivo o la imagen",
    ),
    ("File with the text", "Archivo con el texto"),
    (
        "The path of a temporary file containing the text",
        "La ruta de un archivo temporal que contiene el texto",
    ),
    ("Shown for", "Aparece en"),
    (
        "The item types that show this action.",
        "Los tipos de elemento que muestran esta acción.",
    ),
    (
        "Only if the text matches (optional)",
        "Solo si el texto coincide con (opcional)",
    ),
    (
        "A regular expression. For example, ^[0-9]+$ shows it only for numbers.",
        "Una expresión regular. Por ejemplo, ^[0-9]+$ la muestra solo en números.",
    ),
    ("Nothing", "Nada"),
    ("Copy it", "Copiarlo"),
    ("Copy and paste it", "Copiarlo y pegarlo"),
    ("Paste it as a PNG image", "Pegarlo como imagen PNG"),
    ("What to do with the result", "Qué hacer con el resultado"),
    (
        "With what the program prints when it ends.",
        "Con lo que imprime el programa al terminar.",
    ),
    (
        "Send the text through standard input",
        "Enviar el texto por la entrada estándar",
    ),
    (
        "For programs that read from it, such as jq, sort or wc.",
        "Para programas que leen de ahí, como jq, sort o wc.",
    ),
    ("Run with Ctrl+Enter", "Ejecutar con Ctrl+Enter"),
    (
        "Replaces what Ctrl+Enter does for those items. If several match, the first one in the list wins.",
        "Reemplaza lo que hace Ctrl+Enter en esos elementos. Si varias coinciden, gana la primera de la lista.",
    ),
    ("Cancel", "Cancelar"),
    ("Save", "Guardar"),
    (
        "Check at least one item type.",
        "Marca al menos un tipo de elemento.",
    ),
    (
        "A quote in the command is not closed.",
        "Falta cerrar una comilla en el comando.",
    ),
    ("Enter a name.", "Escribe un nombre."),
    ("Enter the command.", "Escribe el comando."),
    (
        "The regular expression is not valid: {}",
        "La expresión regular no es válida: {}",
    ),
    (
        "It would never show up: no checked type has the data the command uses.",
        "Nunca aparecería: ningún tipo marcado tiene los datos que usa el comando.",
    ),
    (
        "Actions do something with a history item using another program: search the text on the web, open it in the editor, format a JSON, turn it into a QR code…",
        "Las acciones hacen algo con un elemento del historial usando otro programa: buscar el texto en la web, abrirlo en el editor, ordenar un JSON, convertirlo en código QR…",
    ),
    (
        "To use them, open the clipboard, right-click an item (or press Shift+F10) and choose the action. The ones marked Ctrl+Enter run directly with that key.",
        "Para usarlas, abre el portapapeles, haz clic derecho sobre un elemento (o pulsa Shift+F10) y elige la acción. Las marcadas con Ctrl+Enter se ejecutan directamente con esa tecla.",
    ),
    ("any item", "cualquier elemento"),
    ("Shown for: {}", "Aparece en: {}"),
    (
        " · only if the text matches “{}”",
        " · solo si el texto coincide con «{}»",
    ),
    (
        " · not available: “{}” is not installed",
        " · no disponible: falta instalar «{}»",
    ),
    ("No actions", "No hay acciones"),
    ("Advanced", "Avanzado"),
    ("About", "Acerca de"),
    ("About {}", "Acerca de {}"),
    ("Version {}", "Versión {}"),
    (
        "Clipboard history, emoji and character map for Linux Mint / Cinnamon and other X11 desktops.",
        "Historial del portapapeles, emoji y mapa de caracteres para Linux Mint / Cinnamon y otros escritorios X11.",
    ),
    (
        "Free software, under the MIT license.",
        "Software libre, con licencia MIT.",
    ),
    ("Created by", "Creada por"),
    ("Configuration file", "Archivo de configuración"),
    ("Reset…", "Restablecer…"),
    ("Sure? Click again", "¿Seguro? Clic otra vez"),
    (
        "Reset: close and reopen this window",
        "Restablecido: cierra y vuelve a abrir esta ventana",
    ),
    ("Defaults", "Valores por defecto"),
    (
        "Puts every option back to its initial value (the history and shortcuts are not touched).",
        "Vuelve todas las opciones a su valor inicial (no toca el historial ni los atajos).",
    ),
    (
        "Press the combination… (Esc cancels)",
        "Pulsa la combinación… (Esc cancela)",
    ),
    (
        "Back to the default shortcuts",
        "Volver a los atajos por defecto",
    ),
    (
        "The development build doesn't change your session's shortcuts (they would point to target/debug).",
        "En la versión de desarrollo no se cambian los atajos de tu sesión (apuntarían a target/debug).",
    ),
    (
        "Shortcuts apply right away in Settings → Keyboard → Shortcuts → Custom Shortcuts.",
        "Los atajos se aplican al momento en Configuración → Teclado → Atajos → Personalizados.",
    ),
    (
        "{} is already used by {}. Choose another combination.",
        "{} ya lo usa {}. Elige otra combinación.",
    ),
    ("no path to the binary", "sin ruta del binario"),
    ("Shortcuts updated.", "Atajos actualizados."),
    (
        "Shortcuts updated, except: {}",
        "Atajos actualizados, salvo: {}",
    ),
    ("{} ({}, used by {})", "{} ({}, lo usa {})"),
    (
        "Could not update the shortcuts: {}",
        "No se pudieron actualizar los atajos: {}",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn system_language() {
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
    fn fills_templates() {
        assert_eq!(fill("a {} b {}", &[&1, &"x"]), "a 1 b x");
        assert_eq!(fill("no args {}", &[]), "no args {}");
        assert_eq!(fill("nothing", &[&1]), "nothing");
    }

    /// Reads the Rust string literals in `src` that follow `prefix` (no raw strings).
    fn literals_after(src: &str, prefix: &str) -> Vec<String> {
        let mut out = vec![];
        let mut rest = src;
        while let Some(i) = rest.find(prefix) {
            // `tr(` inside another identifier (e.g. `attr(`) doesn't count.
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
                    // Only the code, not the tests.
                    let code = text.split("#[cfg(test)]").next().unwrap_or("").to_string();
                    files.push((p.display().to_string(), code));
                }
            }
        }
        files
    }

    /// Strings translated from constants (they don't appear as `tr("…")`).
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
    fn all_translated() {
        let keys: HashSet<&str> = ES.iter().map(|p| p.0).collect();
        assert_eq!(
            keys.len(),
            ES.len(),
            "there are duplicate strings in the ES table"
        );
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
                missing.push(format!("(constant): {s:?}"));
            }
            used.insert(s.to_string());
        }
        assert!(
            missing.is_empty(),
            "no translation:\n{}",
            missing.join("\n")
        );
        let unused: Vec<&&str> = keys.iter().filter(|k| !used.contains(**k)).collect();
        assert!(unused.is_empty(), "translations no longer used: {unused:?}");
    }

    #[test]
    fn same_placeholders() {
        for (en, es) in ES {
            assert_eq!(
                es.matches("{}").count(),
                en.matches("{}").count(),
                "“{en}” and “{es}” don't have the same {{}}"
            );
        }
    }
}
