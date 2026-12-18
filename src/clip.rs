//! Clipboard watching (X11 through GTK) and content classification.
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
                // What we copy ourselves from the emoji/character picker doesn't go into the
                // history.
                if app.ignore_next.borrow_mut().take().as_deref() == Some(text) {
                    return;
                }
                store(&app, detect_kind(text), text, &db::hash(text.as_bytes()));
            });
        }
    });
}

fn store(app: &Rc<App>, kind: Kind, content: &str, hash: &str) {
    crate::debug!(
        "clipboard: save {} ({} bytes)",
        kind.as_str(),
        content.len()
    );
    // If the hash already exists only the date is updated (the empty content is not used).
    let is_new = !app.db.exists(hash);
    if app.db.add(kind, content, hash).is_ok() {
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
