//! Ventana emergente: historial del portapapeles, selector de emoji y mapa de caracteres.
use crate::chars;
use crate::clip;
use crate::config::Config;
use crate::db::{Db, Filter, Item, KIND_CYCLE, Kind};
use crate::emoji::{self, Emoji};
use crate::x11;
use gtk::prelude::*;
use gtk::{gdk, gdk_pixbuf::Pixbuf, gio, glib, pango};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Clipboard = 0,
    Emoji = 1,
    Chars = 2,
}

impl Mode {
    pub fn from_index(i: usize) -> Mode {
        match i % 3 {
            1 => Mode::Emoji,
            2 => Mode::Chars,
            _ => Mode::Clipboard,
        }
    }
    fn page(self) -> &'static str {
        match self {
            Mode::Clipboard => "clip",
            Mode::Emoji => "emoji",
            Mode::Chars => "chars",
        }
    }
}

pub const TAG_COLORS: [(&str, &str); 9] = [
    ("Rojo", "#e01b24"),
    ("Naranja", "#ff7800"),
    ("Amarillo", "#f6d32d"),
    ("Verde", "#33d17a"),
    ("Azul", "#3584e4"),
    ("Morado", "#9141ac"),
    ("Rosa", "#e66ba3"),
    ("Marrón", "#986a44"),
    ("Gris", "#9a9996"),
];

const CLIP_HINT: &str =
    "Enter copiar · Ctrl+Enter acción · Ctrl+S fijar · Ctrl+` etiqueta · Supr borrar";

pub struct App {
    pub gtk_app: gtk::Application,
    pub db: Db,
    pub cfg: RefCell<Config>,
    pub incognito: Cell<bool>,
    pub ignore_next: RefCell<Option<String>>,
    pub window: gtk::Window,
    mode: Cell<Mode>,
    shown_at: Cell<Instant>,
    alt_alone: Cell<bool>,
    syncing: Cell<bool>,
    tabs: Vec<gtk::RadioButton>,
    stack: gtk::Stack,
    search: gtk::SearchEntry,
    incog_btn: gtk::ToggleButton,
    menu_btn: gtk::MenuButton,
    // Portapapeles
    list: gtk::ListBox,
    list_scroll: gtk::ScrolledWindow,
    items: RefCell<Vec<Item>>,
    filter_kind: Cell<usize>,
    filter_tag: Cell<Option<u8>>,
    pinned_only: Cell<bool>,
    clip_status: gtk::Label,
    thumbs: RefCell<HashMap<i64, Pixbuf>>,
    // Emoji
    emoji_flow: gtk::FlowBox,
    emoji_scroll: gtk::ScrolledWindow,
    emoji_cats: Vec<gtk::RadioButton>,
    emoji_group: Cell<i32>,
    tone_btn: gtk::Button,
    emoji_shown: RefCell<Vec<&'static Emoji>>,
    emoji_info: gtk::Label,
    // Caracteres
    char_flow: gtk::FlowBox,
    char_scroll: gtk::ScrolledWindow,
    char_combo: gtk::ComboBoxText,
    char_shown: RefCell<Vec<char>>,
    char_info: gtk::Label,
}

/// Clona una referencia débil a la App dentro de un closure de señal.
macro_rules! weak {
    ($app:expr, $name:ident, |$($arg:pat_param),*| $body:expr) => {{
        let w = Rc::downgrade($app);
        move |$($arg),*| {
            if let Some($name) = w.upgrade() {
                #[allow(unused_variables)]
                let $name = &$name;
                $body
            }
        }
    }};
}

