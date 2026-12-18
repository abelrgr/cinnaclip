//! Ventana emergente. Este archivo tiene el struct `App`, la construcción de la ventana,
//! las señales y mostrar/ocultar. Cada pestaña vive en su propio submódulo.
use crate::chars;
use crate::clip;
use crate::config::Config;
use crate::db::{Db, Filter, Item, KIND_CYCLE, Kind};
use crate::emoji::{self, Emoji};
use crate::i18n::tr;
use crate::trf;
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

/// (nombre, color para temas claros, color para temas oscuros). Ambas variantes tienen al menos
/// 3:1 de contraste con el fondo de la lista de los temas de Mint (ver `theme::tests`).
pub const TAG_COLORS: [(&str, &str, &str); 9] = [
    ("Rojo", "#c01c28", "#ff7b72"),
    ("Naranja", "#c64600", "#ffa348"),
    ("Amarillo", "#946800", "#f8e45c"),
    ("Verde", "#1f8a4c", "#57e389"),
    ("Azul", "#1c71d8", "#78aeed"),
    ("Morado", "#813d9c", "#dc8add"),
    ("Rosa", "#c2337a", "#f59cc5"),
    ("Marrón", "#865e3c", "#cdab8f"),
    ("Gris", "#6e6d72", "#c0bfbc"),
];

/// Pestañas de la ventana: (icono, nombre). Sin nombres (`show_tab_labels = false`) queda el icono.
pub(crate) const TABS: [(&str, &str); 3] = [
    ("edit-paste-symbolic", "Portapapeles"),
    ("face-smile-symbolic", "Emoji"),
    ("accessories-character-map-symbolic", "Caracteres"),
];

pub(crate) const CLIP_HINT: &str = "Enter copiar · Ctrl+Enter acción · ⇧Enter texto · Ctrl+S fijar · Ctrl+` etiqueta · Supr borrar";

pub struct App {
    pub gtk_app: gtk::Application,
    pub db: Db,
    pub cfg: RefCell<Config>,
    pub incognito: Cell<bool>,
    pub ignore_next: RefCell<Option<String>>,
    pub window: gtk::Window,
    mode: Cell<Mode>,
    shown_at: Cell<Instant>,
    /// Ventana que estaba activa al abrir: ahí se vuelve al cerrar y ahí se pega (ADR-029).
    origin: Cell<Option<u32>>,
    /// Último sonido (6.6): copias seguidas no suenan en cascada.
    last_sound: Cell<Option<Instant>>,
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
    /// Pie del portapapeles: las teclas o, si hay algo que decir, `clip_status`.
    clip_foot: gtk::Stack,
    /// Botones de filtro: uno por `KIND_CYCLE` y el de fijados.
    kind_chips: Vec<gtk::RadioButton>,
    chip_scroll: gtk::ScrolledWindow,
    pin_chip: gtk::ToggleButton,
    /// Miniaturas por (id, escala del monitor): en HiDPI se cargan al doble de resolución.
    thumbs: RefCell<HashMap<(i64, i32), Pixbuf>>,
    preview: gtk::Frame,
    preview_stack: gtk::Stack,
    preview_image: gtk::Image,
    preview_text: gtk::TextView,
    /// CSS de la ventana (se recarga si cambia el tema) y si el tema actual es oscuro.
    css: gtk::CssProvider,
    dark: Cell<bool>,
    /// Vigilancia de config.toml (3.2); hay que guardarla o deja de avisar.
    config_monitor: RefCell<Option<gio::FileMonitor>>,
    reload_pending: Cell<bool>,
    /// Ventana de preferencias, si está abierta (3.1).
    prefs: RefCell<Option<Prefs>>,
    /// Atajo (índice en `shortcuts::SHORTCUTS`) que espera una combinación nueva (3.3).
    capturing: Cell<Option<usize>>,
    /// Icono del panel (4.1), si está activo.
    tray: RefCell<Option<ksni::blocking::Handle<tray::CanelaTray>>>,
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
    /// Lista de bloques: el botón, su texto y la lista que despliega.
    char_btn: gtk::MenuButton,
    char_btn_label: gtk::Label,
    char_list: gtk::ListBox,
    /// Fila elegida en `char_list`: 0 = recientes; n = `chars::BLOCKS[n - 1]`.
    char_block: Cell<usize>,
    /// Fila fija con los últimos caracteres usados (`RECENT_CHARS`), sobre la grilla.
    char_recent: gtk::Box,
    char_shown: RefCell<Vec<char>>,
    char_info: gtk::Label,
}

