//! Clipboard watching (X11 through GTK) and content classification.
use crate::db::{self, Kind};
use crate::ui::App;
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

/// Clipboard format that carries the formatting of a text.
pub const HTML: &str = "text/html";
/// How many times the clipboard has changed (to notice a change between two requests).
static CHANGES: AtomicU32 = AtomicU32::new(0);

/// HTML from the clipboard → UTF-8 text. Firefox sends it in UTF-16. The encoding is declared at the
/// beginning, like Chrome does: without it, some apps read the accents wrong.
pub fn decode_html(data: &[u8]) -> Option<String> {
    let utf16 = |skip: usize, read: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = data[skip..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| read(*c))
            .collect();
        String::from_utf16_lossy(&units)
    };
    let text = match data {
        [0xff, 0xfe, ..] => utf16(2, u16::from_le_bytes),
        [0xfe, 0xff, ..] => utf16(2, u16::from_be_bytes),
        [_, 0, ..] => utf16(0, u16::from_le_bytes),
        _ => String::from_utf8(data.to_vec()).ok()?,
    };
    let text = text.trim_matches(['\0', '\u{feff}']);
    if text.trim().is_empty() {
        return None;
    }
    if text.to_ascii_lowercase().contains("charset=") {
        return Some(text.to_string());
    }
    Some(format!(
        "<meta http-equiv=\"content-type\" content=\"text/html; charset=utf-8\">{text}"
    ))
}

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

/// Converts #hex ↔ rgb() for the default action of colors.
pub fn convert_color(t: &str) -> Option<String> {
    let (r, g, b, a) = match hex_with_alpha(t.trim()) {
        Some(c) => c,
        None => {
            let rgba = gdk::RGBA::parse(t.trim()).ok()?;
            (
                (rgba.red() * 255.0).round() as u8,
                (rgba.green() * 255.0).round() as u8,
                (rgba.blue() * 255.0).round() as u8,
                rgba.alpha(),
            )
        }
    };
    if t.trim().starts_with('#') {
        if a < 1.0 {
            Some(format!("rgba({r}, {g}, {b}, {a:.2})"))
        } else {
            Some(format!("rgb({r}, {g}, {b})"))
        }
    } else {
        Some(format!("#{r:02x}{g:02x}{b:02x}"))
    }
}

/// `#rgba` and `#rrggbbaa`, which GTK3's `gdk::RGBA::parse` doesn't understand.
fn hex_with_alpha(t: &str) -> Option<(u8, u8, u8, f64)> {
    let h = t.strip_prefix('#').filter(|h| h.is_ascii())?;
    let byte = |s: &str| u8::from_str_radix(s, 16).ok();
    let v: Vec<u8> = match h.len() {
        4 => h
            .chars()
            .map(|c| byte(&c.to_string()).map(|n| n * 17))
            .collect::<Option<_>>()?,
        8 => (0..4)
            .map(|i| byte(&h[i * 2..i * 2 + 2]))
            .collect::<Option<_>>()?,
        _ => return None,
    };
    Some((v[0], v[1], v[2], v[3] as f64 / 255.0))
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
    clipboard.connect_local("owner-change", false, move |args| {
        // Did the owner go away (the app or its window closed) instead of a new one arriving?
        let gone = args
            .get(1)
            .and_then(|v| v.get::<gdk::Event>().ok())
            .and_then(|e| e.downcast::<gdk::EventOwnerChange>().ok())
            .is_some_and(|e| {
                matches!(
                    e.reason(),
                    gdk::OwnerChange::Destroy | gdk::OwnerChange::Close
                )
            });
        CHANGES.fetch_add(1, Ordering::Relaxed);
        if let Some(app) = app.upgrade() {
            if gone {
                owner_gone(&app);
            } else {
                on_change(&app);
            }
        }
        None
    });
}

