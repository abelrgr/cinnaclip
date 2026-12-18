//! Configuración en vivo: recarga en caliente de config.toml (3.2) y ventana de preferencias (3.1).
use super::*;

impl App {
    /// Vigila config.toml y aplica los cambios sin reiniciar (también los que hace la propia
    /// ventana de preferencias, que solo escribe el archivo).
    pub(super) fn watch_config(self: &Rc<Self>) {
        let file = gio::File::for_path(crate::config::path());
        let Ok(monitor) = file.monitor_file(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)
        else {
            crate::debug!("config: no se pudo vigilar config.toml; los cambios piden reiniciar");
            return;
        };
        let w = Rc::downgrade(self);
        monitor.connect_changed(move |_, _, _, event| {
            if event == gio::FileMonitorEvent::Deleted {
                return;
            }
            let Some(app) = w.upgrade() else { return };
            // Los editores escriben en varios pasos: esperar a que se calme.
            if app.reload_pending.replace(true) {
                return;
            }
            let w = Rc::downgrade(&app);
            glib::timeout_add_local_once(Duration::from_millis(300), move || {
                if let Some(app) = w.upgrade() {
                    app.reload_pending.set(false);
                    app.reload_config();
                }
            });
        });
        *self.config_monitor.borrow_mut() = Some(monitor);
    }

    /// Lee config.toml de nuevo. Si tiene un error, se conserva la configuración actual.
    pub(super) fn reload_config(self: &Rc<Self>) {
        match Config::try_load() {
            Err(e) => crate::debug!("config: {e}; se conserva la configuración actual"),
            Ok(new) => {
                let old = self.cfg.replace(new);
                self.apply_config(&old);
            }
        }
    }

    /// Aplica lo que no se lee solo al usarse (casi todo se lee con `cfg.borrow()` en el momento).
    fn apply_config(self: &Rc<Self>, old: &Config) {
        let (tone, max, size, tray, tab_labels) = {
            let c = self.cfg.borrow();
            (
                c.skin_tone,
                c.max_history,
                (c.width, c.height),
                c.show_tray_icon,
                c.show_tab_labels,
            )
        };
        if tab_labels != old.show_tab_labels {
            set_tab_labels(&self.tabs, tab_labels);
            crate::debug!(
                "pestañas: {}",
                if tab_labels {
                    "con nombres"
                } else {
                    "solo iconos"
                }
            );
        }
        if tray != old.show_tray_icon {
            self.set_tray(tray);
        }
        if tone != old.skin_tone {
            self.tone_btn.set_label(emoji::TONES[tone as usize]);
        }
        if max < old.max_history {
            self.db.prune(max);
        }
        if self.window.is_visible() {
            if size != (old.width, old.height) {
                self.window.resize(size.0, size.1);
            }
            self.refresh();
        }
        crate::debug!("config: recargada");
    }
}

// ---------------- Ventana de preferencias (3.1) y atajos editables (3.3) ----------------

/// Versiones de Unicode Emoji que se pueden elegir (la fuente de Mint 22 llega a 15.1).
const EMOJI_VERSIONS: [f32; 8] = [12.0, 12.1, 13.0, 13.1, 14.0, 15.0, 15.1, 16.0];

/// Fila siguiente a la última ocupada del Grid.
fn next_row(g: &gtk::Grid) -> i32 {
    g.children()
        .iter()
        .map(|c| g.cell_top_attach(c) + g.cell_height(c))
        .max()
        .unwrap_or(0)
}

fn page() -> gtk::Grid {
    let g = gtk::Grid::new();
    g.set_row_spacing(10);
    g.set_column_spacing(16);
    g.set_margin_start(18);
    g.set_margin_end(18);
    g.set_margin_top(18);
    g.set_margin_bottom(18);
    g
}

