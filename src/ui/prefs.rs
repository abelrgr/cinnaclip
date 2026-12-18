//! Live configuration: hot reload of config.toml (3.2) and preferences window (3.1).
use super::*;

mod actions_page;
pub(super) use actions_page::ActionsPage;

impl App {
    /// Watches config.toml and applies the changes without restarting (including those made by the
    /// preferences window itself, which only writes the file).
    pub(super) fn watch_config(self: &Rc<Self>) {
        let file = gio::File::for_path(crate::config::path());
        let Ok(monitor) = file.monitor_file(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)
        else {
            crate::debug!("config: could not watch config.toml; changes need a restart");
            return;
        };
        let w = Rc::downgrade(self);
        monitor.connect_changed(move |_, _, _, event| {
            if event == gio::FileMonitorEvent::Deleted {
                return;
            }
            let Some(app) = w.upgrade() else { return };
            // Editors write in several steps: wait for it to settle.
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

    /// Reads config.toml again. If it has an error, the current configuration is kept.
    pub(super) fn reload_config(self: &Rc<Self>) {
        match Config::try_load() {
            Err(e) => crate::debug!("config: {e}; keeping the current configuration"),
            Ok(new) => {
                let old = self.cfg.replace(new);
                self.apply_config(&old);
            }
        }
    }

    /// Applies what isn't picked up on use (almost everything is read with `cfg.borrow()` on the
    /// spot).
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
                "tabs: {}",
                if tab_labels {
                    "with names"
                } else {
                    "icons only"
                }
            );
        }
        // The actions are shown in the preferences: when they change (there or in the file), the
        // list is rebuilt.
        if self.cfg.borrow().actions != old.actions {
            let page = self.prefs.borrow().as_ref().map(|p| p.actions.clone());
            if let Some(p) = page {
                self.fill_actions(&p);
            }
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
        crate::debug!("config: reloaded");
    }
}

// ---------------- Preferences window (3.1) and editable shortcuts (3.3) ----------------

/// Unicode Emoji versions that can be chosen (Mint 22's font goes up to 15.1).
const EMOJI_VERSIONS: [f32; 8] = [12.0, 12.1, 13.0, 13.1, 14.0, 15.0, 15.1, 16.0];

/// Row after the last occupied one of the Grid.
fn next_row(g: &gtk::Grid) -> i32 {
    g.children()
        .iter()
        .map(|c| g.cell_top_attach(c) + g.cell_height(c))
        .max()
        .unwrap_or(0)
}

/// Card of options: a Grid without spacing where `row` and `block` add rows.
fn card() -> gtk::Grid {
    let g = gtk::Grid::new();
    g.style_context().add_class("card");
    g.set_hexpand(true);
    g
}

/// Adds `w` as a full-width row, with a divider line if `sep` (and it isn't the first one).
fn cell(g: &gtk::Grid, w: &impl IsA<gtk::Widget>, sep: bool) {
    let r = next_row(g);
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    b.set_hexpand(true);
    b.style_context().add_class("set-row");
    if sep && r > 0 {
        b.style_context().add_class("sep");
    }
    b.pack_start(w, true, true, 0);
    g.attach(&b, 0, r, 1, 1);
}

/// Title of an option and, below it, its help (optional).
fn heading(label: &str, help: Option<&str>) -> gtk::Box {
    let vb = gtk::Box::new(gtk::Orientation::Vertical, 2);
    vb.set_valign(gtk::Align::Center);
    let l = gtk::Label::new(Some(label));
    l.set_xalign(0.0);
    vb.pack_start(&l, false, false, 0);
    if let Some(h) = help {
        let h = gtk::Label::new(Some(h));
        h.set_xalign(0.0);
        h.set_line_wrap(true);
        h.set_max_width_chars(48);
        h.style_context().add_class("status");
        vb.pack_start(&h, false, false, 0);
    }
    vb
}

/// A row: label (and help below, optional) on the left and the control on the right. Without a
/// label, the control goes with the previous row (it has no divider line).
fn row(g: &gtk::Grid, label: &str, help: Option<&str>, w: &impl IsA<gtk::Widget>) {
    let hb = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    hb.pack_start(&heading(label, help), true, true, 0);
    w.set_valign(gtk::Align::Center);
    hb.pack_end(w, false, false, 0);
    cell(g, &hb, !label.is_empty());
}

/// A full-width row (for lists): title and help on top, the control below.
fn block(g: &gtk::Grid, label: &str, help: &str, w: &impl IsA<gtk::Widget>) {
    let vb = gtk::Box::new(gtk::Orientation::Vertical, 6);
    vb.pack_start(&heading(label, Some(help)), false, false, 0);
    vb.pack_start(w, true, true, 0);
    cell(g, &vb, true);
}

/// Preferences pages: (id, theme icon).
const NAV_ICONS: [(&str, &str); 8] = [
    ("general", "preferences-system-symbolic"),
    ("clipboard", "edit-paste-symbolic"),
    ("emoji", "face-smile-symbolic"),
    ("pasting", "insert-text-symbolic"),
    ("shortcuts", "input-keyboard-symbolic"),
    ("actions", "system-run-symbolic"),
    ("advanced", "applications-utilities-symbolic"),
    ("about", "help-about-symbolic"),
];

/// Side list with icon and name, linked both ways with the pages of the Stack.
fn sidebar(stack: &gtk::Stack) -> gtk::ListBox {
    let nav = gtk::ListBox::new();
    nav.set_selection_mode(gtk::SelectionMode::Browse);
    nav.style_context().add_class("prefs-nav");
    nav.set_size_request(184, -1);
    for (name, icon) in NAV_ICONS {
        let Some(child) = stack.child_by_name(name) else {
            continue;
        };
        let title = stack.child_title(&child).unwrap_or_default();
        let hb = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let img = gtk::Image::from_icon_name(Some(icon), gtk::IconSize::Menu);
        hb.pack_start(&img, false, false, 0);
        hb.pack_start(&gtk::Label::new(Some(&title)), false, false, 0);
        let row = gtk::ListBoxRow::new();
        row.set_widget_name(name);
        row.add(&hb);
        nav.add(&row);
    }
    let s = stack.clone();
    nav.connect_row_selected(move |_, row| {
        if let Some(r) = row {
            s.set_visible_child_name(&r.widget_name());
        }
    });
    let select = {
        let nav = nav.downgrade();
        move |s: &gtk::Stack| {
            let Some(nav) = nav.upgrade() else { return };
            let name = s.visible_child_name();
            let row = nav
                .children()
                .into_iter()
                .find(|r| Some(r.widget_name()) == name)
                .and_then(|r| r.downcast::<gtk::ListBoxRow>().ok());
            nav.select_row(row.as_ref());
        }
    };
    select(stack);
    stack.connect_visible_child_notify(select);
    nav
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

/// Multi-line text box for lists (one entry per line).
fn list_editor(items: &[String]) -> (gtk::ScrolledWindow, gtk::TextBuffer) {
    let tv = gtk::TextView::new();
    tv.set_monospace(true);
    tv.set_left_margin(6);
    tv.set_top_margin(4);
    let buf = tv.buffer().expect("TextView without a buffer");
    buf.set_text(&items.join("\n"));
    let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    sw.set_shadow_type(gtk::ShadowType::In);
    sw.set_min_content_height(110);
    sw.add(&tv);
    (sw, buf)
}

/// Links of the author (from https://abelgalloruiz.me/): (text, address).
const AUTHOR_LINKS: [(&str, &str); 4] = [
    ("abelgalloruiz.me", "https://abelgalloruiz.me/"),
    ("GitHub", "https://github.com/abelrgr"),
    ("LinkedIn", "https://www.linkedin.com/in/abel-gallo-ruiz/"),
    ("abelgalloruiz@gmail.com", "mailto:abelgalloruiz@gmail.com"),
];

/// "About" page: the app, its license and its author. Also returns the first link.
fn about_page() -> (gtk::Grid, gtk::Widget) {
    let g = gtk::Grid::new();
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
    label(&trf!("Version {}", env!("CARGO_PKG_VERSION")), true);
    label(
        tr(
            "Clipboard history, emoji and character map for Linux Mint / Cinnamon and other X11 desktops.",
        ),
        false,
    );
    label(tr("Free software, under the MIT license."), true);

    let line = gtk::Separator::new(gtk::Orientation::Horizontal);
    line.set_margin_top(8);
    line.set_margin_bottom(8);
    vb.pack_start(&line, false, false, 0);

    label(tr("Created by"), true);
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
    /// Changes the configuration, saves it (config.toml) and applies whatever is needed.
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

    /// Opens (or brings to the front) the preferences window. With `page` ("general", "clipboard",
    /// "emoji", "pasting", "shortcuts", "actions", "advanced", "about") it opens on that page with
    /// the focus on its first control.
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
        // The Spanish page names of earlier versions still work.
        let page = page.map(|p| match p {
            "portapapeles" => "clipboard",
            "pegado" => "pasting",
            "atajos" => "shortcuts",
            "acciones" => "actions",
            "avanzado" => "advanced",
            "acerca" => "about",
            p => p,
        });
        if let Some(name) = page
            && let Some(child) = p.stack.child_by_name(name)
        {
            p.stack.set_visible_child(&child);
            crate::debug!("preferences: page {name}");
            // The first control of each page is remembered when building it: a page that was never
            // shown has no positions yet and `child_focus` would choose any of them.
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
        win.set_title(&trf!("{} Preferences", crate::APP_NAME));
        win.set_icon_name(Some(icons::app()));
        win.set_default_size(820, 620);
        win.style_context().add_class("cinnaclip-prefs");
        win.set_position(gtk::WindowPosition::Center);
        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::None);
        let first: RefCell<HashMap<String, gtk::Widget>> = RefCell::new(HashMap::new());
        // Adds a page with its cards, (title or "", card), and remembers its first control `f` (for
        // --preferences PAGE).
        let add = |cards: &[(&str, &gtk::Grid)], name: &str, title: &str, f: &gtk::Widget| {
            let vb = gtk::Box::new(gtk::Orientation::Vertical, 8);
            vb.set_margin_start(26);
            vb.set_margin_end(26);
            vb.set_margin_top(20);
            vb.set_margin_bottom(24);
            if name != "about" {
                let h = gtk::Label::new(Some(title));
                h.set_xalign(0.0);
                h.style_context().add_class("page-title");
                vb.pack_start(&h, false, false, 0);
            }
            for (group, g) in cards {
                if !group.is_empty() {
                    let h = gtk::Label::new(None);
                    h.set_markup(&format!("<b>{group}</b>"));
                    h.set_xalign(0.0);
                    h.set_margin_top(10);
                    vb.pack_start(&h, false, false, 0);
                }
                vb.pack_start(*g, false, false, 0);
            }
            let sw = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
            sw.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
            sw.add(&vb);
            stack.add_titled(&sw, name, title);
            first.borrow_mut().insert(name.to_string(), f.clone());
        };

        // ---- General ----
        let (g, system) = (card(), card());
        let open_at = gtk::ComboBoxText::new();
        open_at.append(Some("pointer"), tr("Next to the pointer"));
        open_at.append(Some("center"), tr("Centered on the monitor"));
        open_at.append(Some("caret"), tr("Next to the text cursor"));
        open_at.set_active_id(Some(&cfg.open_at));
        open_at.connect_changed(weak!(self, app, |c| {
            let v = c.active_id().map(|s| s.to_string()).unwrap_or_default();
            app.update_cfg(|cfg| cfg.open_at = v);
        }));
        row(
            &g,
            tr("Where to open the window"),
            Some(tr(
                "“Text cursor” works in apps that expose accessibility (GTK: xed, Nemo, \
                 terminal…); elsewhere the pointer is used.",
            )),
            &open_at,
        );
        let width = spin(320.0, 1600.0, 10.0, cfg.width as f64);
        width.connect_value_changed(weak!(self, app, |s| {
            let v = s.value() as i32;
            app.update_cfg(|c| c.width = v);
        }));
        row(&g, tr("Window width"), None, &width);
        let height = spin(300.0, 1600.0, 10.0, cfg.height as f64);
        height.connect_value_changed(weak!(self, app, |s| {
            let v = s.value() as i32;
            app.update_cfg(|c| c.height = v);
        }));
        row(&g, tr("Window height"), None, &height);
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
            &system,
            tr("Panel icon"),
            Some(tr(
                "Click: history. Menu: emoji, characters, incognito, clear and preferences.",
            )),
            &tray,
        );
        row(
            &g,
            tr("Hide when focus is lost"),
            Some(tr("Clicking another window closes CinnaClip.")),
            &hide,
        );
        let tab_labels = switch(cfg.show_tab_labels);
        tab_labels.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.show_tab_labels = v);
        }));
        row(
            &g,
            tr("Tab names"),
            Some(tr(
                "“Clipboard”, “Emoji” and “Characters” next to their icon. Off: icon only.",
            )),
            &tab_labels,
        );
        let lang = gtk::ComboBoxText::new();
        lang.append(Some("auto"), tr("System language"));
        lang.append(Some("es"), "Español");
        lang.append(Some("en"), "English");
        lang.set_active_id(Some(&cfg.language));
        let restart = gtk::Button::with_label(tr("Restart CinnaClip"));
        restart.set_sensitive(crate::i18n::resolve(&cfg.language) != crate::i18n::current());
        let rb = restart.clone();
        lang.connect_changed(weak!(self, app, |c| {
            let v = c.active_id().map(|s| s.to_string()).unwrap_or_default();
            rb.set_sensitive(crate::i18n::resolve(&v) != crate::i18n::current());
            app.update_cfg(|cfg| cfg.language = v);
        }));
        row(
            &system,
            tr("Language"),
            Some(tr("Applied when CinnaClip restarts.")),
            &lang,
        );
        restart.connect_clicked(weak!(self, app, |_| app.restart(true)));
        row(&system, "", None, &restart);
        add(
            &[(tr("Window"), &g), (tr("System"), &system)],
            "general",
            tr("General"),
            open_at.upcast_ref(),
        );

        // ---- Clipboard ----
        let (g, copying, privacy) = (card(), card(), card());
        let max = spin(10.0, 5000.0, 10.0, cfg.max_history as f64);
        max.connect_value_changed(weak!(self, app, |s| {
            let v = s.value() as u32;
            app.update_cfg(|c| c.max_history = v);
        }));
        row(
            &g,
            tr("Items in the history"),
            Some(tr(
                "Pinned and tagged items don't count and are never deleted.",
            )),
            &max,
        );
        let search = gtk::ComboBoxText::new();
        search.append(Some("fuzzy"), tr("By letters"));
        search.append(Some("words"), tr("By words"));
        search.set_active_id(Some(&cfg.search_mode));
        search.connect_changed(weak!(self, app, |c| {
            let v = c.active_id().map(|s| s.to_string()).unwrap_or_default();
            app.update_cfg(|cfg| cfg.search_mode = v);
        }));
        row(
            &g,
            tr("Search"),
            Some(tr(
                "By letters: the letters in order are enough (“glphus” finds “glyphous”). By \
                 words: each word has to appear as written, in any order. Either way, case and \
                 accents don't matter.",
            )),
            &search,
        );
        let keep = switch(cfg.keep_clipboard);
        keep.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.keep_clipboard = v);
        }));
        row(
            &copying,
            tr("Keep copied content when the app closes"),
            Some(tr(
                "If you close the app you copied from, what you copied can still be pasted.",
            )),
            &keep,
        );
        let sounds = switch(cfg.sounds);
        let canberra = glib::find_program_in_path("canberra-gtk-play").is_some();
        sounds.set_sensitive(canberra);
        sounds.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.sounds = v);
            app.play_sound("message", tr("CinnaClip: sound on"));
        }));
        row(
            &copying,
            tr("Sound when copying"),
            Some(if canberra {
                tr("A soft sound when something new is saved, from the system sound theme.")
            } else {
                tr("Needs canberra-gtk-play (package gnome-session-canberra).")
            }),
            &sounds,
        );
        let formatting = switch(cfg.keep_formatting);
        formatting.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.keep_formatting = v);
        }));
        row(
            &copying,
            tr("Keep text formatting"),
            Some(tr(
                "Bold, links, tables… Shift+Enter pastes without formatting.",
            )),
            &formatting,
        );
        let imgs = switch(cfg.save_images);
        imgs.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.save_images = v);
        }));
        row(&copying, tr("Save images"), None, &imgs);
        let secrets = switch(cfg.ignore_secrets);
        secrets.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.ignore_secrets = v);
        }));
        row(
            &privacy,
            tr("Don't save passwords"),
            Some(tr("What KeePassXC and other managers mark as secret.")),
            &secrets,
        );
        let kb = spin(1.0, 100_000.0, 100.0, (cfg.max_text_bytes / 1000) as f64);
        kb.connect_value_changed(weak!(self, app, |s| {
            let v = s.value() as usize * 1000;
            app.update_cfg(|c| c.max_text_bytes = v);
        }));
        row(
            &copying,
            tr("Maximum text size (KB)"),
            Some(tr("Larger texts are not saved.")),
            &kb,
        );
        let (excl, excl_buf) = list_editor(&cfg.excluded_apps);
        excl_buf.connect_changed(weak!(self, app, |b| {
            let v = crate::config::parse_list(&buffer_text(b));
            app.update_cfg(|c| c.excluded_apps = v);
        }));
        block(
            &privacy,
            tr("Don't save what is copied from these apps"),
            tr(
                "One per line: its window class name (e.g. keepassxc, bitwarden). To see a \
                 window's class, run “xprop WM_CLASS” and click on it.",
            ),
            &excl,
        );
        add(
            &[
                (tr("History"), &g),
                (tr("When copying"), &copying),
                (tr("Privacy"), &privacy),
            ],
            "clipboard",
            tr("Clipboard"),
            max.upcast_ref(),
        );

        // ---- Emoji ----
        let g = card();
        let tone = gtk::ComboBoxText::new();
        for (i, t) in emoji::TONES.iter().enumerate() {
            tone.append(Some(&i.to_string()), t);
        }
        tone.set_active_id(Some(&cfg.skin_tone.to_string()));
        tone.connect_changed(weak!(self, app, |c| {
            let v = c.active_id().and_then(|s| s.parse().ok()).unwrap_or(0);
            app.update_cfg(|cfg| cfg.skin_tone = v);
        }));
        row(&g, tr("Skin tone"), None, &tone);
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
            tr("Highest emoji version"),
            Some(tr(
                "Hides the emoji your font can't draw yet (Linux Mint 22 goes up to 15.1).",
            )),
            &ver,
        );
        add(&[("", &g)], "emoji", tr("Emoji"), tone.upcast_ref());

        // ---- Pasting ----
        let g = card();
        let auto = switch(cfg.auto_paste);
        auto.connect_active_notify(weak!(self, app, |s| {
            let v = s.is_active();
            app.update_cfg(|c| c.auto_paste = v);
        }));
        row(
            &g,
            tr("Paste automatically"),
            Some(tr(
                "When you choose an item, paste it into the previous window.",
            )),
            &auto,
        );
        let delay = spin(0.0, 2000.0, 10.0, cfg.paste_delay_ms as f64);
        delay.connect_value_changed(weak!(self, app, |s| {
            let v = s.value() as u64;
            app.update_cfg(|c| c.paste_delay_ms = v);
        }));
        row(
            &g,
            tr("Delay before pasting (ms)"),
            Some(tr("Raise it if some app doesn't receive the paste.")),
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
            tr("Key combination to paste in terminals"),
            Some(tr(
                "The one your terminal uses. With Shift+Insert, CinnaClip also fills the primary \
                 selection (the middle-click one), which is what xterm or kitty paste.",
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
            tr("Terminals"),
            tr("These apps get the combination above to paste. One window class per line."),
            &terms,
        );
        add(&[("", &g)], "pasting", tr("Pasting"), auto.upcast_ref());

        // ---- Shortcuts (3.3) ----
        let (g, f) = self.shortcuts_page(&win);
        add(&[("", &g)], "shortcuts", tr("Shortcuts"), &f);

        // ---- Actions (Phase 5): editable list ----
        let (g, f, actions) = self.actions_page();
        add(&[("", &g)], "actions", tr("Actions"), &f);

        // ---- Advanced ----
        let g = card();
        let path = crate::config::path();
        let open = gtk::Button::with_label(tr("Open config.toml"));
        open.connect_clicked(weak!(self, app, |_| app.open_config()));
        row(
            &g,
            tr("Configuration file"),
            Some(&path.to_string_lossy()),
            &open,
        );
        let reset = gtk::Button::with_label(tr("Reset…"));
        reset.connect_clicked(weak!(self, app, |b| {
            // Two steps, no modal dialogs.
            let confirm = tr("Sure? Click again");
            if b.label().is_some_and(|l| l == confirm) {
                let shortcuts = app.cfg.borrow().shortcuts.clone();
                app.update_cfg(|c| {
                    *c = Config {
                        shortcuts,
                        ..Config::default()
                    }
                });
                b.set_label(tr("Reset: close and reopen this window"));
            } else {
                b.set_label(confirm);
            }
        }));
        row(
            &g,
            tr("Defaults"),
            Some(tr(
                "Puts every option back to its initial value (the history and shortcuts are not \
                 touched).",
            )),
            &reset,
        );
        add(&[("", &g)], "advanced", tr("Advanced"), open.upcast_ref());

        let (g, f) = about_page();
        add(&[("", &g)], "about", tr("About"), &f);

        let hb = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        hb.pack_start(&sidebar(&stack), false, false, 0);
        let line = gtk::Separator::new(gtk::Orientation::Vertical);
        hb.pack_start(&line, false, false, 0);
        hb.pack_start(&stack, true, true, 0);
        win.add(&hb);

        let w = Rc::downgrade(self);
        win.connect_delete_event(move |_, _| {
            if let Some(app) = w.upgrade() {
                app.capturing.set(None);
                *app.prefs.borrow_mut() = None;
            }
            glib::Propagation::Proceed // it is destroyed; next time it is built again
        });
        Prefs {
            window: win,
            stack,
            first: first.into_inner(),
            actions,
        }
    }

    /// Global shortcuts page: one button per shortcut that, when pressed, waits for the new
    /// combination.
    fn shortcuts_page(self: &Rc<Self>, win: &gtk::Window) -> (gtk::Grid, gtk::Widget) {
        let g = card();
        let status = gtk::Label::new(None);
        status.set_xalign(0.0);
        status.set_line_wrap(true);
        let editable = crate::shortcuts::editable();
        let mut buttons = Vec::new();
        for (i, (title, flag, _)) in crate::shortcuts::SHORTCUTS.iter().enumerate() {
            let current = crate::shortcuts::binding_for(flag, &self.cfg.borrow().shortcuts);
            let b = gtk::Button::with_label(&crate::shortcuts::pretty(&current));
            b.set_sensitive(editable);
            b.set_widget_name(&format!("shortcut-{}", flag.trim_start_matches('-')));
            b.connect_clicked(weak!(self, app, |b| {
                app.capturing.set(Some(i));
                b.set_label(tr("Press the combination… (Esc cancels)"));
            }));
            let name = tr(title).trim_start_matches("CinnaClip: ");
            let mut chars = name.chars();
            let name: String = chars
                .next()
                .map(|c| c.to_uppercase().chain(chars).collect())
                .unwrap_or_default();
            row(&g, &name, None, &b);
            buttons.push(b);
        }
        let reset = gtk::Button::with_label(tr("Back to the default shortcuts"));
        reset.set_sensitive(editable);
        row(&g, "", None, &reset);
        cell(&g, &status, true);
        if !crate::shortcuts::editable() {
            status.set_text(tr(
                "The development build doesn't change your session's shortcuts (they would point \
                 to target/debug).",
            ));
        } else if !crate::shortcuts::available() {
            status.set_text(tr(
                "Shortcuts apply right away, and work while CinnaClip is running.",
            ));
        } else {
            status.set_text(tr(
                "Shortcuts apply right away in Settings → Keyboard → Shortcuts → Custom Shortcuts.",
            ));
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

        // Capturing the combination: the preferences window receives the key.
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
                return glib::Propagation::Stop; // modifier only, or no Ctrl/Alt/Super: keep waiting
            };
            app.capturing.set(None);
            let overrides = app.cfg.borrow().shortcuts.clone();
            match crate::shortcuts::check(flag, &accel, &overrides) {
                Err(who) => {
                    status.set_text(&trf!(
                        "{} is already used by {}. Choose another combination.",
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

    /// Registers all the shortcuts again with the chosen ones (idempotent) and reports it in
    /// `status`.
    fn apply_shortcuts(self: &Rc<Self>, status: &gtk::Label) {
        if !crate::shortcuts::available() {
            status.set_text(&match self.start_grabs() {
                Ok(taken) if taken.is_empty() => tr("Shortcuts updated.").to_string(),
                Ok(taken) => trf!(
                    "Shortcuts updated, except: {}",
                    taken
                        .iter()
                        .map(|(t, b)| {
                            let key = crate::shortcuts::pretty(b);
                            trf!("{} ({}, used by {})", t, key, tr("another program"))
                        })
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
                Err(e) => trf!("Could not update the shortcuts: {}", e),
            });
            return;
        }
        let overrides = self.cfg.borrow().shortcuts.clone();
        let r = crate::shortcuts::current_exe()
            .ok_or_else(|| tr("no path to the binary").to_string())
            .and_then(|exe| crate::shortcuts::install(&exe, &overrides));
        status.set_text(&match r {
            Ok(p) if p.conflicts.is_empty() => tr("Shortcuts updated.").to_string(),
            Ok(p) => trf!(
                "Shortcuts updated, except: {}",
                p.conflicts
                    .iter()
                    .map(|(t, b, w)| trf!("{} ({}, used by {})", t, crate::shortcuts::pretty(b), w))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
            Err(e) => trf!("Could not update the shortcuts: {}", e),
        });
    }
}