/// 6.1: the app that owned the clipboard closed and took it away (X11 keeps nothing by itself). If
/// nobody recovers it (Cinnamon's manager, csd-clipboard, recovers, with all its formats, the
/// content of the apps that ask for it), the latest history item is restored. We don't take
/// ownership of everything that is copied: that way no rich formats are lost while the app is still
/// open (ADR-019).
fn owner_gone(app: &Rc<App>) {
    if !app.cfg.borrow().keep_clipboard || app.incognito.get() {
        return;
    }
    let app = app.clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || {
        let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
        clipboard.request_contents(&gdk::Atom::intern("TARGETS"), move |_, sd| {
            if sd.targets().is_some_and(|t| !t.is_empty()) {
                crate::debug!("clipboard: the owner went away, but another one recovered it");
                return;
            }
            app.restore_latest();
        });
    });
}

/// Does the class of the active window (`WM_CLASS`, "instance class") belong to an excluded app?
pub fn is_excluded(class: &str, excluded: &[String]) -> bool {
    let class = class.to_lowercase();
    excluded
        .iter()
        .any(|e| !e.trim().is_empty() && class.contains(&e.trim().to_lowercase()))
}

fn on_change(app: &Rc<App>) {
    if app.incognito.get() {
        crate::debug!("clipboard: change ignored (incognito)");
        return;
    }
    // Exclusion list (3.4): whoever copies is the window that is active right now.
    let excluded = app.cfg.borrow().excluded_apps.clone();
    if !excluded.is_empty()
        && let Some(class) = crate::x11::active_window_class()
        && is_excluded(&class, &excluded)
    {
        crate::debug!("clipboard: change ignored (excluded app: {})", class.trim());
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
        crate::debug!("clipboard: owner-change, targets = {targets:?}");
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
                    store(
                        &app,
                        Kind::File,
                        &content,
                        &db::hash(content.as_bytes()),
                        None,
                    );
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
                    store(&app, Kind::Image, "", &h, None);
                    return;
                }
                let path = app.db.images_dir.join(format!("{h}.png"));
                if pb.savev(&path, "png", &[]).is_ok() {
                    store(&app, Kind::Image, &path.to_string_lossy(), &h, None);
                }
            });
        } else if has_text {
            let app = app.clone();
            let has_html = app.cfg.borrow().keep_formatting && has(HTML);
            let change = CHANGES.load(Ordering::Relaxed);
            cb.request_text(move |cb, text| {
                let Some(text) = text else { return };
                if text.trim().is_empty() || text.len() > app.cfg.borrow().max_text_bytes {
                    return;
                }
                // What we copy ourselves from the emoji/character picker doesn't go into the
                // history.
                if app.ignore_next.borrow_mut().take().as_deref() == Some(text) {
                    return;
                }
                let (kind, text) = (detect_kind(text), text.to_string());
                let hash = db::hash(text.as_bytes());
                if !has_html {
                    return store(&app, kind, &text, &hash, None);
                }
                let app = app.clone();
                cb.request_contents(&gdk::Atom::intern(HTML), move |_, sd| {
                    // If something else was copied meanwhile, this HTML is not from this text.
                    let same = CHANGES.load(Ordering::Relaxed) == change;
                    let max = app.cfg.borrow().max_text_bytes;
                    let html = decode_html(&sd.data()).filter(|h| same && h.len() <= max);
                    store(&app, kind, &text, &hash, html.as_deref());
                });
            });
        }
    });
}