/// Una fila: etiqueta (y ayuda debajo, opcional) a la izquierda y el control a la derecha.
fn row(g: &gtk::Grid, label: &str, help: Option<&str>, w: &impl IsA<gtk::Widget>) {
    let r = next_row(g);
    let vb = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let l = gtk::Label::new(Some(label));
    l.set_xalign(0.0);
    vb.pack_start(&l, false, false, 0);
    if let Some(h) = help {
        let h = gtk::Label::new(Some(h));
        h.set_xalign(0.0);
        h.set_line_wrap(true);
        h.set_max_width_chars(48);
        h.style_context().add_class("dim-label");
        h.style_context().add_class("status");
        vb.pack_start(&h, false, false, 0);
    }
    vb.set_hexpand(true);
    w.set_valign(gtk::Align::Center);
    w.set_halign(gtk::Align::End);
    g.attach(&vb, 0, r, 1, 1);
    g.attach(w, 1, r, 1, 1);
}

/// Una fila de ancho completo (para listas): título y ayuda arriba, el control debajo.
fn block(g: &gtk::Grid, label: &str, help: &str, w: &impl IsA<gtk::Widget>) {
    let r = next_row(g);
    let l = gtk::Label::new(Some(label));
    l.set_xalign(0.0);
    let h = gtk::Label::new(Some(help));
    h.set_xalign(0.0);
    h.set_line_wrap(true);
    h.style_context().add_class("dim-label");
    h.style_context().add_class("status");
    let vb = gtk::Box::new(gtk::Orientation::Vertical, 4);
    vb.pack_start(&l, false, false, 0);
    vb.pack_start(&h, false, false, 0);
    vb.pack_start(w, true, true, 0);
    g.attach(&vb, 0, r, 2, 1);
}

fn spin(min: f64, max: f64, step: f64, value: f64) -> gtk::SpinButton {
    let s = gtk::SpinButton::with_range(min, max, step);
    s.set_value(value);
    s
}

fn switch(on: bool) -> gtk::Switch {
    let s = gtk::Switch::new();
    s.set_active(on);
    s
}

/// Cuadro de texto de varias líneas para listas (una entrada por línea).
fn list_editor(items: &[String]) -> (gtk::ScrolledWindow, gtk::TextBuffer) {
    let tv = gtk::TextView::new();
    tv.set_monospace(true);
    tv.set_left_margin(6);
    tv.set_top_margin(4);
    let buf = tv.buffer().expect("TextView sin buffer");
    buf.set_text(&items.join("\n"));
    let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    sw.set_shadow_type(gtk::ShadowType::In);
    sw.set_min_content_height(110);
    sw.add(&tv);
    (sw, buf)
}

/// Enlaces del autor (de https://abelgalloruiz.me/): (texto, dirección).
const AUTHOR_LINKS: [(&str, &str); 4] = [
    ("abelgalloruiz.me", "https://abelgalloruiz.me/"),
    ("GitHub", "https://github.com/abelrgr"),
    ("LinkedIn", "https://www.linkedin.com/in/abel-gallo-ruiz/"),
    ("abelgalloruiz@gmail.com", "mailto:abelgalloruiz@gmail.com"),
];

/// Página «Acerca de»: la app, su licencia y su autor. Devuelve también el primer enlace.
fn about_page() -> (gtk::Grid, gtk::Widget) {
    let g = page();
    let vb = gtk::Box::new(gtk::Orientation::Vertical, 6);
    vb.set_hexpand(true);
    let label = |text: &str, dim: bool| {
        let l = gtk::Label::new(Some(text));
        l.set_line_wrap(true);
        l.set_max_width_chars(58);
        l.set_justify(gtk::Justification::Center);
        if dim {
            l.style_context().add_class("dim-label");
        }
        vb.pack_start(&l, false, false, 0);
        l
    };
    let icon = gtk::Image::from_icon_name(Some(icons::app()), gtk::IconSize::Dialog);
    icon.set_pixel_size(80);
    vb.pack_start(&icon, false, false, 0);
    label("", false).set_markup(&format!(
        "<span size=\"x-large\" weight=\"bold\">{}</span>",
        crate::APP_NAME
    ));
    label(&trf!("Versión {}", env!("CARGO_PKG_VERSION")), true);
    label(
        tr("Historial del portapapeles, emoji y mapa de caracteres para Linux Mint / Cinnamon."),
        false,
    );
    label(
        tr("Software libre, con licencia GPL 3.0 o posterior."),
        true,
    );

    let line = gtk::Separator::new(gtk::Orientation::Horizontal);
    line.set_margin_top(8);
    line.set_margin_bottom(8);
    vb.pack_start(&line, false, false, 0);

    label(tr("Creada por"), true);
    label("", false).set_markup("<span size=\"large\" weight=\"bold\">Abel Gallo Ruiz</span>");
    let links = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    links.set_halign(gtk::Align::Center);
    for (text, uri) in AUTHOR_LINKS {
        links.pack_start(&gtk::LinkButton::with_label(uri, text), false, false, 0);
    }
    vb.pack_start(&links, false, false, 0);
    g.attach(&vb, 0, 0, 2, 1);
    let first = links.children()[0].clone();
    (g, first)
}

