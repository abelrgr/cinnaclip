//! Vigilancia del portapapeles (X11 vía GTK) y clasificación del contenido.
use crate::db::{self, Kind};
use crate::ui::App;
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::rc::Rc;

pub fn is_color(t: &str) -> bool {
    let t = t.trim();
    if t.len() > 40 || t.contains('\n') {
        return false;
    }
    if let Some(h) = t.strip_prefix('#') {
        return matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit());
    }
    let l = t.to_lowercase();
    ["rgb(", "rgba(", "hsl(", "hsla("]
        .iter()
        .any(|p| l.starts_with(p))
        && l.ends_with(')')
}

pub fn is_link(t: &str) -> bool {
    let t = t.trim();
    !t.contains(char::is_whitespace)
        && t.len() > 4
        && ["http://", "https://", "ftp://", "mailto:", "www."]
            .iter()
            .any(|p| t.starts_with(p))
}

pub fn is_code(t: &str) -> bool {
    let lines: Vec<&str> = t.lines().collect();
    let keywords = [
        "fn ",
        "let ",
        "const ",
        "function ",
        "def ",
        "class ",
        "import ",
        "export ",
        "return ",
        "#include",
        "public ",
        "private ",
        "SELECT ",
        "INSERT ",
        "<div",
        "<?php",
        "=>",
        "#!/",
        "if (",
        "for (",
        "async ",
        "await ",
        "pub ",
        "use ",
        "package ",
        "func ",
    ];
    let kw = keywords.iter().filter(|k| t.contains(*k)).count();
    let symbols = t.chars().filter(|c| "{}[]();=<>".contains(*c)).count();
    let indented = lines
        .iter()
        .filter(|l| l.starts_with("    ") || l.starts_with('\t'))
        .count();
    let ends = lines
        .iter()
        .filter(|l| {
            let l = l.trim_end();
            l.ends_with(';') || l.ends_with('{') || l.ends_with('}') || l.ends_with(':')
        })
        .count();
    if lines.len() >= 2 {
        kw >= 1
            && (symbols * 30 >= t.len() || indented * 3 >= lines.len() || ends * 3 >= lines.len())
    } else {
        kw >= 2 && symbols >= 3
    }
}

pub fn detect_kind(t: &str) -> Kind {
    if is_color(t) {
        Kind::Color
    } else if is_link(t) {
        Kind::Link
    } else if is_code(t) {
        Kind::Code
    } else {
        Kind::Text
    }
}

/// Convierte #hex ↔ rgb() para la acción por defecto de los colores.
pub fn convert_color(t: &str) -> Option<String> {
    let rgba = gdk::RGBA::parse(t.trim()).ok()?;
    let (r, g, b) = (
        (rgba.red() * 255.0).round() as u8,
        (rgba.green() * 255.0).round() as u8,
        (rgba.blue() * 255.0).round() as u8,
    );
    if t.trim().starts_with('#') {
        if rgba.alpha() < 1.0 {
            Some(format!("rgba({r}, {g}, {b}, {:.2})", rgba.alpha()))
        } else {
            Some(format!("rgb({r}, {g}, {b})"))
        }
    } else {
        Some(format!("#{r:02x}{g:02x}{b:02x}"))
    }
}

const TEXT_TARGETS: [&str; 5] = [
    "UTF8_STRING",
    "text/plain",
    "text/plain;charset=utf-8",
    "STRING",
    "TEXT",
];

pub fn start(app: &Rc<App>) {
    let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
    let app = Rc::downgrade(app);
    clipboard.connect_local("owner-change", false, move |_| {
        if let Some(app) = app.upgrade() {
            on_change(&app);
        }
        None
    });
}

fn on_change(app: &Rc<App>) {
    if app.incognito.get() {
        return;
    }
    let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
    let app = app.clone();
    clipboard.request_contents(&gdk::Atom::intern("TARGETS"), move |cb, sd| {
        let targets: Vec<String> = sd
            .targets()
            .unwrap_or_default()
            .iter()
            .map(|a| a.name().to_string())
            .collect();
        if targets.is_empty() {
            return;
        }
        let has = |n: &str| targets.iter().any(|t| t == n);
        if app.cfg.borrow().ignore_secrets && has("x-kde-passwordManagerHint") {
            return;
        }
        let has_text = TEXT_TARGETS.iter().any(|t| has(t));
        let has_image = targets.iter().any(|t| t.starts_with("image/"));
        if has("x-special/gnome-copied-files") || has("text/uri-list") {
            let app = app.clone();
            cb.request_uris(move |_, uris| {
                let uris: Vec<String> = uris.iter().map(|u| u.to_string()).collect();
                if !uris.is_empty() && uris.iter().all(|u| u.starts_with("file://")) {
                    let content = uris.join("\n");
                    store(&app, Kind::File, &content, &db::hash(content.as_bytes()));
                }
            });
        } else if has_image && !has_text {
            if !app.cfg.borrow().save_images {
                return;
            }
            let app = app.clone();
            cb.request_image(move |_, pixbuf| {
                let Some(pb) = pixbuf else { return };
                let bytes = pb.read_pixel_bytes();
                let h = format!("img-{}", db::hash(&bytes));
                if app.db.exists(&h) {
                    store(&app, Kind::Image, "", &h);
                    return;
                }
                let path = app.db.images_dir.join(format!("{h}.png"));
                if pb.savev(&path, "png", &[]).is_ok() {
                    store(&app, Kind::Image, &path.to_string_lossy(), &h);
                }
            });
        } else if has_text {
            let app = app.clone();
            cb.request_text(move |_, text| {
                let Some(text) = text else { return };
                if text.trim().is_empty() || text.len() > app.cfg.borrow().max_text_bytes {
                    return;
                }
                // Lo que copiamos nosotros desde el selector de emoji/caracteres no va al historial.
                if app.ignore_next.borrow_mut().take().as_deref() == Some(text) {
                    return;
                }
                store(&app, detect_kind(text), text, &db::hash(text.as_bytes()));
            });
        }
    });
}

fn store(app: &Rc<App>, kind: Kind, content: &str, hash: &str) {
    // Si el hash ya existe solo se actualiza la fecha (el contenido vacío no se usa).
    if app.db.add(kind, content, hash).is_ok() {
        app.db.prune(app.cfg.borrow().max_history);
        if app.window.is_visible() {
            let app = app.clone();
            glib::idle_add_local_once(move || app.refresh_clipboard());
        }
    }
}