/// Ventana de preferencias abierta: la ventana, sus páginas y el primer control de cada una.
#[derive(Clone)]
pub(crate) struct Prefs {
    window: gtk::Window,
    stack: gtk::Stack,
    first: HashMap<String, gtk::Widget>,
    actions: prefs::ActionsPage,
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

mod chars_page;
mod clipboard;
mod emoji_page;
mod icons;
mod keys;
mod prefs;
mod theme;
mod tray;

/// Estilo «nativo de Mint» (ADR-026): todos los colores salen del tema (`@theme_…`), así que sigue
/// al claro, al oscuro y al color de acento. scripts/themes/contrast.py lee de aquí opacidades y mezclas.
const CSS: &str = r#"
.canela-window { background: @theme_base_color; }
.canela-window.rounded { background: transparent; }
.canela-root { background: @theme_base_color; border: 1px solid alpha(@theme_fg_color, 0.25); }
.rounded .canela-root { border-radius: 10px; }
.head { background: @theme_bg_color; border-bottom: 1px solid alpha(@theme_fg_color, 0.15); padding: 8px 8px 0 8px; }
.rounded .head { border-radius: 9px 9px 0 0; }
.foot { background: @theme_bg_color; border-top: 1px solid alpha(@theme_fg_color, 0.15); padding: 7px 12px; }
.rounded .foot { border-radius: 0 0 9px 9px; }
.tab, .tab:hover, .tab:checked, .tab:active, .tab:focus { background: none; border: none; box-shadow: none; border-radius: 0; color: @theme_fg_color; text-shadow: none; }
.tab { padding: 9px 4px 7px 4px; border-bottom: 3px solid transparent; }
.tab:hover { border-bottom: 3px solid alpha(@theme_fg_color, 0.2); }
.tab:checked { border-bottom: 3px solid @theme_selected_bg_color; font-weight: bold; }
.chip, .cat-btn { min-width: 0; min-height: 0; border: none; box-shadow: none; text-shadow: none; background: alpha(@theme_text_color, 0.08); color: @theme_text_color; }
.chip { padding: 4px 7px; border-radius: 13px; font-size: 12px; }
.chip:hover, .cat-btn:hover { background: alpha(@theme_text_color, 0.16); }
.chip:checked { background: @theme_selected_bg_color; color: @theme_selected_fg_color; }
.cat-btn { padding: 3px 4px; border-radius: 6px; background: none; }
.cat-btn:checked { background: mix(@theme_base_color, @theme_selected_bg_color, 0.35); }
.clip-row { margin: 0 8px 2px 8px; padding: 0; border-radius: 8px; color: @theme_text_color; }
.clip-row:selected { background: mix(@theme_base_color, @theme_selected_bg_color, 0.2); }
.clip-row:selected label, .clip-row:selected image { color: @theme_text_color; }
.tile { background: alpha(@theme_text_color, 0.08); border-radius: 8px; }
.idx { font-size: 12px; opacity: 0.6; }
.mono { font-family: monospace; }
.glyph { font-size: 22px; }
.status { font-size: 11px; opacity: 0.87; }
.key { font-size: 11px; border: 1px solid alpha(@theme_fg_color, 0.35); border-radius: 4px; padding: 0 5px; }
.canela-root undershoot, .canela-root overshoot, .canela-prefs undershoot, .canela-prefs overshoot { background: none; }
.preview { background: @theme_base_color; border-radius: 6px; box-shadow: 0 2px 10px alpha(black, 0.35); }
.blocks label { padding: 7px 10px; }
.incog:checked { background: #c01c28; color: white; }
/* Preferencias: cada grupo es una tarjeta y cada opción, una fila con su línea divisoria. */
.card { background: @theme_base_color; color: @theme_text_color; border: 1px solid alpha(@theme_fg_color, 0.15); border-radius: 10px; }
.set-row { padding: 9px 16px; min-height: 34px; }
.set-row.sep { border-top: 1px solid alpha(@theme_fg_color, 0.12); }
.page-title { font-size: 20px; }
.prefs-nav { background: @theme_base_color; padding: 10px 8px; }
.prefs-nav row { border-radius: 8px; padding: 9px 12px; margin-bottom: 2px; }
"#;
/* El color de las etiquetas (.tag-N) se agrega en theme::css según el tema sea claro u oscuro. */

/// Dónde abrir la ventana (coordenadas lógicas de GDK). `area` es el área de trabajo
/// (x, y, ancho, alto) del monitor del puntero. Junto al puntero (o centrada, un poco arriba),
/// sin salirse del área; si la ventana no cabe, se alinea arriba a la izquierda del área.
pub(crate) fn place(
    pointer: (i32, i32),
    area: (i32, i32, i32, i32),
    size: (i32, i32),
    center: bool,
) -> (i32, i32) {
    let ((px, py), (ax, ay, aw, ah), (w, h)) = (pointer, area, size);
    let (x, y) = if center {
        (ax + (aw - w) / 2, ay + (ah - h) / 3)
    } else {
        (px - 24, py - 24)
    };
    (
        x.clamp(ax, (ax + aw - w).max(ax)),
        y.clamp(ay, (ay + ah - h).max(ay)),
    )
}

/// Índice del rectángulo (x, y, ancho, alto) que contiene el punto, o el más cercano a él.
pub(crate) fn nearest_rect(p: (i32, i32), rects: &[(i32, i32, i32, i32)]) -> Option<usize> {
    let dist = |&(x, y, w, h): &(i32, i32, i32, i32)| {
        let dx = (x - p.0).max(p.0 - (x + w - 1)).max(0) as i64;
        let dy = (y - p.1).max(p.1 - (y + h - 1)).max(0) as i64;
        dx * dx + dy * dy
    };
    (0..rects.len()).min_by_key(|&i| dist(&rects[i]))
}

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

/// Pestañas con icono y nombre, o solo el icono (el nombre queda como tooltip).
fn set_tab_labels(tabs: &[gtk::RadioButton], with_names: bool) {
    for (t, (_, name)) in tabs.iter().zip(TABS) {
        // El contenido de cada pestaña es una caja [icono, nombre] (ver `App::new`).
        let content = t.child().and_then(|c| c.downcast::<gtk::Box>().ok());
        if let Some(label) = content.and_then(|b| b.children().pop()) {
            label.set_visible(with_names);
        }
        t.set_tooltip_text((!with_names).then(|| tr(name)));
    }
}

/// Fila que se desplaza de lado si no cabe, sin barra: así no impone un ancho a la ventana.
fn hscroll<W: IsA<gtk::Widget>>(child: &W) -> gtk::ScrolledWindow {
    let s = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    s.set_policy(gtk::PolicyType::External, gtk::PolicyType::Never);
    s.set_propagate_natural_height(true);
    s.add(child);
    s
}

fn status_label() -> gtk::Label {
    let l = gtk::Label::new(None);
    l.set_xalign(0.0);
    l.set_ellipsize(pango::EllipsizeMode::End);
    l.style_context().add_class("status");
    l
}

/// Pie de una página: la barra con el color de fondo del tema.
fn foot<W: IsA<gtk::Widget>>(child: &W) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    b.style_context().add_class("foot");
    b.pack_start(child, true, true, 0);
    b
}

/// Las teclas principales del portapapeles; el resto, en el tooltip.
fn key_hints() -> gtk::ScrolledWindow {
    let hb = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    for (key, what) in [
        ("Enter", tr("pegar")),
        ("Ctrl+Enter", tr("acción")),
        (tr("Espacio"), tr("ver")),
        ("Ctrl+S", tr("fijar")),
    ] {
        let k = gtk::Label::new(Some(key));
        k.style_context().add_class("key");
        let w = gtk::Label::new(Some(what));
        w.style_context().add_class("status");
        let pair = gtk::Box::new(gtk::Orientation::Horizontal, 5);
        pair.pack_start(&k, false, false, 0);
        pair.pack_start(&w, false, false, 0);
        hb.pack_start(&pair, false, false, 0);
    }
    hb.set_tooltip_text(Some(tr(CLIP_HINT)));
    hscroll(&hb)
}

impl App {
    pub fn new(gtk_app: &gtk::Application) -> Rc<App> {
        icons::init();
        let cfg = Config::load();
        let db = Db::open().expect("no se pudo abrir la base de datos");

        let provider = gtk::CssProvider::new();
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
        window.set_icon_name(Some(icons::app()));
        window.set_decorated(false);
        window.set_skip_taskbar_hint(true);
        window.set_skip_pager_hint(true);
        window.set_keep_above(true);
        window.set_default_size(cfg.width, cfg.height);
        window.style_context().add_class("canela-window");
        // Esquinas redondeadas solo si hay composición (Cinnamon siempre la tiene): sin ella, lo
        // transparente se vería negro.
        if let Some(screen) = gdk::Screen::default()
            && screen.is_composited()
            && let Some(visual) = screen.rgba_visual()
        {
            window.set_visual(Some(&visual));
            window.style_context().add_class("rounded");
        }
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.style_context().add_class("canela-root");
        window.add(&root);

        // ---------- Cabecera: buscador, incógnito y menú; debajo, las pestañas ----------
        let header = gtk::Box::new(gtk::Orientation::Vertical, 2);
        header.style_context().add_class("head");
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let search = gtk::SearchEntry::new();
        top.pack_start(&search, true, true, 0);
        let menu_btn = gtk::MenuButton::new();
        menu_btn.set_relief(gtk::ReliefStyle::None);
        menu_btn.set_image(Some(&gtk::Image::from_icon_name(
            Some("open-menu-symbolic"),
            gtk::IconSize::Button,
        )));
        menu_btn.set_tooltip_text(Some(tr("Menú")));
        let incog_btn = gtk::ToggleButton::new();
        incog_btn.set_relief(gtk::ReliefStyle::None);
        incog_btn.set_image(Some(&gtk::Image::from_icon_name(
            Some("view-conceal-symbolic"),
            gtk::IconSize::Button,
        )));
        incog_btn.style_context().add_class("incog");
        incog_btn.set_tooltip_text(Some(tr(
            "Modo incógnito: no guardar lo que se copie (Super+Ctrl+Shift+V)",
        )));
        top.pack_start(&incog_btn, false, false, 0);
        top.pack_start(&menu_btn, false, false, 0);
        header.pack_start(&top, false, false, 0);
        let tabs_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        tabs_box.set_homogeneous(true);
        let first_tab = gtk::RadioButton::new();
        let tabs: Vec<gtk::RadioButton> = TABS
            .iter()
            .enumerate()
            .map(|(i, (icon, name))| {
                let t = match i {
                    0 => first_tab.clone(),
                    _ => gtk::RadioButton::from_widget(&first_tab),
                };
                t.set_mode(false);
                t.style_context().add_class("tab");
                let content = gtk::Box::new(gtk::Orientation::Horizontal, 7);
                content.set_halign(gtk::Align::Center);
                let img = gtk::Image::from_icon_name(Some(icon), gtk::IconSize::Menu);
                content.pack_start(&img, false, false, 0);
                let l = gtk::Label::new(Some(tr(name)));
                l.set_no_show_all(true); // lo muestra u oculta `set_tab_labels`
                content.pack_start(&l, false, false, 0);
                t.add(&content);
                tabs_box.pack_start(&t, true, true, 0);
                t
            })
            .collect();
        set_tab_labels(&tabs, cfg.show_tab_labels);
        header.pack_start(&tabs_box, false, false, 0);
        root.pack_start(&header, false, false, 0);

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::None);
        root.pack_start(&stack, true, true, 0);