fn buffer_text(b: &gtk::TextBuffer) -> String {
    let (s, e) = b.bounds();
    b.text(&s, &e, false)
        .map(|t| t.to_string())
        .unwrap_or_default()
}

impl App {
    /// Cambia la configuración, la guarda (config.toml) y aplica lo que haga falta.
    fn update_cfg(self: &Rc<Self>, f: impl FnOnce(&mut Config)) {
        let old = self.cfg.borrow().clone();
        {
            let mut c = self.cfg.borrow_mut();
            f(&mut c);
            *c = c.clone().sanitized();
        }
        self.cfg.borrow().save();
        self.apply_config(&old);
    }

    /// Abre (o trae al frente) la ventana de preferencias. Con `page` ("general", "portapapeles",
    /// "emoji", "pegado", "atajos", "acciones", "avanzado", "acerca") abre en esa página con el foco en su primer control.
    pub fn show_preferences(self: &Rc<Self>, page: Option<&str>) {
        self.hide();
        if self.prefs.borrow().is_none() {
            let built = self.build_preferences();
            built.window.show_all();
            *self.prefs.borrow_mut() = Some(built);
        }
        let Some(p) = self.prefs.borrow().clone() else {
            return;
        };
        if let Some(name) = page
            && let Some(child) = p.stack.child_by_name(name)
        {
            p.stack.set_visible_child(&child);
            crate::debug!("preferencias: página {name}");
            // El primer control de cada página se recuerda al construirla: una página que nunca
            // se mostró todavía no tiene posiciones y `child_focus` elegiría cualquiera.
            if let Some(w) = p.first.get(name) {
                w.grab_focus();
            }
        }
        p.window.present();
    }

    fn build_preferences(self: &Rc<Self>) -> Prefs {
        let cfg = self.cfg.borrow().clone();
        let win = gtk::Window::new(gtk::WindowType::Toplevel);
        win.set_application(Some(&self.gtk_app));
        win.set_title(&trf!("Preferencias de {}", crate::APP_NAME));
        win.set_icon_name(Some(icons::app()));
        win.set_default_size(660, 500);
        win.set_position(gtk::WindowPosition::Center);
        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::None);
        let side = gtk::StackSidebar::new();
        side.set_stack(&stack);
        let hb = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        hb.pack_start(&side, false, false, 0);
        hb.pack_start(
            &gtk::Separator::new(gtk::Orientation::Vertical),
            false,
            false,
            0,
        );
        hb.pack_start(&stack, true, true, 0);
        win.add(&hb);
        let first: RefCell<HashMap<String, gtk::Widget>> = RefCell::new(HashMap::new());
        // Agrega la página `g` y recuerda su primer control `f` (para --preferences PÁGINA).
        let add = |g: &gtk::Grid, name: &str, title: &str, f: &gtk::Widget| {
            let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
            sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
            sw.add(g);
            stack.add_titled(&sw, name, title);
            first.borrow_mut().insert(name.to_string(), f.clone());
        };