const CSS: &str = r#"
.canela-window { border: 1px solid alpha(@theme_fg_color, 0.18); }
.clip-row { border-left: 4px solid transparent; }
.tag-0 { border-left-color: #e01b24; }
.tag-1 { border-left-color: #ff7800; }
.tag-2 { border-left-color: #f6d32d; }
.tag-3 { border-left-color: #33d17a; }
.tag-4 { border-left-color: #3584e4; }
.tag-5 { border-left-color: #9141ac; }
.tag-6 { border-left-color: #e66ba3; }
.tag-7 { border-left-color: #986a44; }
.tag-8 { border-left-color: #9a9996; }
.idx { font-family: monospace; opacity: 0.55; }
.mono { font-family: monospace; }
.glyph { font-size: 22px; }
.cat-btn { padding: 2px 4px; min-width: 0; }
.status { font-size: 10px; opacity: 0.75; }
.incog:checked { background: #c01c28; color: white; }
"#;

fn scrolled<W: IsA<gtk::Widget>>(child: &W) -> gtk::ScrolledWindow {
    let s = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    s.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    s.set_vexpand(true);
    s.add(child);
    s
}

fn new_flow() -> gtk::FlowBox {
    let f = gtk::FlowBox::new();
    f.set_valign(gtk::Align::Start);
    f.set_homogeneous(true);
    f.set_max_children_per_line(12);
    f.set_min_children_per_line(6);
    f.set_selection_mode(gtk::SelectionMode::Single);
    f.set_activate_on_single_click(true);
    f.set_row_spacing(2);
    f.set_column_spacing(2);
    f.set_margin_start(6);
    f.set_margin_end(6);
    f
}

fn status_label() -> gtk::Label {
    let l = gtk::Label::new(None);
    l.set_xalign(0.0);
    l.set_ellipsize(pango::EllipsizeMode::End);
    l.set_margin_start(10);
    l.set_margin_end(10);
    l.set_margin_top(4);
    l.set_margin_bottom(6);
    l.style_context().add_class("status");
    l
}

fn ago(ms: i64) -> String {
    let s = (crate::db::now_ms() - ms) / 1000;
    match s {
        i64::MIN..=44 => "ahora".into(),
        45..=3599 => format!("hace {} min", (s + 30) / 60),
        3600..=86_399 => format!("hace {} h", s / 3600),
        _ => format!("hace {} d", s / 86_400),
    }
}

fn file_name(uri: &str) -> String {
    let f = gio::File::for_uri(uri);
    f.basename()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| uri.to_string())
}

fn preview(item: &Item) -> String {
    match item.kind {
        Kind::File => {
            let names: Vec<String> = item.content.lines().map(file_name).collect();
            if names.len() > 1 {
                format!("{} archivos: {}", names.len(), names.join(", "))
            } else {
                names.join("")
            }
        }
        _ => {
            let t: String = item.content.trim().chars().take(400).collect();
            t.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" ↵ ")
        }
    }
}

impl App {
    pub fn new(gtk_app: &gtk::Application) -> Rc<App> {
        let cfg = Config::load();
        let db = Db::open().expect("no se pudo abrir la base de datos");

        let provider = gtk::CssProvider::new();
        let _ = provider.load_from_data(CSS.as_bytes());
        if let Some(screen) = gdk::Screen::default() {
            gtk::StyleContext::add_provider_for_screen(
                &screen,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        // ---------- Ventana ----------
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_application(Some(gtk_app));
        window.set_title(crate::APP_NAME);
        window.set_icon_name(Some("edit-paste"));
        window.set_decorated(false);
        window.set_skip_taskbar_hint(true);
        window.set_skip_pager_hint(true);
        window.set_keep_above(true);
        window.set_default_size(cfg.width, cfg.height);
        window.style_context().add_class("canela-window");
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        window.add(&root);

        // ---------- Cabecera ----------
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        header.set_margin_start(8);
        header.set_margin_end(8);
        header.set_margin_top(8);
        let tabs_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        tabs_box.style_context().add_class("linked");
        let t0 = gtk::RadioButton::with_label("📋 Portapapeles");
        let t1 = gtk::RadioButton::with_label_from_widget(&t0, "😀 Emoji");
        let t2 = gtk::RadioButton::with_label_from_widget(&t0, "Ω Caracteres");
        let tabs = vec![t0, t1, t2];
        for t in &tabs {
            t.set_mode(false);
            tabs_box.pack_start(t, false, false, 0);
        }
        header.pack_start(&tabs_box, false, false, 0);
        let menu_btn = gtk::MenuButton::new();
        menu_btn.set_image(Some(&gtk::Image::from_icon_name(
            Some("open-menu-symbolic"),
            gtk::IconSize::Button,
        )));
        menu_btn.set_tooltip_text(Some("Menú"));
        header.pack_end(&menu_btn, false, false, 0);
        let incog_btn = gtk::ToggleButton::with_label("🕶");
        incog_btn.style_context().add_class("incog");
        incog_btn.set_tooltip_text(Some(
            "Modo incógnito: no guardar lo que se copie (Super+Ctrl+Shift+V)",
        ));
        header.pack_end(&incog_btn, false, false, 0);
        root.pack_start(&header, false, false, 0);

        let search = gtk::SearchEntry::new();
        search.set_margin_start(8);
        search.set_margin_end(8);
        search.set_margin_top(8);
        search.set_margin_bottom(6);
        root.pack_start(&search, false, false, 0);

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::None);
        root.pack_start(&stack, true, true, 0);

        // ---------- Página: portapapeles ----------
        let clip_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::Single);
        list.set_activate_on_single_click(true);
        let empty = gtk::Label::new(Some(
            "Nada por aquí todavía.\nCopia algo y aparecerá en esta lista.",
        ));
        empty.set_justify(gtk::Justification::Center);
        empty.style_context().add_class("dim-label");
        empty.show();
        list.set_placeholder(Some(&empty));
        let list_scroll = scrolled(&list);
        list.set_adjustment(Some(&list_scroll.vadjustment()));
        let clip_status = status_label();
        clip_page.pack_start(&list_scroll, true, true, 0);
        clip_page.pack_start(&clip_status, false, false, 0);
        stack.add_named(&clip_page, Mode::Clipboard.page());

        // ---------- Página: emoji ----------
        let emoji_page = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let cats_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        cats_row.set_margin_start(8);
        cats_row.set_margin_end(8);
        let cats_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        cats_box.style_context().add_class("linked");
        let recent = gtk::RadioButton::with_label("🕘");
        recent.set_tooltip_text(Some("Recientes"));
        let mut emoji_cats = vec![recent.clone()];
        for (_, icon, name) in emoji::GROUPS {
            let b = gtk::RadioButton::with_label_from_widget(&recent, icon);
            b.set_tooltip_text(Some(name));
            emoji_cats.push(b);
        }
        for b in &emoji_cats {
            b.set_mode(false);
            b.style_context().add_class("cat-btn");
            cats_box.pack_start(b, false, false, 0);
        }
        cats_row.pack_start(&cats_box, false, false, 0);
        let tone_btn = gtk::Button::with_label(emoji::TONES[(cfg.skin_tone as usize).min(5)]);
        tone_btn.set_tooltip_text(Some("Tono de piel"));
        cats_row.pack_end(&tone_btn, false, false, 0);
        emoji_page.pack_start(&cats_row, false, false, 0);
        let emoji_flow = new_flow();
        let emoji_scroll = scrolled(&emoji_flow);
        emoji_flow.set_vadjustment(&emoji_scroll.vadjustment());
        let emoji_info = status_label();
        emoji_page.pack_start(&emoji_scroll, true, true, 0);
        emoji_page.pack_start(&emoji_info, false, false, 0);
        stack.add_named(&emoji_page, Mode::Emoji.page());

        // ---------- Página: caracteres ----------
        let char_page = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let char_combo = gtk::ComboBoxText::new();
        char_combo.append_text("🕘 Recientes");
        for (name, start, _) in chars::BLOCKS {
            char_combo.append_text(&format!("{name}  ·  U+{start:04X}"));
        }
        char_combo.set_active(Some(2));
        char_combo.set_margin_start(8);
        char_combo.set_margin_end(8);
        char_page.pack_start(&char_combo, false, false, 0);
        let char_flow = new_flow();
        let char_scroll = scrolled(&char_flow);
        char_flow.set_vadjustment(&char_scroll.vadjustment());
        let char_info = status_label();
        char_info.set_selectable(false);
        char_page.pack_start(&char_scroll, true, true, 0);
        char_page.pack_start(&char_info, false, false, 0);
        stack.add_named(&char_page, Mode::Chars.page());

        root.show_all();

        let app = Rc::new(App {
            gtk_app: gtk_app.clone(),
            db,
            cfg: RefCell::new(cfg),
            incognito: Cell::new(false),
            ignore_next: RefCell::new(None),
            window,
            mode: Cell::new(Mode::Clipboard),
            shown_at: Cell::new(Instant::now()),
            alt_alone: Cell::new(false),
            syncing: Cell::new(false),
            tabs,
            stack,
            search,
            incog_btn,
            menu_btn,
            list,
            list_scroll,
            items: RefCell::new(vec![]),
            filter_kind: Cell::new(0),
            filter_tag: Cell::new(None),
            pinned_only: Cell::new(false),
            clip_status,
            thumbs: RefCell::new(HashMap::new()),
            emoji_flow,
            emoji_scroll,
            emoji_cats,
            emoji_group: Cell::new(-1),
            tone_btn,
            emoji_shown: RefCell::new(vec![]),
            emoji_info,
            char_flow,
            char_scroll,
            char_combo,
            char_shown: RefCell::new(vec![]),
            char_info,
        });
        app.build_menu();
        app.connect_signals();
        app.window.realize();
        app
    }

    fn build_menu(self: &Rc<Self>) {
        let pop = gtk::Popover::new(Some(&self.menu_btn));
        let vb = gtk::Box::new(gtk::Orientation::Vertical, 2);
        vb.set_margin_start(6);
        vb.set_margin_end(6);
        vb.set_margin_top(6);
        vb.set_margin_bottom(6);
        let add = |label: &str| {
            let b = gtk::Button::with_label(label);
            b.set_relief(gtk::ReliefStyle::None);
            if let Some(l) = b.child().and_then(|c| c.downcast::<gtk::Label>().ok()) {
                l.set_xalign(0.0);
            }
            vb.pack_start(&b, false, false, 0);
            b
        };
        let clear = add("Limpiar historial (conserva fijados y etiquetados)");
        let clear_all = add("Borrar TODO el historial…");
        let config = add("Abrir configuración");
        let quit = add(&format!("Salir de {}", crate::APP_NAME));
        vb.show_all();
        pop.add(&vb);
        self.menu_btn.set_popover(Some(&pop));

        clear.connect_clicked(weak!(self, app, |_| {
            app.db.clear(false);
            app.refresh_clipboard();
            app.menu_btn.popover().map(|p| p.popdown());
        }));
        clear_all.connect_clicked(weak!(self, app, |b| {
            // Dos pasos, sin diálogos (un diálogo haría perder el foco y cerrar la ventana).
            if b.label().map(|l| l.starts_with("¿")).unwrap_or(false) {
                app.db.clear(true);
                app.refresh_clipboard();
                b.set_label("Borrar TODO el historial…");
                app.menu_btn.popover().map(|p| p.popdown());
            } else {
                b.set_label("¿Seguro? Haz clic otra vez para borrar todo");
            }
        }));
        config.connect_clicked(weak!(self, app, |_| {
            app.hide();
            app.open_config();
        }));
        quit.connect_clicked(weak!(self, app, |_| app.gtk_app.quit()));
    }

    pub fn open_config(&self) {
        self.cfg.borrow().save();
        let uri = gio::File::for_path(crate::config::path()).uri();
        let _ = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>);
    }

    fn connect_signals(self: &Rc<Self>) {
        self.window.connect_delete_event(|w, _| {
            w.hide();
            glib::Propagation::Stop
        });
        let w = Rc::downgrade(self);
        self.window.connect_focus_out_event(move |_, _| {
            let Some(app) = w.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let menu_open = app
                .menu_btn
                .popover()
                .map(|p| p.is_visible())
                .unwrap_or(false);
            if app.cfg.borrow().hide_on_focus_out
                && !menu_open
                && app.shown_at.get().elapsed() > Duration::from_millis(300)
            {
                app.hide();
            }
            glib::Propagation::Proceed
        });
        // El macro no devuelve valores, así que las señales de teclado se conectan a mano.
        let w = Rc::downgrade(self);
        self.window
            .connect_key_press_event(move |_, ev| match w.upgrade() {
                Some(app) => app.on_key_press(ev),
                None => glib::Propagation::Proceed,
            });
        let w = Rc::downgrade(self);
        self.window
            .connect_key_release_event(move |_, ev| match w.upgrade() {
                Some(app) => app.on_key_release(ev),
                None => glib::Propagation::Proceed,
            });

        for (i, t) in self.tabs.iter().enumerate() {
            t.connect_toggled(weak!(self, app, |b| {
                if b.is_active() && !app.syncing.get() {
                    app.search.set_text("");
                    app.set_mode(Mode::from_index(i));
                    app.search.grab_focus();
                }
            }));
        }
        self.incog_btn.connect_toggled(weak!(self, app, |b| {
            if !app.syncing.get() {
                app.set_incognito(b.is_active());
            }
        }));
        self.search
            .connect_search_changed(weak!(self, app, |_| app.refresh()));

        // Portapapeles
        self.list
            .connect_row_activated(weak!(self, app, |_, row| app
                .activate_clip(row.index() as usize, false)));

        // Emoji
        for (i, b) in self.emoji_cats.iter().enumerate() {
            b.connect_toggled(weak!(self, app, |b| {
                if b.is_active() && !app.syncing.get() {
                    app.emoji_group.set(if i == 0 {
                        -1
                    } else {
                        emoji::GROUPS[i - 1].0 as i32
                    });
                    if !app.search.text().is_empty() {
                        app.search.set_text(""); // dispara refresh
                    } else {
                        app.refresh_emoji();
                    }
                }
            }));
        }
        self.tone_btn.connect_clicked(weak!(self, app, |b| {
            let tone = (app.cfg.borrow().skin_tone + 1) % 6;
            app.cfg.borrow_mut().skin_tone = tone;
            app.cfg.borrow().save();
            b.set_label(emoji::TONES[tone as usize]);
            app.refresh_emoji();
        }));
        self.emoji_flow.connect_child_activated(
            weak!(self, app, |_, c| app.activate_emoji(c.index() as usize))
        );
        self.emoji_flow
            .connect_selected_children_changed(weak!(self, app, |_| app.update_emoji_info()));

        // Caracteres
        self.char_combo.connect_changed(weak!(self, app, |_| {
            if !app.search.text().is_empty() {
                app.search.set_text("");
            } else {
                app.refresh_chars();
            }
        }));
        self.char_flow
            .connect_child_activated(weak!(self, app, |_, c| app
                .activate_char(c.index() as usize, false)));
        self.char_flow
            .connect_selected_children_changed(weak!(self, app, |_| app.update_char_info()));
    }

    // ---------------- Mostrar / ocultar ----------------

    /// Abre la ventana en el modo indicado, o la cierra si ya estaba abierta en ese modo.
    pub fn toggle(self: &Rc<Self>, mode: Mode) {
        if self.window.is_visible() && self.mode.get() == mode {
            self.hide();
            return;
        }
        self.show(mode);
    }

    pub fn show(self: &Rc<Self>, mode: Mode) {
        self.syncing.set(true);
        self.search.set_text("");
        self.syncing.set(false);
        self.set_mode(mode);
        self.present();
    }

    pub fn hide(&self) {
        self.window.hide();
    }

    fn position(&self) -> Option<(i32, i32)> {
        let cfg = self.cfg.borrow();
        let display = gdk::Display::default()?;
        let pointer = display.default_seat()?.pointer()?;
        let (_, px, py) = pointer.position();
        let area = display.monitor_at_point(px, py)?.workarea();
        let (w, h) = (cfg.width, cfg.height);
        let (x, y) = if cfg.open_at == "center" {
            (
                area.x() + (area.width() - w) / 2,
                area.y() + (area.height() - h) / 3,
            )
        } else {
            (px - 24, py - 24)
        };
        let x = x.clamp(area.x(), (area.x() + area.width() - w).max(area.x()));
        let y = y.clamp(area.y(), (area.y() + area.height() - h).max(area.y()));
        Some((x, y))
    }

    fn present(&self) {
        let (w, h) = {
            let c = self.cfg.borrow();
            (c.width, c.height)
        };
        self.window.resize(w, h);
        let pos = self.position();
        if let Some((x, y)) = pos {
            self.window.move_(x, y);
        }
        self.window.show();
        if let Some((x, y)) = pos {
            self.window.move_(x, y);
        }
        self.window.stick();
        let mut done = false;
        if let Some(gw) = self.window.window() {
            if let Ok(xw) = gw.downcast::<gdkx11::X11Window>() {
                let t = gdkx11::functions::x11_get_server_time(&xw);
                self.window.present_with_time(t);
                x11::activate_window(xw.xid() as u32, t);
                done = true;
            }
        }
        if !done {
            self.window.present();
        }
        self.shown_at.set(Instant::now());
        self.search.grab_focus();
    }

    fn set_mode(self: &Rc<Self>, mode: Mode) {
        self.mode.set(mode);
        self.syncing.set(true);
        self.tabs[mode as usize].set_active(true);
        self.syncing.set(false);
        self.stack.set_visible_child_name(mode.page());
        self.search.set_placeholder_text(Some(match mode {
            Mode::Clipboard => "Buscar en el historial…",
            Mode::Emoji => "Buscar emoji (español o inglés)…",
            Mode::Chars => "Buscar por nombre o código (U+00E9)…",
        }));
        if mode == Mode::Emoji
            && self.emoji_group.get() == -1
            && self.db.recents("emoji").is_empty()
        {
            self.select_emoji_cat(1);
        }
        self.refresh();
    }

    pub fn cycle_mode(self: &Rc<Self>, delta: i32) {
        let next = (self.mode.get() as i32 + delta).rem_euclid(3) as usize;
        self.search.set_text("");
        self.set_mode(Mode::from_index(next));
    }

    pub fn set_incognito(&self, on: bool) {
        self.incognito.set(on);
        self.syncing.set(true);
        self.incog_btn.set_active(on);
        self.syncing.set(false);
        let n = gio::Notification::new(if on {
            "Modo incógnito activado"
        } else {
            "Modo incógnito desactivado"
        });
        n.set_body(Some(if on {
            "Lo que copies no se guardará en el historial."
        } else {
            "El historial vuelve a guardar lo que copies."
        }));
        self.gtk_app.send_notification(Some("incognito"), &n);
    }

    fn refresh(self: &Rc<Self>) {
        match self.mode.get() {
            Mode::Clipboard => self.refresh_clipboard(),
            Mode::Emoji => self.refresh_emoji(),
            Mode::Chars => self.refresh_chars(),
        }
    }

    /// Copia, cierra y (si está activado) pega en la ventana anterior.
    fn finish(&self, paste: bool) {
        self.hide();
        let cfg = self.cfg.borrow();
        if paste && cfg.auto_paste {
            let classes = cfg.terminal_classes.clone();
            glib::timeout_add_local_once(Duration::from_millis(cfg.paste_delay_ms), move || {
                if let Err(e) = x11::send_paste(&classes) {
                    eprintln!("no se pudo pegar: {e}");
                }
            });
        }
    }

    fn clipboard() -> gtk::Clipboard {
        gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD)
    }

    // ---------------- Portapapeles ----------------

    pub fn refresh_clipboard(self: &Rc<Self>) {
        self.refresh_clipboard_keep(0);
    }

    fn refresh_clipboard_keep(self: &Rc<Self>, keep: usize) {
        let filter = Filter {
            query: self.search.text().to_string(),
            kind: KIND_CYCLE[self.filter_kind.get()],
            tag: self.filter_tag.get(),
            pinned_only: self.pinned_only.get(),
        };
        let items = self.db.list(&filter, self.cfg.borrow().max_history + 500);
        for c in self.list.children() {
            self.list.remove(&c);
        }
        if self.thumbs.borrow().len() > 400 {
            self.thumbs.borrow_mut().clear();
        }
        for (i, item) in items.iter().enumerate() {
            let row = self.make_row(i, item);
            self.list.add(&row);
        }
        self.list.show_all();
        let n = items.len();
        *self.items.borrow_mut() = items;
        if n > 0 {
            if let Some(r) = self.list.row_at_index(keep.min(n - 1) as i32) {
                self.list.select_row(Some(&r));
            }
        }
        if keep == 0 {
            self.list_scroll.vadjustment().set_value(0.0);
        }
        self.update_clip_status(None);
    }

    fn update_clip_status(&self, message: Option<&str>) {
        let mut parts: Vec<String> = vec![];
        if let Some(k) = KIND_CYCLE[self.filter_kind.get()] {
            parts.push(format!("Tipo: {}", k.label()));
        }
        if let Some(t) = self.filter_tag.get() {
            parts.push(format!("Etiqueta: {}", TAG_COLORS[t as usize].0));
        }
        if self.pinned_only.get() {
            parts.push("Solo fijados".into());
        }
        if self.incognito.get() {
            parts.push("🕶 Incógnito".into());
        }
        let text = match message {
            Some(m) => m.to_string(),
            None if parts.is_empty() => CLIP_HINT.into(),
            None => format!(
                "{}   ·   Ctrl+Tab tipo · Ctrl+T etiqueta · Alt fijados",
                parts.join(" · ")
            ),
        };
        self.clip_status.set_text(&text);
    }

    fn thumbnail(&self, item: &Item) -> Option<Pixbuf> {
        if let Some(p) = self.thumbs.borrow().get(&item.id) {
            return Some(p.clone());
        }
        let p = Pixbuf::from_file_at_scale(&item.content, 96, 48, true).ok()?;
        self.thumbs.borrow_mut().insert(item.id, p.clone());
        Some(p)
    }

    fn make_row(self: &Rc<Self>, i: usize, item: &Item) -> gtk::ListBoxRow {
        let row = gtk::ListBoxRow::new();
        let sc = row.style_context();
        sc.add_class("clip-row");
        if let Some(t) = item.tag {
            sc.add_class(&format!("tag-{t}"));
        }
        let hb = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        hb.set_margin_start(6);
        hb.set_margin_end(8);
        hb.set_margin_top(5);
        hb.set_margin_bottom(5);

        let idx = gtk::Label::new(Some(&if i < 10 {
            ((i + 1) % 10).to_string()
        } else {
            " ".into()
        }));
        idx.style_context().add_class("idx");
        hb.pack_start(&idx, false, false, 0);

        let mut subtitle = item.kind.label().to_string();
        match item.kind {
            Kind::Color => {
                let da = gtk::DrawingArea::new();
                da.set_size_request(20, 20);
                da.set_valign(gtk::Align::Center);
                let rgba = gdk::RGBA::parse(item.content.trim()).ok();
                da.connect_draw(move |_, cr| {
                    if let Some(c) = &rgba {
                        cr.arc(10.0, 10.0, 9.0, 0.0, std::f64::consts::TAU);
                        cr.set_source_rgba(c.red(), c.green(), c.blue(), c.alpha());
                        let _ = cr.fill_preserve();
                        cr.set_source_rgba(0.5, 0.5, 0.5, 0.6);
                        cr.set_line_width(1.0);
                        let _ = cr.stroke();
                    }
                    glib::Propagation::Proceed
                });
                hb.pack_start(&da, false, false, 0);
            }
            Kind::Image => match self.thumbnail(item) {
                Some(p) => {
                    subtitle = format!("Imagen {}×{}", p.width(), p.height());
                    if let Some((_, w, h)) = Pixbuf::file_info(&item.content) {
                        subtitle = format!("Imagen {w}×{h}");
                    }
                    hb.pack_start(&gtk::Image::from_pixbuf(Some(&p)), false, false, 0);
                }
                None => hb.pack_start(
                    &gtk::Image::from_icon_name(Some(item.kind.icon()), gtk::IconSize::Menu),
                    false,
                    false,
                    0,
                ),
            },
            _ => hb.pack_start(
                &gtk::Image::from_icon_name(Some(item.kind.icon()), gtk::IconSize::Menu),
                false,
                false,
                0,
            ),
        }

        let vb = gtk::Box::new(gtk::Orientation::Vertical, 1);
        vb.set_valign(gtk::Align::Center);
        if item.kind != Kind::Image {
            let main = gtk::Label::new(Some(&preview(item)));
            main.set_xalign(0.0);
            main.set_line_wrap(true);
            main.set_line_wrap_mode(pango::WrapMode::WordChar);
            main.set_lines(2);
            main.set_ellipsize(pango::EllipsizeMode::End);
            main.set_max_width_chars(40);
            if item.kind == Kind::Code {
                main.style_context().add_class("mono");
            }
            vb.pack_start(&main, false, false, 0);
        }
        let sub = gtk::Label::new(Some(&format!("{} · {}", subtitle, ago(item.created))));
        sub.set_xalign(0.0);
        sub.style_context().add_class("status");
        vb.pack_start(&sub, false, false, 0);
        hb.pack_start(&vb, true, true, 0);
        if item.pinned {
            hb.pack_end(&gtk::Label::new(Some("📌")), false, false, 0);
        }
        row.add(&hb);
        row.set_tooltip_text(Some(&item.content.chars().take(1500).collect::<String>()));

        let w = Rc::downgrade(self);
        row.connect_button_press_event(move |row, ev| {
            if ev.button() == 3 {
                if let Some(app) = w.upgrade() {
                    app.list.select_row(Some(row));
                    app.show_row_menu(row);
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        row
    }

    fn selected_index(&self) -> Option<usize> {
        self.list.selected_row().map(|r| r.index() as usize)
    }

    fn selected_item(&self) -> Option<Item> {
        self.selected_index()
            .and_then(|i| self.items.borrow().get(i).cloned())
    }

    fn show_row_menu(self: &Rc<Self>, row: &gtk::ListBoxRow) {
        let index = row.index() as usize;
        let Some(item) = self.items.borrow().get(index).cloned() else {
            return;
        };
        let pop = gtk::Popover::new(Some(row));
        let vb = gtk::Box::new(gtk::Orientation::Vertical, 2);
        vb.set_margin_start(6);
        vb.set_margin_end(6);
        vb.set_margin_top(6);
        vb.set_margin_bottom(6);
        let button = |label: &str| {
            let b = gtk::Button::with_label(label);
            b.set_relief(gtk::ReliefStyle::None);
            if let Some(l) = b.child().and_then(|c| c.downcast::<gtk::Label>().ok()) {
                l.set_xalign(0.0);
            }
            vb.pack_start(&b, false, false, 0);
            b
        };

        let copy = button("Copiar");
        let w = Rc::downgrade(self);
        let p = pop.clone();
        copy.connect_clicked(move |_| {
            p.popdown();
            if let Some(app) = w.upgrade() {
                app.activate_clip(index, false);
            }
        });
        let action_label = match item.kind {
            Kind::Link => Some("Abrir enlace"),
            Kind::File => Some("Abrir archivo"),
            Kind::Color => Some("Copiar en otro formato (hex ↔ rgb)"),
            _ => None,
        };
        if let Some(label) = action_label {
            let b = button(label);
            let w = Rc::downgrade(self);
            let p = pop.clone();
            b.connect_clicked(move |_| {
                p.popdown();
                if let Some(app) = w.upgrade() {
                    app.activate_clip(index, true);
                }
            });
        }
        let pin = button(if item.pinned {
            "Quitar fijado"
        } else {
            "Fijar"
        });
        let w = Rc::downgrade(self);
        let p = pop.clone();
        let id = item.id;
        let pinned = item.pinned;
        pin.connect_clicked(move |_| {
            p.popdown();
            if let Some(app) = w.upgrade() {
                app.db.set_pinned(id, !pinned);
                app.refresh_clipboard_keep(index);
            }
        });

        let tags = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        for t in 0..=TAG_COLORS.len() {
            let (name, label) = if t < TAG_COLORS.len() {
                let (name, color) = TAG_COLORS[t];
                (
                    name,
                    format!("<span foreground=\"{color}\" size=\"large\">●</span>"),
                )
            } else {
                ("Sin etiqueta", "✕".to_string())
            };
            let b = gtk::Button::new();
            let l = gtk::Label::new(None);
            l.set_markup(&label);
            b.add(&l);
            b.set_relief(gtk::ReliefStyle::None);
            b.set_tooltip_text(Some(name));
            let w = Rc::downgrade(self);
            let p = pop.clone();
            b.connect_clicked(move |_| {
                p.popdown();
                if let Some(app) = w.upgrade() {
                    app.db.set_tag(
                        id,
                        if t < TAG_COLORS.len() {
                            Some(t as u8)
                        } else {
                            None
                        },
                    );
                    app.refresh_clipboard_keep(index);
                }
            });
            tags.pack_start(&b, false, false, 0);
        }
        vb.pack_start(&tags, false, false, 0);

        let del = button("Eliminar");
        let w = Rc::downgrade(self);
        let p = pop.clone();
        del.connect_clicked(move |_| {
            p.popdown();
            if let Some(app) = w.upgrade() {
                app.db.delete(id);
                app.refresh_clipboard_keep(index);
            }
        });
        pop.add(&vb);
        vb.show_all();
        pop.popup();
    }

    fn copy_item(&self, item: &Item) {
        let cb = Self::clipboard();
        match item.kind {
            Kind::Image => {
                if let Ok(p) = Pixbuf::from_file(&item.content) {
                    cb.set_image(&p);
                }
            }
            Kind::File => {
                let uris: Vec<String> = item.content.lines().map(String::from).collect();
                let targets = [
                    gtk::TargetEntry::new(
                        "x-special/gnome-copied-files",
                        gtk::TargetFlags::empty(),
                        0,
                    ),
                    gtk::TargetEntry::new("text/uri-list", gtk::TargetFlags::empty(), 1),
                    gtk::TargetEntry::new("UTF8_STRING", gtk::TargetFlags::empty(), 2),
                    gtk::TargetEntry::new("text/plain;charset=utf-8", gtk::TargetFlags::empty(), 2),
                ];
                cb.set_with_data(&targets, move |_, sd, info| match info {
                    0 => {
                        let data = format!("copy\n{}", uris.join("\n"));
                        sd.set(
                            &gdk::Atom::intern("x-special/gnome-copied-files"),
                            8,
                            data.as_bytes(),
                        );
                    }
                    1 => {
                        let refs: Vec<&str> = uris.iter().map(String::as_str).collect();
                        sd.set_uris(&refs);
                    }
                    _ => {
                        let paths: Vec<String> = uris
                            .iter()
                            .map(|u| {
                                gio::File::for_uri(u)
                                    .path()
                                    .map(|p| p.to_string_lossy().into_owned())
                                    .unwrap_or(u.clone())
                            })
                            .collect();
                        sd.set_text(&paths.join("\n"));
                    }
                });
            }
            _ => cb.set_text(&item.content),
        }
    }

    pub fn activate_clip(self: &Rc<Self>, index: usize, default_action: bool) {
        let Some(item) = self.items.borrow().get(index).cloned() else {
            return;
        };
        if default_action {
            match item.kind {
                Kind::Link => {
                    let c = item.content.trim();
                    let uri = if c.starts_with("www.") {
                        format!("https://{c}")
                    } else {
                        c.to_string()
                    };
                    let _ =
                        gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>);
                    self.hide();
                    return;
                }
                Kind::File => {
                    if let Some(uri) = item.content.lines().next() {
                        let _ = gio::AppInfo::launch_default_for_uri(
                            uri,
                            None::<&gio::AppLaunchContext>,
                        );
                    }
                    self.hide();
                    return;
                }
                Kind::Color => {
                    if let Some(c) = clip::convert_color(&item.content) {
                        Self::clipboard().set_text(&c);
                        self.finish(true);
                        return;
                    }
                }
                _ => {}
            }
        }
        self.copy_item(&item);
        self.db.touch(item.id);
        self.finish(true);
    }

    fn move_selection(&self, delta: i32) {
        let n = self.items.borrow().len() as i32;
        if n == 0 {
            return;
        }
        let cur = self.selected_index().map(|i| i as i32).unwrap_or(-1);
        let next = (cur + delta).clamp(0, n - 1);
        self.select_row(next as usize);
    }

    fn select_row(&self, i: usize) {
        if let Some(row) = self.list.row_at_index(i as i32) {
            self.list.select_row(Some(&row));
            let a = row.allocation();
            self.list_scroll
                .vadjustment()
                .clamp_page(a.y() as f64, (a.y() + a.height()) as f64);
        }
    }

    fn delete_selected(self: &Rc<Self>, force: bool) {
        let (Some(i), Some(item)) = (self.selected_index(), self.selected_item()) else {
            return;
        };
        if (item.pinned || item.tag.is_some()) && !force {
            self.update_clip_status(Some(
                "Está fijado o etiquetado: usa Shift+Supr para borrarlo.",
            ));
            return;
        }
        self.db.delete(item.id);
        self.refresh_clipboard_keep(i);
    }

    fn toggle_pin_selected(self: &Rc<Self>) {
        let (Some(i), Some(item)) = (self.selected_index(), self.selected_item()) else {
            return;
        };
        self.db.set_pinned(item.id, !item.pinned);
        self.refresh_clipboard_keep(i);
    }

    fn cycle_tag_selected(self: &Rc<Self>, back: bool) {
        let (Some(i), Some(item)) = (self.selected_index(), self.selected_item()) else {
            return;
        };
        let n = TAG_COLORS.len() as i32 + 1; // 9 colores + "sin etiqueta"
        let cur = item.tag.map(|t| t as i32).unwrap_or(n - 1);
        let next = (cur + if back { -1 } else { 1 }).rem_euclid(n);
        self.db.set_tag(
            item.id,
            if next == n - 1 {
                None
            } else {
                Some(next as u8)
            },
        );
        self.refresh_clipboard_keep(i);
    }

    // ---------------- Emoji ----------------

    fn select_emoji_cat(self: &Rc<Self>, i: usize) {
        self.emoji_group.set(if i == 0 {
            -1
        } else {
            emoji::GROUPS[i - 1].0 as i32
        });
        self.syncing.set(true);
        self.emoji_cats[i].set_active(true);
        self.syncing.set(false);
    }

    fn fill_flow(
        flow: &gtk::FlowBox,
        scroll: &gtk::ScrolledWindow,
        items: impl Iterator<Item = (String, String)>,
    ) {
        for c in flow.children() {
            flow.remove(&c);
        }
        for (text, tooltip) in items {
            let label = gtk::Label::new(Some(&text));
            label.style_context().add_class("glyph");
            let child = gtk::FlowBoxChild::new();
            child.set_tooltip_text(Some(&tooltip));
            child.add(&label);
            flow.insert(&child, -1);
        }
        flow.show_all();
        if let Some(first) = flow.child_at_index(0) {
            flow.select_child(&first);
        }
        scroll.vadjustment().set_value(0.0);
    }

    pub fn refresh_emoji(self: &Rc<Self>) {
        let q = self.search.text().to_string();
        let (maxv, tone) = {
            let c = self.cfg.borrow();
            (c.emoji_max_version, c.skin_tone)
        };
        let list: Vec<&'static Emoji> = if !q.trim().is_empty() {
            emoji::search(&q, maxv, 400)
        } else if self.emoji_group.get() < 0 {
            self.db
                .recents("emoji")
                .iter()
                .filter_map(|s| emoji::find(s))
                .collect()
        } else {
            emoji::by_group(self.emoji_group.get() as u8, maxv)
        };
        Self::fill_flow(
            &self.emoji_flow,
            &self.emoji_scroll,
            list.iter()
                .map(|e| (e.with_tone(tone).to_string(), e.label.to_string())),
        );
        *self.emoji_shown.borrow_mut() = list;
        self.update_emoji_info();
    }

    fn update_emoji_info(&self) {
        let shown = self.emoji_shown.borrow();
        let sel = self
            .emoji_flow
            .selected_children()
            .first()
            .map(|c| c.index() as usize);
        let text = match sel.and_then(|i| shown.get(i)) {
            Some(e) => format!(
                "{}  {}   ·   Enter: copiar y pegar",
                e.with_tone(self.cfg.borrow().skin_tone),
                e.label
            ),
            None if !self.search.text().is_empty() => "Sin resultados".into(),
            None => "Aún no hay emoji recientes".into(),
        };
        self.emoji_info.set_text(&text);
    }

    pub fn activate_emoji(self: &Rc<Self>, index: usize) {
        let Some(e) = self.emoji_shown.borrow().get(index).copied() else {
            return;
        };
        let text = e.with_tone(self.cfg.borrow().skin_tone).to_string();
        *self.ignore_next.borrow_mut() = Some(text.clone());
        Self::clipboard().set_text(&text);
        self.db.add_recent("emoji", e.base);
        self.finish(true);
    }

    // ---------------- Caracteres ----------------

    pub fn refresh_chars(self: &Rc<Self>) {
        let q = self.search.text().to_string();
        let list: Vec<char> = if !q.trim().is_empty() {
            chars::search(&q, 400)
        } else {
            match self.char_combo.active() {
                Some(0) | None => self
                    .db
                    .recents("char")
                    .iter()
                    .filter_map(|s| s.chars().next())
                    .collect(),
                Some(i) => chars::block_chars(i as usize - 1),
            }
        };
        Self::fill_flow(
            &self.char_flow,
            &self.char_scroll,
            list.iter().map(|c| {
                // Los diacríticos combinables se muestran sobre un círculo punteado.
                let invisible = c.is_whitespace() || matches!(*c, '\u{00AD}' | '\u{200B}'..='\u{200F}' | '\u{2060}'..='\u{2064}' | '\u{FEFF}');
                let shown = if ('\u{0300}'..='\u{036F}').contains(c) {
                    format!("◌{c}")
                } else if invisible {
                    "␣".to_string()
                } else {
                    c.to_string()
                };
                (shown, format!("{} · {}", chars::codepoint(*c), chars::name(*c).unwrap_or_default()))
            }),
        );
        *self.char_shown.borrow_mut() = list;
        self.update_char_info();
    }

    fn update_char_info(&self) {
        let shown = self.char_shown.borrow();
        let sel = self
            .char_flow
            .selected_children()
            .first()
            .map(|c| c.index() as usize);
        let text = match sel.and_then(|i| shown.get(i)) {
            Some(c) => format!(
                "{}   {}   {}   ·   Ctrl+Enter: copiar código",
                c,
                chars::codepoint(*c),
                chars::name(*c).unwrap_or_default()
            ),
            None if !self.search.text().is_empty() => "Sin resultados".into(),
            None => "Aún no hay caracteres recientes".into(),
        };
        self.char_info.set_text(&text);
    }

    pub fn activate_char(self: &Rc<Self>, index: usize, codepoint: bool) {
        let Some(c) = self.char_shown.borrow().get(index).copied() else {
            return;
        };
        let text = if codepoint {
            chars::codepoint(c)
        } else {
            c.to_string()
        };
        *self.ignore_next.borrow_mut() = Some(text.clone());
        Self::clipboard().set_text(&text);
        self.db.add_recent("char", &c.to_string());
        self.finish(true);
    }

    // ---------------- Teclado ----------------

    fn on_key_release(self: &Rc<Self>, ev: &gdk::EventKey) -> glib::Propagation {
        use gdk::keys::constants as k;
        let key = ev.keyval();
        if (key == k::Alt_L || key == k::Alt_R)
            && self.alt_alone.get()
            && self.mode.get() == Mode::Clipboard
        {
            self.alt_alone.set(false);
            self.pinned_only.set(!self.pinned_only.get());
            self.refresh_clipboard();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    fn on_key_press(self: &Rc<Self>, ev: &gdk::EventKey) -> glib::Propagation {
        use gdk::keys::constants as k;
        use glib::Propagation::{Proceed, Stop};
        let key = ev.keyval();
        let st = ev.state();
        let ctrl = st.contains(gdk::ModifierType::CONTROL_MASK);
        let shift = st.contains(gdk::ModifierType::SHIFT_MASK);
        let alt = st.contains(gdk::ModifierType::MOD1_MASK);

        if key == k::Alt_L || key == k::Alt_R {
            self.alt_alone.set(true);
            return Proceed;
        }
        self.alt_alone.set(false);

        let in_search = self.search.has_focus();
        let mode = self.mode.get();

        if key == k::Escape {
            if !self.search.text().is_empty() {
                self.search.set_text("");
            } else {
                self.hide();
            }
            return Stop;
        }
        if ctrl && (key == k::Page_Down || key == k::Page_Up) {
            self.cycle_mode(if key == k::Page_Down { 1 } else { -1 });
            self.search.grab_focus();
            return Stop;
        }
        if alt && !ctrl {
            let target = match key {
                k::_1 => Some(Mode::Clipboard),
                k::_2 => Some(Mode::Emoji),
                k::_3 => Some(Mode::Chars),
                _ => None,
            };
            if let Some(m) = target {
                self.search.set_text("");
                self.set_mode(m);
                self.search.grab_focus();
                return Stop;
            }
        }

        let enter = key == k::Return || key == k::KP_Enter || key == k::ISO_Enter;
        let space = key == k::space && !in_search;
        if enter || space {
            match mode {
                Mode::Clipboard => {
                    if let Some(i) = self.selected_index() {
                        self.activate_clip(i, ctrl);
                    }
                }
                Mode::Emoji => {
                    if let Some(c) = self.emoji_flow.selected_children().first() {
                        self.activate_emoji(c.index() as usize);
                    }
                }
                Mode::Chars => {
                    if let Some(c) = self.char_flow.selected_children().first() {
                        self.activate_char(c.index() as usize, ctrl);
                    }
                }
            }
            return Stop;
        }

        match mode {
            Mode::Clipboard => {
                if ctrl && (key == k::Tab || key == k::ISO_Left_Tab) {
                    let n = KIND_CYCLE.len() as i32;
                    let d = if shift || key == k::ISO_Left_Tab {
                        -1
                    } else {
                        1
                    };
                    self.filter_kind
                        .set((self.filter_kind.get() as i32 + d).rem_euclid(n) as usize);
                    self.refresh_clipboard();
                    return Stop;
                }
                let grave_like = [
                    k::grave,
                    k::dead_grave,
                    k::asciitilde,
                    k::dead_tilde,
                    k::masculine,
                    k::ordfeminine,
                    k::backslash,
                    k::bar,
                ];
                if ctrl && grave_like.contains(&key) {
                    self.cycle_tag_selected(shift);
                    return Stop;
                }
                if ctrl && (key == k::t || key == k::T) {
                    // Filtra por etiqueta: ninguna → roja → … → gris → ninguna
                    let next = match self.filter_tag.get() {
                        None => Some(0),
                        Some(t) if (t as usize) + 1 < TAG_COLORS.len() => Some(t + 1),
                        Some(_) => None,
                    };
                    self.filter_tag.set(next);
                    self.refresh_clipboard();
                    return Stop;
                }
                if ctrl && (key == k::s || key == k::S) {
                    self.toggle_pin_selected();
                    return Stop;
                }
                if (key == k::Delete || key == k::KP_Delete)
                    && !(in_search && !self.search.text().is_empty())
                {
                    self.delete_selected(shift);
                    return Stop;
                }
                if ctrl {
                    if let Some(d) = key.to_unicode().and_then(|c| c.to_digit(10)) {
                        self.select_row(((d + 9) % 10) as usize);
                        return Stop;
                    }
                }
                if in_search {
                    let delta = match key {
                        k::Down | k::KP_Down => 1,
                        k::Up | k::KP_Up => -1,
                        k::Page_Down => 6,
                        k::Page_Up => -6,
                        _ => 0,
                    };
                    if delta != 0 {
                        self.move_selection(delta);
                        return Stop;
                    }
                }
            }
            Mode::Emoji | Mode::Chars => {
                if in_search && (key == k::Down || key == k::KP_Down) {
                    let flow = if mode == Mode::Emoji {
                        &self.emoji_flow
                    } else {
                        &self.char_flow
                    };
                    let child = flow
                        .selected_children()
                        .first()
                        .cloned()
                        .or_else(|| flow.child_at_index(0));
                    if let Some(c) = child {
                        flow.select_child(&c);
                        c.grab_focus();
                    }
                    return Stop;
                }
            }
        }

        // Escribir con el foco en la lista lo manda al buscador.
        if !in_search && !ctrl && !alt {
            if key == k::BackSpace {
                self.search.grab_focus_without_selecting();
                let t = self.search.text();
                let mut chars: Vec<char> = t.chars().collect();
                chars.pop();
                self.search.set_text(&chars.into_iter().collect::<String>());
                self.search.set_position(-1);
                return Stop;
            }
            if let Some(c) = key.to_unicode() {
                if !c.is_control() && c != ' ' {
                    self.search.grab_focus_without_selecting();
                    let text = format!("{}{}", self.search.text(), c);
                    self.search.set_text(&text);
                    self.search.set_position(-1);
                    return Stop;
                }
            }
        }
        Proceed
    }
}