        // ---------- Página: portapapeles ----------
        let clip_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        // Filtros a la vista: un tipo (como Ctrl+Tab) y, aparte, solo lo fijado (como Alt).
        let chips = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let first_chip = gtk::RadioButton::new();
        let kind_chips: Vec<gtk::RadioButton> = KIND_CYCLE
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let c = match i {
                    0 => first_chip.clone(),
                    _ => gtk::RadioButton::from_widget(&first_chip),
                };
                c.set_label(k.map_or(tr("Todo"), Kind::label));
                c.set_mode(false);
                c.set_can_focus(false); // el foco sigue en el buscador
                c.set_tooltip_text(Some(tr("Filtrar por tipo (Ctrl+Tab)")));
                c.style_context().add_class("chip");
                chips.pack_start(&c, false, false, 0);
                c
            })
            .collect();
        let chip_scroll = hscroll(&chips);
        let pin_chip = gtk::ToggleButton::new();
        pin_chip.set_image(Some(&gtk::Image::from_icon_name(
            Some("view-pin-symbolic"),
            gtk::IconSize::Menu,
        )));
        pin_chip.set_can_focus(false);
        pin_chip.set_tooltip_text(Some(tr("Solo fijados (Alt)")));
        pin_chip.style_context().add_class("chip");
        let filters = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        filters.set_margin_start(10);
        filters.set_margin_end(10);
        filters.set_margin_top(9);
        filters.set_margin_bottom(7);
        filters.pack_start(&chip_scroll, true, true, 0);
        filters.pack_start(&pin_chip, false, false, 0);
        clip_page.pack_start(&filters, false, false, 0);
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::Single);
        list.set_activate_on_single_click(true);
        let empty = gtk::Label::new(Some(tr(
            "Nada por aquí todavía.\nCopia algo y aparecerá en esta lista.",
        )));
        empty.set_justify(gtk::Justification::Center);
        empty.style_context().add_class("dim-label");
        empty.show();
        list.set_placeholder(Some(&empty));
        let list_scroll = scrolled(&list);
        list.set_adjustment(Some(&list_scroll.vadjustment()));
        let clip_status = status_label();
        // Vista previa grande (6.4): una capa sobre la lista, visible mientras se mantiene Espacio.
        let preview_image = gtk::Image::new();
        let preview_text = gtk::TextView::new();
        preview_text.set_editable(false);
        preview_text.set_cursor_visible(false);
        preview_text.set_wrap_mode(gtk::WrapMode::WordChar);
        preview_text.set_left_margin(10);
        preview_text.set_right_margin(10);
        preview_text.set_top_margin(8);
        preview_text.set_bottom_margin(8);
        let preview_text_scroll = scrolled(&preview_text);
        let preview_stack = gtk::Stack::new();
        preview_stack.add_named(&preview_image, "imagen");
        preview_stack.add_named(&preview_text_scroll, "texto");
        let preview = gtk::Frame::new(None);
        preview.style_context().add_class("preview");
        preview.add(&preview_stack);
        preview.set_margin_start(10);
        preview.set_margin_end(10);
        preview.set_margin_top(6);
        preview.set_margin_bottom(6);
        preview.set_no_show_all(true);
        preview_stack.show_all();
        let overlay = gtk::Overlay::new();
        overlay.add(&list_scroll);
        overlay.add_overlay(&preview);
        clip_page.pack_start(&overlay, true, true, 0);
        let clip_foot = gtk::Stack::new();
        clip_foot.add_named(&key_hints(), "teclas");
        clip_foot.add_named(&clip_status, "texto");
        clip_page.pack_start(&foot(&clip_foot), false, false, 0);
        stack.add_named(&clip_page, Mode::Clipboard.page());

        // ---------- Página: emoji ----------
        let emoji_page = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let cats_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        cats_row.set_margin_start(8);
        cats_row.set_margin_end(8);
        cats_row.set_margin_top(8);
        let cats_box = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        let recent = gtk::RadioButton::with_label("🕘");
        recent.set_tooltip_text(Some(tr("Recientes")));
        let favs = gtk::RadioButton::with_label_from_widget(&recent, "★");
        favs.set_tooltip_text(Some(tr("Favoritos (Ctrl+S sobre un emoji)")));
        let mut emoji_cats = vec![recent.clone(), favs];
        for (_, icon, name) in emoji::GROUPS {
            let b = gtk::RadioButton::with_label_from_widget(&recent, icon);
            b.set_tooltip_text(Some(tr(name)));
            emoji_cats.push(b);
        }
        for b in &emoji_cats {
            b.set_mode(false);
            b.style_context().add_class("cat-btn");
            cats_box.pack_start(b, false, false, 0);
        }
        cats_row.pack_start(&hscroll(&cats_box), true, true, 0);
        let tone_btn = gtk::Button::with_label(emoji::TONES[(cfg.skin_tone as usize).min(5)]);
        tone_btn.set_tooltip_text(Some(tr("Tono de piel")));
        tone_btn.style_context().add_class("cat-btn");
        cats_row.pack_end(&tone_btn, false, false, 0);
        emoji_page.pack_start(&cats_row, false, false, 0);
        let emoji_flow = new_flow();
        let emoji_scroll = scrolled(&emoji_flow);
        emoji_flow.set_vadjustment(&emoji_scroll.vadjustment());
        let emoji_info = status_label();
        emoji_page.pack_start(&emoji_scroll, true, true, 0);
        emoji_page.pack_start(&foot(&emoji_info), false, false, 0);
        stack.add_named(&emoji_page, Mode::Emoji.page());

        // ---------- Página: caracteres ----------
        let char_page = gtk::Box::new(gtk::Orientation::Vertical, 6);
        // Bloques: un popover con la lista, dentro de la ventana. (Un GtkComboBox con una lista
        // tan larga abre un menú de todo el alto de la pantalla, con un hueco arriba.)
        let char_list = gtk::ListBox::new();
        let block_names = std::iter::once(format!("🕘 {}", tr("Recientes"))).chain(
            chars::BLOCKS
                .iter()
                .map(|(name, start, _)| format!("{}  ·  U+{start:04X}", tr(name))),
        );
        for text in block_names {
            let l = gtk::Label::new(Some(&text));
            l.set_xalign(0.0);
            char_list.add(&l);
        }
        char_list.style_context().add_class("blocks");
        let char_list_scroll = scrolled(&char_list);
        char_list_scroll.show_all();
        let char_btn = gtk::MenuButton::new();
        let pop = gtk::Popover::new(Some(&char_btn));
        pop.add(&char_list_scroll);
        char_btn.set_popover(Some(&pop));
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let char_btn_label = gtk::Label::new(None);
        content.pack_start(&char_btn_label, false, false, 0);
        let arrow = gtk::Image::from_icon_name(Some("pan-down-symbolic"), gtk::IconSize::Menu);
        content.pack_end(&arrow, false, false, 0);
        char_btn.add(&content);
        char_btn.set_margin_start(8);
        char_btn.set_margin_end(8);
        char_btn.set_margin_top(9);
        char_page.pack_start(&char_btn, false, false, 0);
        let char_recent = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        char_recent.set_margin_start(8);
        char_recent.set_margin_end(8);
        char_recent.set_no_show_all(true);
        char_page.pack_start(&char_recent, false, false, 0);
        let char_flow = new_flow();
        let char_scroll = scrolled(&char_flow);
        char_flow.set_vadjustment(&char_scroll.vadjustment());
        let char_info = status_label();
        char_info.set_selectable(false);
        char_page.pack_start(&char_scroll, true, true, 0);
        char_page.pack_start(&foot(&char_info), false, false, 0);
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
            origin: Cell::new(None),
            last_sound: Cell::new(None),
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
            clip_foot,
            kind_chips,
            chip_scroll,
            pin_chip,
            thumbs: RefCell::new(HashMap::new()),
            preview,
            preview_stack,
            preview_image,
            preview_text,
            css: provider,
            dark: Cell::new(false),
            config_monitor: RefCell::new(None),
            reload_pending: Cell::new(false),
            prefs: RefCell::new(None),
            capturing: Cell::new(None),
            tray: RefCell::new(None),
            emoji_flow,
            emoji_scroll,
            emoji_cats,
            emoji_group: Cell::new(-1),
            tone_btn,
            emoji_shown: RefCell::new(vec![]),
            emoji_info,
            char_flow,
            char_scroll,
            char_btn,
            char_btn_label,
            char_list,
            char_block: Cell::new(2),
            char_recent,
            char_shown: RefCell::new(vec![]),
            char_info,
        });
        app.apply_theme_css();
        app.watch_theme();
        app.watch_config();
        let tray_on = app.cfg.borrow().show_tray_icon;
        app.set_tray(tray_on);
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
        let clear = add(tr("Limpiar historial (conserva fijados y etiquetados)"));
        let clear_all = add(tr("Borrar TODO el historial…"));
        let prefs = add(tr("Preferencias…"));
        let config = add(tr("Abrir config.toml"));
        let about = add(&trf!("Acerca de {}", crate::APP_NAME));
        let quit = add(&trf!("Salir de {}", crate::APP_NAME));
        vb.show_all();
        pop.add(&vb);
        self.menu_btn.set_popover(Some(&pop));

        clear.connect_clicked(weak!(self, app, |_| {
            app.db.clear(false);
            app.refresh_clipboard();
            if let Some(p) = app.menu_btn.popover() {
                p.popdown()
            }
        }));
        clear_all.connect_clicked(weak!(self, app, |b| {
            // Dos pasos, sin diálogos (un diálogo haría perder el foco y cerrar la ventana).
            let confirm = tr("¿Seguro? Haz clic otra vez para borrar todo");
            if b.label().is_some_and(|l| l == confirm) {
                app.db.clear(true);
                app.refresh_clipboard();
                b.set_label(tr("Borrar TODO el historial…"));
                if let Some(p) = app.menu_btn.popover() {
                    p.popdown()
                }
            } else {
                b.set_label(confirm);
            }
        }));
        prefs.connect_clicked(weak!(self, app, |_| {
            if let Some(p) = app.menu_btn.popover() {
                p.popdown()
            }
            app.show_preferences(None);
        }));
        about.connect_clicked(weak!(self, app, |_| {
            if let Some(p) = app.menu_btn.popover() {
                p.popdown()
            }
            app.show_preferences(Some("acerca"));
        }));
        config.connect_clicked(weak!(self, app, |_| {
            app.hide();
            app.open_config();
        }));
        quit.connect_clicked(weak!(self, app, |_| app.gtk_app.quit()));
    }

    /// Reinicia Canela (para aplicar el idioma): lanza una instancia nueva que espera a que esta
    /// suelta su nombre en D-Bus (ver `main`) y luego se cierra. Con `prefs`, la nueva vuelve a
    /// abrir las preferencias.
    pub fn restart(&self, prefs: bool) {
        // Si se reinstaló mientras corría, /proc/self/exe termina en « (deleted)».
        let Some(exe) =
            crate::shortcuts::current_exe().map(|e| e.trim_end_matches(" (deleted)").to_string())
        else {
            return;
        };
        let mut cmd = std::process::Command::new(exe);
        cmd.arg(crate::AFTER_RESTART);
        if prefs {
            cmd.args(["--preferences", "general"]);
        }
        match cmd.spawn() {
            Ok(_) => {
                crate::debug!("reinicio: instancia nueva lanzada");
                self.gtk_app.quit();
            }
            Err(e) => crate::debug!("reinicio: no se pudo lanzar ({e})"),
        }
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
            if !app.cfg.borrow().hide_on_focus_out
                || app.shown_at.get().elapsed() <= Duration::from_millis(300)
            {
                return glib::Propagation::Proceed;
            }
            // Se decide un instante después: al abrir un menú el foco va y vuelve (ADR-022).
            let w = Rc::downgrade(&app);
            glib::timeout_add_local_once(Duration::from_millis(120), move || {
                let Some(app) = w.upgrade() else { return };
                let menu_open = [&app.menu_btn, &app.char_btn]
                    .iter()
                    .any(|b| b.popover().is_some_and(|p| p.is_visible()));
                if !menu_open && !app.window.is_active() {
                    app.hide();
                }
            });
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
        for (i, c) in self.kind_chips.iter().enumerate() {
            c.connect_toggled(weak!(self, app, |c| {
                if c.is_active() && !app.syncing.get() {
                    app.filter_kind.set(i);
                    app.refresh_clipboard();
                }
            }));
        }
        self.pin_chip.connect_toggled(weak!(self, app, |c| {
            if !app.syncing.get() {
                app.pinned_only.set(c.is_active());
                app.refresh_clipboard();
            }
        }));
        self.list
            .connect_row_activated(weak!(self, app, |_, row| app
                .activate_clip(row.index() as usize, false)));
        // Clic derecho → menú del elemento. Va en la ListBox: las filas (ListBoxRow) no tienen
        // ventana propia y no reciben eventos de botón (por eso el menú nunca se abría en la 0.1.0).
        let w = Rc::downgrade(self);
        self.list.connect_button_press_event(move |list, ev| {
            if ev.button() != 3 {
                return glib::Propagation::Proceed;
            }
            if let (Some(app), Some(row)) = (w.upgrade(), list.row_at_y(ev.position().1 as i32)) {
                list.select_row(Some(&row));
                app.show_row_menu(&row);
            }
            glib::Propagation::Stop
        });

        // Emoji
        for (i, b) in self.emoji_cats.iter().enumerate() {
            b.connect_toggled(weak!(self, app, |b| {
                if b.is_active() && !app.syncing.get() {
                    app.emoji_group.set(emoji_page::cat_group(i));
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
        self.char_list
            .connect_row_activated(weak!(self, app, |_, row| {
                if let Some(p) = app.char_btn.popover() {
                    p.popdown();
                }
                app.set_char_block(row.index() as usize);
            }));
        if let Some(p) = self.char_btn.popover() {
            p.connect_show(weak!(self, app, |_| app.open_char_blocks()));
            p.connect_closed(weak!(self, app, |_| app.search.grab_focus()));
        }
        self.show_block_name();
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
            self.leave();
            return;
        }
        self.show(mode);
    }

    pub fn show(self: &Rc<Self>, mode: Mode) {
        if !self.window.is_visible() {
            self.origin.set(x11::active_window());
        }
        self.syncing.set(true);
        self.search.set_text("");
        self.syncing.set(false);
        self.set_mode(mode);
        self.present();
    }

    /// Sonido de evento del tema de sonido del sistema (6.6), si el usuario lo activó.
    /// `canberra.enable=1`: la opción es explícita de Canela, así que suena aunque los sonidos
    /// de eventos del sistema estén apagados.
    pub fn play_sound(&self, id: &str, description: &str) {
        if !self.cfg.borrow().sounds || glib::find_program_in_path("canberra-gtk-play").is_none() {
            return;
        }
        if self
            .last_sound
            .get()
            .is_some_and(|t| t.elapsed() < Duration::from_millis(150))
        {
            return;
        }
        self.last_sound.set(Some(Instant::now()));
        let args = [
            "canberra-gtk-play",
            "-i",
            id,
            "-d",
            description,
            "--property=canberra.enable=1",
        ];
        let argv: Vec<&std::ffi::OsStr> = args.iter().map(std::ffi::OsStr::new).collect();
        let r = gio::Subprocess::newv(&argv, gio::SubprocessFlags::STDERR_SILENCE);
        crate::debug!(
            "sonido: {id} ({})",
            if r.is_ok() { "ok" } else { "no se pudo lanzar" }
        );
    }

    pub fn hide(&self) {
        self.preview.hide();
        self.window.hide();
    }

    /// Devuelve el foco a la ventana de origen y cierra. Ese orden importa (ADR-029): si Canela se
    /// cierra teniendo el foco, Muffin se lo da a la ventana que está más arriba; con una «siempre
    /// encima» (un video flotante), sería esa, y pedirle el cambio después no es fiable.
    fn leave(&self) {
        if let Some(win) = self.origin.get().filter(|w| x11::is_viewable(*w)) {
            let time = self
                .window
                .window()
                .and_then(|w| w.downcast::<gdkx11::X11Window>().ok())
                .map_or(0, |w| gdkx11::functions::x11_get_server_time(&w));
            x11::activate_window(win, time);
            // Suele tardar 1-5 ms; con tope, para no dejar Canela abierta si no responde.
            let start = Instant::now();
            while x11::active_window() != Some(win) && start.elapsed() < Duration::from_millis(150)
            {
                std::thread::sleep(Duration::from_millis(2));
            }
            crate::debug!(
                "origen: {win:#x}, foco devuelto = {} ({} ms)",
                x11::active_window() == Some(win),
                start.elapsed().as_millis()
            );
        }
        self.hide();
    }

    fn position(&self) -> Option<(i32, i32)> {
        let cfg = self.cfg.borrow();
        let display = gdk::Display::default()?;
        let pointer = display.default_seat()?.pointer()?;
        let (_, px, py) = pointer.position();
        // monitor_at_point, si el punto cae en un hueco entre monitores, no devuelve el más
        // cercano: se elige a mano (ver `nearest_rect`).
        let monitors: Vec<gdk::Monitor> = (0..display.n_monitors())
            .filter_map(|i| display.monitor(i))
            .collect();
        let rects: Vec<_> = monitors
            .iter()
            .map(|m| {
                let g = m.geometry();
                (g.x(), g.y(), g.width(), g.height())
            })
            .collect();
        let area_at = |x: i32, y: i32| -> Option<(i32, i32, i32, i32)> {
            let a = monitors.get(nearest_rect((x, y), &rects)?)?.workarea();
            Some((a.x(), a.y(), a.width(), a.height()))
        };
        // 6.3: junto al cursor de texto de la app activa, si se puede saber (si no, el puntero).
        if cfg.open_at == "caret"
            && let Some(c) = crate::caret::position()
        {
            let pos = crate::caret::place_below(c, area_at(c.0, c.1)?, (cfg.width, cfg.height));
            crate::debug!("posición: cursor de texto {c:?}, ventana {pos:?}");
            return Some(pos);
        }
        let area = monitors.get(nearest_rect((px, py), &rects)?)?.workarea();
        let pos = place(
            (px, py),
            (area.x(), area.y(), area.width(), area.height()),
            (cfg.width, cfg.height),
            cfg.open_at == "center",
        );
        crate::debug!(
            "posición: puntero ({px}, {py}), área ({}, {}) {}×{}, ventana {:?}",
            area.x(),
            area.y(),
            area.width(),
            area.height(),
            pos
        );
        Some(pos)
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
        if let Some(gw) = self.window.window()
            && let Ok(xw) = gw.downcast::<gdkx11::X11Window>()
        {
            let t = gdkx11::functions::x11_get_server_time(&xw);
            self.window.present_with_time(t);
            x11::activate_window(xw.xid() as u32, t);
            done = true;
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
            Mode::Clipboard => tr("Buscar en el historial…"),
            Mode::Emoji => tr("Buscar emoji (español o inglés)…"),
            Mode::Chars => tr("Buscar por nombre o código (U+00E9)…"),
        }));
        if mode == Mode::Emoji
            && self.emoji_group.get() == -1
            && self.db.recents("emoji").is_empty()
        {
            // Sin recientes: favoritos si hay, si no la primera categoría.
            let favs = !self.db.favorites("emoji").is_empty();
            self.select_emoji_cat(if favs { 1 } else { 2 });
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
        self.tray_incognito(on);
        self.syncing.set(true);
        self.incog_btn.set_active(on);
        self.syncing.set(false);
        let n = gio::Notification::new(if on {
            tr("Modo incógnito activado")
        } else {
            tr("Modo incógnito desactivado")
        });
        n.set_body(Some(if on {
            tr("Lo que copies no se guardará en el historial.")
        } else {
            tr("El historial vuelve a guardar lo que copies.")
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
        self.leave();
        let cfg = self.cfg.borrow();
        if paste && cfg.auto_paste {
            let classes = cfg.terminal_classes.clone();
            let key = cfg.terminal_paste.clone();
            let origin = self.origin.get();
            let delay = Duration::from_millis(cfg.paste_delay_ms);
            glib::MainContext::default().spawn_local(async move {
                glib::timeout_future(delay).await;
                // El cambio de foco es asíncrono: darle hasta medio segundo más.
                for _ in 0..20 {
                    if origin.is_none() || x11::active_window() == origin {
                        break;
                    }
                    glib::timeout_future(Duration::from_millis(25)).await;
                }
                if x11::active_window() != origin && origin.is_some_and(x11::is_viewable) {
                    // Mejor no pegar que escribir en otra ventana; lo elegido ya está copiado.
                    crate::debug!("pegar: el foco no volvió a la ventana de origen; no se pega");
                    return;
                }
                let terminal = x11::active_is_terminal(&classes);
                // Muchas terminales (xterm, urxvt, kitty) pegan con Shift+Insert la selección
                // primaria, no el portapapeles: se pone el mismo texto en las dos.
                if terminal
                    && key == "shift+insert"
                    && let Some(text) = Self::clipboard().wait_for_text()
                {
                    gtk::Clipboard::get(&gdk::SELECTION_PRIMARY).set_text(&text);
                }
                if let Err(e) = x11::send_paste(terminal, &key) {
                    eprintln!("no se pudo pegar: {e}");
                }
            });
        }
    }

    fn clipboard() -> gtk::Clipboard {
        gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD)
    }
}

#[cfg(test)]
mod tests {
    use super::place;

    // Disposición real de Abel (xrandr): izquierda 1366×768+0+259, centro 1920×1080+1366+81,
    // derecha 1920×1080+3286+0. Ventana por defecto 440×540.
    const IZQ: (i32, i32, i32, i32) = (0, 259, 1366, 768);
    const CENTRO: (i32, i32, i32, i32) = (1366, 81, 1920, 1080);
    const DER: (i32, i32, i32, i32) = (3286, 0, 1920, 1080);
    const VENTANA: (i32, i32) = (440, 540);

    fn dentro(pos: (i32, i32), a: (i32, i32, i32, i32)) -> bool {
        pos.0 >= a.0
            && pos.1 >= a.1
            && pos.0 + VENTANA.0 <= a.0 + a.2
            && pos.1 + VENTANA.1 <= a.1 + a.3
    }

    #[test]
    fn monitor_del_puntero_o_el_mas_cercano() {
        use super::nearest_rect;
        let m = [CENTRO, DER, IZQ];
        assert_eq!(nearest_rect((2000, 500), &m), Some(0));
        assert_eq!(nearest_rect((3286, 0), &m), Some(1));
        assert_eq!(nearest_rect((0, 259), &m), Some(2));
        // Huecos: abajo a la derecha → derecha; arriba a la izquierda → izquierda.
        assert_eq!(nearest_rect((5205, 1160), &m), Some(1));
        assert_eq!(nearest_rect((100, 0), &m), Some(2));
        assert_eq!(nearest_rect((1365, 1160), &m), Some(0));
        assert_eq!(nearest_rect((0, 0), &[]), None);
    }

    #[test]
    fn junto_al_puntero() {
        assert_eq!(place((2000, 400), CENTRO, VENTANA, false), (1976, 376));
    }

    #[test]
    fn nunca_se_sale_del_monitor() {
        for (a, puntos) in [
            (
                IZQ,
                [(0, 259), (1365, 1026), (1365, 259), (0, 1026), (683, 640)],
            ),
            (
                CENTRO,
                [
                    (1366, 81),
                    (3285, 1160),
                    (3285, 81),
                    (1366, 1160),
                    (2300, 600),
                ],
            ),
            (
                DER,
                [
                    (3286, 0),
                    (5205, 1079),
                    (5205, 0),
                    (3286, 1079),
                    (4200, 500),
                ],
            ),
        ] {
            for p in puntos {
                let pos = place(p, a, VENTANA, false);
                assert!(dentro(pos, a), "puntero {p:?} → {pos:?} se sale de {a:?}");
            }
        }
    }

    #[test]
    fn esquina_inferior_derecha_pega_al_borde() {
        assert_eq!(
            place((5205, 1079), DER, VENTANA, false),
            (5206 - 440, 1080 - 540)
        );
    }

    #[test]
    fn centrada() {
        let (x, y) = place((4000, 900), DER, VENTANA, true);
        assert_eq!(x, 3286 + (1920 - 440) / 2);
        assert_eq!(y, (1080 - 540) / 3);
        assert!(dentro((x, y), DER));
    }

    #[test]
    fn monitor_mas_chico_que_la_ventana() {
        // Ventana más alta que el área: se alinea arriba (no queda con y negativa ni fuera).
        assert_eq!(
            place((50, 300), (0, 259, 1366, 400), VENTANA, false),
            (26, 259)
        );
    }
}