        // ---- General ----
        let g = page();
        let open_at = gtk::ComboBoxText::new();
        open_at.append(Some("pointer"), tr("Junto al puntero"));
        open_at.append(Some("center"), tr("Centrada en el monitor"));
        open_at.append(Some("caret"), tr("Junto al cursor de texto"));
        open_at.set_active_id(Some(&cfg.open_at));
        open_at.connect_changed(weak!(self, app, |c| {
            let v = c.active_id().map(|s| s.to_string()).unwrap_or_default();
            app.update_cfg(|cfg| cfg.open_at = v);
        }));
        row(
            &g,
            tr("Dónde abrir la ventana"),
            Some(tr(
                "«Cursor de texto» funciona en las apps que exponen accesibilidad (GTK: xed, Nemo, terminal…); en las demás se usa el puntero.",
            )),
            &open_at,
        );
        let width = spin(320.0, 1600.0, 10.0, cfg.width as f64);
        width.connect_value_changed(weak!(self, app, |s| {
            let v = s.value() as i32;
            app.update_cfg(|c| c.width = v);
        }));
        row(&g, tr("Ancho de la ventana"), None, &width);
        let height = spin(300.0, 1600.0, 10.0, cfg.height as f64);
        height.connect_value_changed(weak!(self, app, |s| {
            let v = s.value() as i32;
            app.update_cfg(|c| c.height = v);
        }));
        row(&g, tr("Alto de la ventana"), None, &height);
        let hide = switch(cfg.hide_on_focus_out);
        hide.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.hide_on_focus_out = v);
        }));
        let tray = switch(cfg.show_tray_icon);
        tray.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.show_tray_icon = v);
        }));
        row(
            &g,
            tr("Icono en el panel"),
            Some(tr(
                "Clic: historial. Menú: emoji, caracteres, incógnito, limpiar y preferencias.",
            )),
            &tray,
        );
        row(
            &g,
            tr("Ocultar al perder el foco"),
            Some(tr("Al hacer clic en otra ventana, Canela se cierra.")),
            &hide,
        );
        let tab_labels = switch(cfg.show_tab_labels);
        tab_labels.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.show_tab_labels = v);
        }));
        row(
            &g,
            tr("Nombres en las pestañas"),
            Some(tr(
                "«Portapapeles», «Emoji» y «Caracteres» junto a su icono. Apagado: solo el icono.",
            )),
            &tab_labels,
        );
        let lang = gtk::ComboBoxText::new();
        lang.append(Some("auto"), tr("El del sistema"));
        lang.append(Some("es"), "Español");
        lang.append(Some("en"), "English");
        lang.set_active_id(Some(&cfg.language));
        let restart = gtk::Button::with_label(tr("Reiniciar Canela"));
        restart.set_sensitive(crate::i18n::resolve(&cfg.language) != crate::i18n::current());
        let rb = restart.clone();
        lang.connect_changed(weak!(self, app, |c| {
            let v = c.active_id().map(|s| s.to_string()).unwrap_or_default();
            rb.set_sensitive(crate::i18n::resolve(&v) != crate::i18n::current());
            app.update_cfg(|cfg| cfg.language = v);
        }));
        row(
            &g,
            tr("Idioma"),
            Some(tr("Se aplica al reiniciar Canela.")),
            &lang,
        );
        restart.connect_clicked(weak!(self, app, |_| app.restart(true)));
        row(&g, "", None, &restart);
        add(&g, "general", tr("General"), open_at.upcast_ref());

        // ---- Portapapeles ----
        let g = page();
        let max = spin(10.0, 5000.0, 10.0, cfg.max_history as f64);
        max.connect_value_changed(weak!(self, app, |s| {
            let v = s.value() as u32;
            app.update_cfg(|c| c.max_history = v);
        }));
        row(
            &g,
            tr("Elementos en el historial"),
            Some(tr("Los fijados y etiquetados no cuentan ni se borran.")),
            &max,
        );
        let search = gtk::ComboBoxText::new();
        search.append(Some("fuzzy"), tr("Por letras"));
        search.append(Some("words"), tr("Por palabras"));
        search.set_active_id(Some(&cfg.search_mode));
        search.connect_changed(weak!(self, app, |c| {
            let v = c.active_id().map(|s| s.to_string()).unwrap_or_default();
            app.update_cfg(|cfg| cfg.search_mode = v);
        }));
        row(
            &g,
            tr("Búsqueda"),
            Some(tr(
                "Por letras: basta con las letras en orden («glphus» encuentra «glyphous»). Por \
                 palabras: cada palabra tiene que estar tal cual, en cualquier orden. En las dos \
                 da igual usar mayúsculas o tildes.",
            )),
            &search,
        );
        let keep = switch(cfg.keep_clipboard);
        keep.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.keep_clipboard = v);
        }));
        row(
            &g,
            tr("Conservar lo copiado al cerrar la app"),
            Some(tr(
                "Si cierras la app de la que copiaste, lo copiado sigue disponible para pegar.",
            )),
            &keep,
        );
        let sounds = switch(cfg.sounds);
        let canberra = glib::find_program_in_path("canberra-gtk-play").is_some();
        sounds.set_sensitive(canberra);
        sounds.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.sounds = v);
            app.play_sound("message", tr("Canela: sonido activado"));
        }));
        row(
            &g,
            tr("Sonido al copiar"),
            Some(if canberra {
                tr("Un aviso suave al guardar algo nuevo, con el tema de sonido del sistema.")
            } else {
                tr("Necesita canberra-gtk-play (paquete gnome-session-canberra).")
            }),
            &sounds,
        );
        let imgs = switch(cfg.save_images);
        imgs.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.save_images = v);
        }));
        row(&g, tr("Guardar imágenes"), None, &imgs);
        let secrets = switch(cfg.ignore_secrets);
        secrets.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.ignore_secrets = v);
        }));
        row(
            &g,
            tr("No guardar contraseñas"),
            Some(tr("Lo que KeePassXC y otros gestores marcan como secreto.")),
            &secrets,
        );
        let kb = spin(1.0, 100_000.0, 100.0, (cfg.max_text_bytes / 1000) as f64);
        kb.connect_value_changed(weak!(self, app, |s| {
            let v = s.value() as usize * 1000;
            app.update_cfg(|c| c.max_text_bytes = v);
        }));
        row(
            &g,
            tr("Tamaño máximo de un texto (KB)"),
            Some(tr("Los textos más grandes no se guardan.")),
            &kb,
        );
        let (excl, excl_buf) = list_editor(&cfg.excluded_apps);
        excl_buf.connect_changed(weak!(self, app, |b| {
            let v = crate::config::parse_list(&buffer_text(b));
            app.update_cfg(|c| c.excluded_apps = v);
        }));
        block(
            &g,
            tr("No guardar lo copiado desde estas apps"),
            tr(
                "Una por línea: el nombre de su clase de ventana (p. ej. keepassxc, bitwarden). Para ver la \
                de una ventana, ejecuta «xprop WM_CLASS» y haz clic en ella.",
            ),
            &excl,
        );
        add(&g, "portapapeles", tr("Portapapeles"), max.upcast_ref());

        // ---- Emoji ----
        let g = page();
        let tone = gtk::ComboBoxText::new();
        for (i, t) in emoji::TONES.iter().enumerate() {
            tone.append(Some(&i.to_string()), t);
        }
        tone.set_active_id(Some(&cfg.skin_tone.to_string()));
        tone.connect_changed(weak!(self, app, |c| {
            let v = c.active_id().and_then(|s| s.parse().ok()).unwrap_or(0);
            app.update_cfg(|cfg| cfg.skin_tone = v);
        }));
        row(&g, tr("Tono de piel"), None, &tone);
        let ver = gtk::ComboBoxText::new();
        for v in EMOJI_VERSIONS {
            ver.append(Some(&v.to_string()), &format!("Emoji {v:.1}"));
        }
        if !ver.set_active_id(Some(&cfg.emoji_max_version.to_string())) {
            ver.append(
                Some(&cfg.emoji_max_version.to_string()),
                &format!("Emoji {:.1}", cfg.emoji_max_version),
            );
            ver.set_active_id(Some(&cfg.emoji_max_version.to_string()));
        }
        ver.connect_changed(weak!(self, app, |c| {
            if let Some(v) = c.active_id().and_then(|s| s.parse::<f32>().ok()) {
                app.update_cfg(|cfg| cfg.emoji_max_version = v);
            }
        }));
        row(
            &g,
            tr("Versión máxima de emoji"),
            Some(tr(
                "Oculta los emoji que tu fuente todavía no dibuja (Linux Mint 22 llega a 15.1).",
            )),
            &ver,
        );
        add(&g, "emoji", tr("Emoji"), tone.upcast_ref());

        // ---- Pegado ----
        let g = page();
        let auto = switch(cfg.auto_paste);
        auto.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.auto_paste = v);
        }));
        row(
            &g,
            tr("Pegar automáticamente"),
            Some(tr("Al elegir un elemento, pegarlo en la ventana anterior.")),
            &auto,
        );
        let delay = spin(0.0, 2000.0, 10.0, cfg.paste_delay_ms as f64);
        delay.connect_value_changed(weak!(self, app, |s| {
            let v = s.value() as u64;
            app.update_cfg(|c| c.paste_delay_ms = v);
        }));
        row(
            &g,
            tr("Espera antes de pegar (ms)"),
            Some(tr("Súbela si alguna app no recibe lo pegado.")),
            &delay,
        );
        let term_key = gtk::ComboBoxText::new();
        for (v, name) in crate::x11::TERMINAL_PASTE_KEYS {
            term_key.append(Some(v), name);
        }
        term_key.set_active_id(Some(&cfg.terminal_paste));
        term_key.connect_changed(weak!(self, app, |c| {
            let v = c.active_id().map(|s| s.to_string()).unwrap_or_default();
            app.update_cfg(|cfg| cfg.terminal_paste = v);
        }));
        row(
            &g,
            tr("Combinación para pegar en terminales"),
            Some(tr(
                "La que usa tu terminal. Con Shift+Insert, Canela también llena la selección \
                 primaria (la del clic central), que es la que pegan xterm o kitty.",
            )),
            &term_key,
        );
        let (terms, terms_buf) = list_editor(&cfg.terminal_classes);
        terms_buf.connect_changed(weak!(self, app, |b| {
            let v = crate::config::parse_list(&buffer_text(b));
            app.update_cfg(|c| c.terminal_classes = v);
        }));
        block(
            &g,
            tr("Terminales"),
            tr(
                "En estas apps se pega con la combinación de arriba. Una clase de ventana por línea.",
            ),
            &terms,
        );
        add(&g, "pegado", tr("Pegado"), auto.upcast_ref());

        // ---- Atajos (3.3) ----
        let (g, f) = self.shortcuts_page(&win);
        add(&g, "atajos", tr("Atajos"), &f);

        // ---- Acciones (Fase 5): qué son, cómo se usan y cuáles hay; se editan en config.toml ----
        let g = page();
        let intro = |text: &str| {
            let l = gtk::Label::new(Some(text));
            l.set_xalign(0.0);
            l.set_line_wrap(true);
            l.set_max_width_chars(60);
            let r = next_row(&g);
            g.attach(&l, 0, r, 2, 1);
        };
        intro(tr(
            "Las acciones hacen algo con un elemento del historial usando otro programa: buscar el \
             texto en la web, abrirlo en el editor, ordenar un JSON, convertirlo en código QR…",
        ));
        intro(tr(
            "Para usarlas, abre el portapapeles, haz clic derecho sobre un elemento (o pulsa \
             Shift+F10) y elige la acción. Las marcadas con Ctrl+Enter se ejecutan directamente \
             con esa tecla.",
        ));
        let heading = gtk::Label::new(None);
        heading.set_markup(&format!("<b>{}</b>", tr("Acciones disponibles")));
        heading.set_xalign(0.0);
        heading.set_margin_top(6);
        let r = next_row(&g);
        g.attach(&heading, 0, r, 2, 1);
        for a in &cfg.actions {
            let kinds = if a.kinds.is_empty() {
                tr("cualquier elemento").to_string()
            } else {
                a.kinds
                    .iter()
                    .map(|k| crate::db::Kind::parse(k).label().to_lowercase())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let prog = a.command.first().cloned().unwrap_or_default();
            let mut help = trf!("Aparece en: {}", kinds);
            if !a.matches.is_empty() {
                help.push_str(&trf!(" · solo si el texto coincide con «{}»", a.matches));
            }
            let missing = glib::find_program_in_path(&prog).is_none();
            if missing {
                help.push_str(&trf!(" · no disponible: falta instalar «{}»", prog));
            }
            let tag = gtk::Label::new(Some(if missing {
                tr("no disponible")
            } else if a.default {
                "Ctrl+Enter"
            } else {
                tr("en el menú")
            }));
            tag.style_context().add_class("dim-label");
            row(&g, &a.name, Some(&help), &tag);
        }
        if cfg.actions.is_empty() {
            row(
                &g,
                tr("No hay acciones"),
                Some(tr("Agrégalas en config.toml (botón de abajo).")),
                &gtk::Label::new(None),
            );
        }
        let edit = gtk::Button::with_label(tr("Editar acciones en config.toml"));
        edit.connect_clicked(weak!(self, app, |_| app.open_config()));
        block(
            &g,
            tr("Crear o cambiar acciones"),
            tr(
                "Cada acción es un bloque [[actions]] en config.toml con: name (nombre), kinds (tipos: \
                text, code, link, color, image, file), matches (expresión regular opcional), command \
                (programa y argumentos; nunca pasa por un shell), default (Ctrl+Enter), stdin y \
                output (\"copy\", \"paste\" o \"image\"). Variables: {text}, {text_url}, {path}, \
                {uri}, {file}. Los cambios se aplican al guardar el archivo.",
            ),
            &edit,
        );
        add(&g, "acciones", tr("Acciones"), edit.upcast_ref());

        // ---- Avanzado ----
        let g = page();
        let path = crate::config::path();
        let open = gtk::Button::with_label(tr("Abrir config.toml"));
        open.connect_clicked(weak!(self, app, |_| app.open_config()));
        row(
            &g,
            tr("Archivo de configuración"),
            Some(&path.to_string_lossy()),
            &open,
        );
        let reset = gtk::Button::with_label(tr("Restablecer…"));
        reset.connect_clicked(weak!(self, app, |b| {
            // Dos pasos, sin diálogos modales.
            let confirm = tr("¿Seguro? Clic otra vez");
            if b.label().is_some_and(|l| l == confirm) {
                let shortcuts = app.cfg.borrow().shortcuts.clone();
                app.update_cfg(|c| {
                    *c = Config {
                        shortcuts,
                        ..Config::default()
                    }
                });
                b.set_label(tr("Restablecido: cierra y vuelve a abrir esta ventana"));
            } else {
                b.set_label(confirm);
            }
        }));
        row(
            &g,
            tr("Valores por defecto"),
            Some(tr(
                "Vuelve todas las opciones a su valor inicial (no toca el historial ni los atajos).",
            )),
            &reset,
        );
        add(&g, "avanzado", tr("Avanzado"), open.upcast_ref());

        let (g, f) = about_page();
        add(&g, "acerca", tr("Acerca de"), &f);

        let w = Rc::downgrade(self);
        win.connect_delete_event(move |_, _| {
            if let Some(app) = w.upgrade() {
                app.capturing.set(None);
                *app.prefs.borrow_mut() = None;
            }
            glib::Propagation::Proceed // se destruye; la próxima vez se construye de nuevo
        });
        Prefs {
            window: win,
            stack,
            first: first.into_inner(),
        }
    }

    /// Página de atajos globales: un botón por atajo que, al pulsarlo, espera la combinación nueva.
    fn shortcuts_page(self: &Rc<Self>, win: &gtk::Window) -> (gtk::Grid, gtk::Widget) {
        let g = page();
        let status = gtk::Label::new(None);
        status.set_xalign(0.0);
        status.set_line_wrap(true);
        let editable = crate::shortcuts::editable() && crate::shortcuts::available();
        let mut buttons = Vec::new();
        for (i, (title, flag, _)) in crate::shortcuts::SHORTCUTS.iter().enumerate() {
            let current = crate::shortcuts::binding_for(flag, &self.cfg.borrow().shortcuts);
            let b = gtk::Button::with_label(&crate::shortcuts::pretty(&current));
            b.set_sensitive(editable);
            b.set_widget_name(&format!("atajo-{}", flag.trim_start_matches('-')));
            b.connect_clicked(weak!(self, app, |b| {
                app.capturing.set(Some(i));
                b.set_label(tr("Pulsa la combinación… (Esc cancela)"));
            }));
            let name = tr(title).trim_start_matches("Canela: ");
            let mut chars = name.chars();
            let name: String = chars
                .next()
                .map(|c| c.to_uppercase().chain(chars).collect())
                .unwrap_or_default();
            row(&g, &name, None, &b);
            buttons.push(b);
        }
        let reset = gtk::Button::with_label(tr("Volver a los atajos por defecto"));
        reset.set_sensitive(editable);
        row(&g, "", None, &reset);
        let r = next_row(&g);
        g.attach(&status, 0, r, 2, 1);
        if !crate::shortcuts::available() {
            status.set_text(tr("No se encontró Cinnamon: crea los atajos a mano en tu escritorio con «canela --clipboard», etc."));
        } else if !crate::shortcuts::editable() {
            status.set_text(tr("En la versión de desarrollo no se cambian los atajos de tu sesión (apuntarían a target/debug)."));
        } else {
            status.set_text(tr("Los atajos se aplican al momento en Configuración → Teclado → Atajos → Personalizados."));
        }

        let first: gtk::Widget = buttons[0].clone().upcast();
        let buttons = Rc::new(buttons);
        let w = Rc::downgrade(self);
        let (bs, st) = (buttons.clone(), status.clone());
        reset.connect_clicked(move |_| {
            let Some(app) = w.upgrade() else { return };
            app.update_cfg(|c| c.shortcuts.clear());
            app.apply_shortcuts(&st);
            for (b, (_, flag, def)) in bs.iter().zip(crate::shortcuts::SHORTCUTS) {
                let _ = flag;
                b.set_label(&crate::shortcuts::pretty(def));
            }
        });

        // Captura de la combinación: la ventana de preferencias recibe la tecla.
        let w = Rc::downgrade(self);
        win.connect_key_press_event(move |_, ev| {
            let Some(app) = w.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let Some(i) = app.capturing.get() else {
                return glib::Propagation::Proceed;
            };
            let (_, flag, _) = crate::shortcuts::SHORTCUTS[i];
            let key = ev.keyval();
            let st = ev.state();
            let restore = |app: &App| {
                let cur = crate::shortcuts::binding_for(flag, &app.cfg.borrow().shortcuts);
                buttons[i].set_label(&crate::shortcuts::pretty(&cur));
            };
            let mods = gdk::ModifierType::CONTROL_MASK
                | gdk::ModifierType::MOD1_MASK
                | gdk::ModifierType::SUPER_MASK
                | gdk::ModifierType::MOD4_MASK;
            if key == gdk::keys::constants::Escape && !st.intersects(mods) {
                app.capturing.set(None);
                restore(&app);
                return glib::Propagation::Stop;
            }
            let name = key
                .to_lower()
                .name()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let Some(accel) = crate::shortcuts::accel_from(
                st.contains(gdk::ModifierType::CONTROL_MASK),
                st.contains(gdk::ModifierType::MOD1_MASK),
                st.contains(gdk::ModifierType::SHIFT_MASK),
                st.intersects(gdk::ModifierType::SUPER_MASK | gdk::ModifierType::MOD4_MASK),
                &name,
            ) else {
                return glib::Propagation::Stop; // solo un modificador o sin Ctrl/Alt/Super: seguir esperando
            };
            app.capturing.set(None);
            let overrides = app.cfg.borrow().shortcuts.clone();
            match crate::shortcuts::check(flag, &accel, &overrides) {
                Err(who) => {
                    status.set_text(&trf!(
                        "{} ya lo usa {}. Elige otra combinación.",
                        crate::shortcuts::pretty(&accel),
                        who
                    ));
                    restore(&app);
                }
                Ok(()) => {
                    app.update_cfg(|c| {
                        c.shortcuts.insert(flag.to_string(), accel.clone());
                    });
                    buttons[i].set_label(&crate::shortcuts::pretty(&accel));
                    app.apply_shortcuts(&status);
                }
            }
            glib::Propagation::Stop
        });
        (g, first)
    }

    /// Vuelve a registrar todos los atajos con los elegidos (idempotente) y lo informa en `status`.
    fn apply_shortcuts(&self, status: &gtk::Label) {
        let overrides = self.cfg.borrow().shortcuts.clone();
        let r = crate::shortcuts::current_exe()
            .ok_or_else(|| tr("sin ruta del binario").to_string())
            .and_then(|exe| crate::shortcuts::install(&exe, &overrides));
        status.set_text(&match r {
            Ok(p) if p.conflicts.is_empty() => tr("Atajos actualizados.").to_string(),
            Ok(p) => trf!(
                "Atajos actualizados, salvo: {}",
                p.conflicts
                    .iter()
                    .map(|(t, b, w)| trf!("{} ({}, lo usa {})", t, crate::shortcuts::pretty(b), w))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
            Err(e) => trf!("No se pudieron actualizar los atajos: {}", e),
        });
    }
}
