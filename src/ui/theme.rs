//! Light/dark theme: tag colors readable on both and CSS of the window.
//! The pure part (contrast, palette choice, CSS) is separate so it can be tested without GTK.
use super::*;

/// Relative luminance (WCAG 2.1) of an sRGB color with components 0..1.
pub(crate) fn luminance((r, g, b): (f64, f64, f64)) -> f64 {
    let ch = |v: f64| {
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b)
}

/// WCAG contrast ratio (1..21). Only the tests use it (and scripts/themes/contrast.py).
#[cfg(test)]
pub(crate) fn contrast(a: (f64, f64, f64), b: (f64, f64, f64)) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
pub(crate) fn hex(h: &str) -> (f64, f64, f64) {
    let v = |i: usize| u8::from_str_radix(&h[1 + i * 2..3 + i * 2], 16).unwrap_or(0) as f64 / 255.0;
    (v(0), v(1), v(2))
}

/// Is the list background dark? (Mint-Y-Dark ≈ 0.03; Mint-L-Dark ≈ 0.05; light themes > 0.9)
pub(crate) fn is_dark(base: (f64, f64, f64)) -> bool {
    luminance(base) < 0.18
}

/// Color of tag `i` for a light or dark background.
pub(crate) fn tag_color(i: usize, dark: bool) -> &'static str {
    let (_, light, darkc) = TAG_COLORS[i];
    if dark { darkc } else { light }
}

/// Complete CSS of the window: the fixed part plus the tag colors of the matching palette.
pub(crate) fn css(dark: bool) -> String {
    let mut s = String::from(CSS);
    for i in 0..TAG_COLORS.len() {
        s.push_str(&format!(
            ".tag-{i}, .clip-row:selected .tag-{i} {{ color: {}; }}\n",
            tag_color(i, dark)
        ));
    }
    s
}

impl App {
    /// Reads the list background of the current theme and applies the CSS with the right palette.
    pub(super) fn apply_theme_css(&self) {
        let ctx = self.list.style_context();
        let base = ctx
            .lookup_color("theme_base_color")
            .map(|c| (c.red(), c.green(), c.blue()))
            .unwrap_or((1.0, 1.0, 1.0));
        let dark = is_dark(base);
        self.dark.set(dark);
        let _ = self.css.load_from_data(css(dark).as_bytes());
        crate::debug!("theme: background {base:?}, dark = {dark}");
    }

    /// Applies the CSS again when the user switches themes with CinnaClip open.
    pub(super) fn watch_theme(self: &Rc<Self>) {
        let Some(settings) = gtk::Settings::default() else {
            return;
        };
        for prop in ["gtk-theme-name", "gtk-application-prefer-dark-theme"] {
            let w = Rc::downgrade(self);
            settings.connect_notify_local(Some(prop), move |_, _| {
                let w = w.clone();
                // The new style is resolved after the notification.
                glib::idle_add_local_once(move || {
                    if let Some(app) = w.upgrade() {
                        app.apply_theme_css();
                        app.refresh_clipboard();
                    }
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Real list backgrounds: Mint-Y / Mint-L-Darker (white), Mint-X, Mint-Y-Dark, Mint-L-Dark,
    // Adwaita-dark.
    const LIGHT: [&str; 2] = ["#ffffff", "#f7f7f7"];
    const DARK: [&str; 3] = ["#2e2e33", "#404040", "#2d2d2d"];

    #[test]
    fn wcag_contrast() {
        assert!((contrast(hex("#000000"), hex("#ffffff")) - 21.0).abs() < 0.01);
        assert!((contrast(hex("#777777"), hex("#777777")) - 1.0).abs() < 0.01);
    }

    #[test]
    fn detects_dark_themes() {
        for b in LIGHT {
            assert!(!is_dark(hex(b)), "{b}");
        }
        for b in DARK {
            assert!(is_dark(hex(b)), "{b}");
        }
    }

    #[test]
    fn tags_readable_on_light_and_dark() {
        for (i, (name, _, _)) in TAG_COLORS.iter().enumerate() {
            for (bases, dark) in [(&LIGHT[..], false), (&DARK[..], true)] {
                for b in bases {
                    let c = contrast(hex(tag_color(i, dark)), hex(b));
                    assert!(c >= 3.0, "{name} on {b}: {c:.2}:1 (min. 3:1)");
                }
            }
        }
    }

    #[test]
    fn css_has_the_nine_tags() {
        let s = css(true);
        for i in 0..TAG_COLORS.len() {
            assert!(s.contains(&format!(".tag-{i} {{ color: {};", tag_color(i, true))));
        }
        assert!(css(false).contains(tag_color(0, false)));
    }
}