fn store(app: &Rc<App>, kind: Kind, content: &str, hash: &str, html: Option<&str>) {
    crate::debug!(
        "clipboard: save {} ({} bytes, {} of formatting)",
        kind.as_str(),
        content.len(),
        html.map_or(0, str::len)
    );
    // If the hash already exists only the date is updated (the empty content is not used).
    let is_new = !app.db.exists(hash);
    if app.db.add(kind, content, hash, html).is_ok() {
        if is_new {
            app.play_sound("message", crate::i18n::tr("CinnaClip: copied"));
        }
        app.db.prune(app.cfg.borrow().max_history);
        if app.window.is_visible() {
            let app = app.clone();
            glib::idle_add_local_once(move || app.refresh_clipboard());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_in_any_encoding() {
        let meta = "<meta http-equiv=\"content-type\" content=\"text/html; charset=utf-8\">";
        let want = Some(format!("{meta}<b>ñ</b>"));
        let units: Vec<u16> = "<b>ñ</b>".encode_utf16().collect();
        let le: Vec<u8> = units.iter().flat_map(|u| u.to_le_bytes()).collect();
        let be: Vec<u8> = units.iter().flat_map(|u| u.to_be_bytes()).collect();
        assert_eq!(decode_html("<b>ñ</b>\0".as_bytes()), want);
        assert_eq!(decode_html(&le), want);
        assert_eq!(decode_html(&[&[0xff, 0xfe], &le[..]].concat()), want);
        assert_eq!(decode_html(&[&[0xfe, 0xff], &be[..]].concat()), want);
        // Already declared: untouched, so copying it again doesn't change it.
        assert_eq!(decode_html(want.as_ref().unwrap().as_bytes()), want);
        assert_eq!(decode_html(b""), None);
        assert_eq!(decode_html(&[0x3c, 0xff, 0xff]), None);
    }

    #[test]
    fn colors() {
        for t in [
            "#ff7800",
            "#abc",
            "#ff7800cc",
            " #ABCDEF ",
            "rgb(1, 2, 3)",
            "hsla(10, 50%, 50%, 0.5)",
        ] {
            assert!(is_color(t), "{t} should be a color");
        }
        for t in [
            "#gg0000",
            "ff7800",
            "#12345",
            "rgb(1, 2, 3",
            "#ff7800\n#000",
        ] {
            assert!(!is_color(t), "{t} should not be a color");
        }
    }

    #[test]
    fn links() {
        for t in [
            "https://github.com/x",
            "http://a.b",
            "www.example.com",
            "mailto:a@b.c",
            "ftp://x.org",
        ] {
            assert!(is_link(t), "{t} should be a link");
        }
        for t in ["https://a b", "http", "see https://x.org", "github.com"] {
            assert!(!is_link(t), "{t} should not be a link");
        }
    }

    #[test]
    fn code() {
        assert!(is_code(
            "fn main() {\n    let x = 5;\n    println!(\"{}\", x);\n}"
        ));
        assert!(is_code("def f(x):\n    return x + 1\n"));
        assert!(is_code("let x = foo(); return x;"));
        assert!(!is_code("Hola, ¿cómo estás? Nos vemos mañana."));
        assert!(!is_code("List:\n- bread\n- milk"));
    }

    #[test]
    fn excluded_apps() {
        let ex = vec!["keepassxc".to_string(), "Bitwarden".to_string()];
        assert!(is_excluded("keepassxc keepassxc ", &ex));
        assert!(is_excluded("org.keepassxc.KeePassXC KeePassXC", &ex));
        assert!(is_excluded("bitwarden Bitwarden", &ex));
        assert!(!is_excluded("firefox Firefox", &ex));
        assert!(!is_excluded("firefox", &["".to_string(), "  ".to_string()]));
        assert!(!is_excluded("firefox", &[]));
    }

    #[test]
    fn kind_detected_by_priority() {
        assert_eq!(detect_kind("#ff7800"), Kind::Color);
        assert_eq!(detect_kind("https://x.org"), Kind::Link);
        assert_eq!(detect_kind("const a = 1;\nexport default a;"), Kind::Code);
        assert_eq!(detect_kind("Texto normal con acentos: café."), Kind::Text);
    }

    #[test]
    fn converts_color() {
        assert_eq!(
            convert_color("#ff7800").as_deref(),
            Some("rgb(255, 120, 0)")
        );
        assert_eq!(
            convert_color("rgb(255, 120, 0)").as_deref(),
            Some("#ff7800")
        );
        assert_eq!(
            convert_color("#ff780080").as_deref(),
            Some("rgba(255, 120, 0, 0.50)")
        );
        assert_eq!(
            convert_color("#f708").as_deref(),
            Some("rgba(255, 119, 0, 0.53)")
        );
        assert_eq!(
            convert_color("#ff7800ff").as_deref(),
            Some("rgb(255, 120, 0)")
        );
        assert_eq!(convert_color("not a color"), None);
        assert_eq!(convert_color("#ñañaña"), None);
    }
}
