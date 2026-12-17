//! Tema claro/oscuro: colores de etiqueta legibles en ambos y CSS de la ventana.
//! Lo puro (contraste, elección de paleta, CSS) está separado para poder probarlo sin GTK.
use super::*;

/// Luminancia relativa (WCAG 2.1) de un color sRGB con componentes 0..1.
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

/// Relación de contraste WCAG (1..21). Solo la usan los tests (y scripts/themes/contrast.py).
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

/// ¿El fondo de la lista es oscuro? (Mint-Y-Dark ≈ 0,03; Mint-L-Dark ≈ 0,05; temas claros > 0,9)
pub(crate) fn is_dark(base: (f64, f64, f64)) -> bool {
    luminance(base) < 0.18
}

/// Color de la etiqueta `i` para un fondo claro u oscuro.
pub(crate) fn tag_color(i: usize, dark: bool) -> &'static str {
    let (_, light, darkc) = TAG_COLORS[i];
    if dark { darkc } else { light }
}

/// CSS completo de la ventana: el fijo más los bordes de etiqueta de la paleta que toca.
pub(crate) fn css(dark: bool) -> String {
    let mut s = String::from(CSS);
    for i in 0..TAG_COLORS.len() {
        s.push_str(&format!(
            ".tag-{i} {{ border-left-color: {}; }}\n",
            tag_color(i, dark)
        ));
    }
    s
}

impl App {
    /// Lee el fondo de la lista del tema actual y aplica el CSS con la paleta adecuada.
    pub(super) fn apply_theme_css(&self) {
        let ctx = self.list.style_context();
        let base = ctx
            .lookup_color("theme_base_color")
            .map(|c| (c.red(), c.green(), c.blue()))
            .unwrap_or((1.0, 1.0, 1.0));
        let dark = is_dark(base);
        self.dark.set(dark);
        let _ = self.css.load_from_data(css(dark).as_bytes());
        crate::debug!("tema: fondo {base:?}, oscuro = {dark}");
    }

    /// Volver a aplicar el CSS cuando el usuario cambia de tema con Canela abierta.
    pub(super) fn watch_theme(self: &Rc<Self>) {
        let Some(settings) = gtk::Settings::default() else {
            return;
        };
        for prop in ["gtk-theme-name", "gtk-application-prefer-dark-theme"] {
            let w = Rc::downgrade(self);
            settings.connect_notify_local(Some(prop), move |_, _| {
                let w = w.clone();
                // El estilo nuevo se resuelve después de la notificación.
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

    // Fondos de lista reales: Mint-Y / Mint-L-Darker (blanco), Mint-X, Mint-Y-Dark, Mint-L-Dark, Adwaita-dark.
    const CLAROS: [&str; 2] = ["#ffffff", "#f7f7f7"];
    const OSCUROS: [&str; 3] = ["#2e2e33", "#404040", "#2d2d2d"];

    #[test]
    fn contraste_wcag() {
        assert!((contrast(hex("#000000"), hex("#ffffff")) - 21.0).abs() < 0.01);
        assert!((contrast(hex("#777777"), hex("#777777")) - 1.0).abs() < 0.01);
    }

    #[test]
    fn detecta_temas_oscuros() {
        for b in CLAROS {
            assert!(!is_dark(hex(b)), "{b}");
        }
        for b in OSCUROS {
            assert!(is_dark(hex(b)), "{b}");
        }
    }

    #[test]
    fn etiquetas_legibles_en_claro_y_oscuro() {
        for (i, (name, _, _)) in TAG_COLORS.iter().enumerate() {
            for (bases, dark) in [(&CLAROS[..], false), (&OSCUROS[..], true)] {
                for b in bases {
                    let c = contrast(hex(tag_color(i, dark)), hex(b));
                    assert!(c >= 3.0, "{name} sobre {b}: {c:.2}:1 (mín. 3:1)");
                }
            }
        }
    }

    #[test]
    fn css_trae_las_nueve_etiquetas() {
        let s = css(true);
        for i in 0..TAG_COLORS.len() {
            assert!(s.contains(&format!(
                ".tag-{i} {{ border-left-color: {};",
                tag_color(i, true)
            )));
        }
        assert!(css(false).contains(tag_color(0, false)));
    }
}
