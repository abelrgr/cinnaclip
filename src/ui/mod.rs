//! Popup window. This file has the `App` struct, the construction of the window, the signals
//! and show/hide. Each tab lives in its own submodule.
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

/// (name, color for light themes, color for dark themes). Both variants have at least 3:1
/// contrast with the list background of the Mint themes (see `theme::tests`).
pub const TAG_COLORS: [(&str, &str, &str); 9] = [
    ("Red", "#c01c28", "#ff7b72"),
    ("Orange", "#c64600", "#ffa348"),
    ("Yellow", "#946800", "#f8e45c"),
    ("Green", "#1f8a4c", "#57e389"),
    ("Blue", "#1c71d8", "#78aeed"),
    ("Purple", "#813d9c", "#dc8add"),
    ("Pink", "#c2337a", "#f59cc5"),
    ("Brown", "#865e3c", "#cdab8f"),
    ("Gray", "#6e6d72", "#c0bfbc"),
];

/// Window tabs: (icon, name). Without names (`show_tab_labels = false`) only the icon is left.
pub(crate) const TABS: [(&str, &str); 3] = [
    ("edit-paste-symbolic", "Clipboard"),
    ("face-smile-symbolic", "Emoji"),
    ("accessories-character-map-symbolic", "Characters"),
];

pub(crate) const CLIP_HINT: &str =
    "Enter copy · Ctrl+Enter action · ⇧Enter text · Ctrl+S pin · Ctrl+` tag · Del delete";

pub struct App {
    pub gtk_app: gtk::Application,
    pub db: Db,
    pub cfg: RefCell<Config>,
    pub incognito: Cell<bool>,
    pub ignore_next: RefCell<Option<String>>,
    pub window: gtk::Window,
    mode: Cell<Mode>,
    shown_at: Cell<Instant>,
    /// Window that was active when opening: closing goes back to it and pasting goes there
    /// (ADR-029).
    origin: Cell<Option<u32>>,
    /// Last sound (6.6): copies in quick succession don't cascade sounds.
    last_sound: Cell<Option<Instant>>,
    alt_alone: Cell<bool>,
    syncing: Cell<bool>,
    tabs: Vec<gtk::RadioButton>,
    stack: gtk::Stack,
    search: gtk::SearchEntry,
    incog_btn: gtk::ToggleButton,
    menu_btn: gtk::MenuButton,
    // Clipboard
    list: gtk::ListBox,
    list_scroll: gtk::ScrolledWindow,
    items: RefCell<Vec<Item>>,
    filter_kind: Cell<usize>,
    filter_tag: Cell<Option<u8>>,
    pinned_only: Cell<bool>,
    clip_status: gtk::Label,
    /// Clipboard footer: the keys or, if there is something to say, `clip_status`.
    clip_foot: gtk::Stack,
    /// Filter buttons: one per `KIND_CYCLE` entry and the pinned one.
    kind_chips: Vec<gtk::RadioButton>,
    chip_scroll: gtk::ScrolledWindow,
    pin_chip: gtk::ToggleButton,
    /// Thumbnails by (id, monitor scale): on HiDPI they are loaded at twice the resolution.
    thumbs: RefCell<HashMap<(i64, i32), Pixbuf>>,
    preview: gtk::Frame,
    preview_stack: gtk::Stack,
    preview_image: gtk::Image,
    preview_text: gtk::TextView,
    /// CSS of the window (reloaded if the theme changes) and whether the current theme is dark.
    css: gtk::CssProvider,
    dark: Cell<bool>,
    /// Watch on config.toml (3.2); it has to be kept or it stops notifying.
    config_monitor: RefCell<Option<gio::FileMonitor>>,
    reload_pending: Cell<bool>,
    /// Preferences window, if it is open (3.1).
    prefs: RefCell<Option<Prefs>>,
    /// Shortcut (index in `shortcuts::SHORTCUTS`) waiting for a new combination (3.3).
    capturing: Cell<Option<usize>>,
    /// Shortcuts requested directly to X, outside Cinnamon (ADR-035).
    grabs: RefCell<Option<crate::grab::Grabs>>,
    /// Panel icon (4.1), if it is on.
    tray: RefCell<Option<ksni::blocking::Handle<tray::CinnaClipTray>>>,
    // Emoji
    emoji_flow: gtk::FlowBox,
    emoji_scroll: gtk::ScrolledWindow,
    emoji_cats: Vec<gtk::RadioButton>,
    emoji_group: Cell<i32>,
    tone_btn: gtk::Button,
    emoji_shown: RefCell<Vec<&'static Emoji>>,
    emoji_info: gtk::Label,
    // Characters
    char_flow: gtk::FlowBox,
    char_scroll: gtk::ScrolledWindow,
    /// Block list: the button, its text and the list it opens.
    char_btn: gtk::MenuButton,
    char_btn_label: gtk::Label,
    char_list: gtk::ListBox,
    /// Row chosen in `char_list`: 0 = recent; n = `chars::BLOCKS[n - 1]`.
    char_block: Cell<usize>,
    /// Fixed row with the last characters used (`RECENT_CHARS`), above the grid.
    char_recent: gtk::Box,
    char_shown: RefCell<Vec<char>>,
    /// Right click on the emoji and character grids (GTK3 doesn't keep them alive by itself).
    gestures: RefCell<Vec<gtk::GestureMultiPress>>,
    char_info: gtk::Label,
}

/// Open preferences window: the window, its pages and the first control of each one.
#[derive(Clone)]
pub(crate) struct Prefs {
    window: gtk::Window,
    stack: gtk::Stack,
    first: HashMap<String, gtk::Widget>,
    actions: prefs::ActionsPage,
}

/// Clones a weak reference to the App into a signal closure.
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

/// Menu of an item (right click, Menu key, Shift+F10): a popover next to `rel` with a column of
/// buttons. It is destroyed when closed: the buttons keep a reference to it (to close it) and that
/// cycle isn't freed by itself (~120 KB per opening measured).
pub(super) fn item_menu(rel: &impl IsA<gtk::Widget>) -> (gtk::Popover, gtk::Box) {
    let pop = gtk::Popover::new(Some(rel));
    pop.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || unsafe { p.destroy() });
    });
    let vb = gtk::Box::new(gtk::Orientation::Vertical, 2);
    vb.set_margin_start(6);
    vb.set_margin_end(6);
    vb.set_margin_top(6);
    vb.set_margin_bottom(6);
    pop.add(&vb);
    (pop, vb)
}

/// Entry of `item_menu`: closes the menu and runs `f`.
pub(super) fn menu_entry(
    vb: &gtk::Box,
    pop: &gtk::Popover,
    label: &str,
    f: impl Fn() + 'static,
) -> gtk::Button {
    let b = gtk::Button::with_label(label);
    b.set_relief(gtk::ReliefStyle::None);
    if let Some(l) = b.child().and_then(|c| c.downcast::<gtk::Label>().ok()) {
        l.set_xalign(0.0);
    }
    let p = pop.clone();
    b.connect_clicked(move |_| {
        p.popdown();
        f();
    });
    vb.pack_start(&b, false, false, 0);
    b
}

/// Opens `pop` with the focus on its first button, so that it can be used by keyboard.
pub(super) fn open_menu(pop: &gtk::Popover, vb: &gtk::Box) {
    pop.show_all();
    pop.popup();
    if let Some(first) = vb.children().first() {
        first.grab_focus();
    }
}

mod chars_page;
mod clipboard;
mod emoji_page;
mod icons;
mod keys;
mod prefs;
mod theme;
mod tray;

/// "Mint native" style (ADR-026): every color comes from the theme (`@theme_…`), so it follows
/// light, dark and the accent color. scripts/themes/contrast.py reads opacities and mixes from
/// here.
const CSS: &str = r#"
.cinnaclip-window { background: @theme_base_color; }
.cinnaclip-window.rounded { background: transparent; }
.cinnaclip-root { background: @theme_base_color; border: 1px solid alpha(@theme_fg_color, 0.25); }
.rounded .cinnaclip-root { border-radius: 10px; }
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
.cinnaclip-root undershoot, .cinnaclip-root overshoot, .cinnaclip-prefs undershoot, .cinnaclip-prefs overshoot { background: none; }
.preview { background: @theme_base_color; border-radius: 6px; box-shadow: 0 2px 10px alpha(black, 0.35); }
.blocks label { padding: 7px 10px; }
.incog:checked { background: #c01c28; color: white; }
/* Preferences: each group is a card and each option, a row with its divider line. */
.card { background: @theme_base_color; color: @theme_text_color; border: 1px solid alpha(@theme_fg_color, 0.15); border-radius: 10px; }
.set-row { padding: 9px 16px; min-height: 34px; }
.set-row.sep { border-top: 1px solid alpha(@theme_fg_color, 0.12); }
.page-title { font-size: 20px; }
.prefs-nav { background: @theme_base_color; padding: 10px 8px; }
.prefs-nav row { border-radius: 8px; padding: 9px 12px; margin-bottom: 2px; }
"#;
/* The tag colors (.tag-N) are added in theme::css, depending on a light or dark theme. */

/// Where to open the window (GDK logical coordinates). `area` is the work area
/// (x, y, width, height) of the pointer's monitor. Next to the pointer (or centered, slightly
/// high), without leaving the area; if the window doesn't fit, it is aligned to the top left of
/// the area.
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

/// Index of the rectangle (x, y, width, height) that contains the point, or the closest one to it.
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

/// Tabs with icon and name, or just the icon (the name becomes the tooltip).
fn set_tab_labels(tabs: &[gtk::RadioButton], with_names: bool) {
    for (t, (_, name)) in tabs.iter().zip(TABS) {
        // The content of each tab is a box [icon, name] (see `App::new`).
        let content = t.child().and_then(|c| c.downcast::<gtk::Box>().ok());
        if let Some(label) = content.and_then(|b| b.children().pop()) {
            label.set_visible(with_names);
        }
        t.set_tooltip_text((!with_names).then(|| tr(name)));
    }
}

/// Row that scrolls sideways if it doesn't fit, without a bar: so it imposes no window width.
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

/// Footer of a page: the bar with the theme's background color.
fn foot<W: IsA<gtk::Widget>>(child: &W) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    b.style_context().add_class("foot");
    b.pack_start(child, true, true, 0);
    b
}

/// The main clipboard keys; the rest, in the tooltip.
fn key_hints() -> gtk::ScrolledWindow {
    let hb = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    for (key, what) in [
        ("Enter", tr("paste")),
        ("Ctrl+Enter", tr("action")),
        (tr("Space"), tr("view")),
        ("Ctrl+S", tr("pin")),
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
        let db = Db::open().expect("could not open the database");

        let provider = gtk::CssProvider::new();
        if let Some(screen) = gdk::Screen::default() {
            gtk::StyleContext::add_provider_for_screen(
                &screen,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        // ---------- Window ----------
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_application(Some(gtk_app));
        window.set_title(crate::APP_NAME);
        window.set_icon_name(Some(icons::app()));
        window.set_decorated(false);
        window.set_skip_taskbar_hint(true);
        window.set_skip_pager_hint(true);
        window.set_keep_above(true);
        window.set_default_size(cfg.width, cfg.height);
        window.style_context().add_class("cinnaclip-window");
        // Rounded corners only with compositing (Cinnamon always has it): without it, the
        // transparent part would look black.
        if let Some(screen) = gdk::Screen::default()
            && screen.is_composited()
            && let Some(visual) = screen.rgba_visual()
        {
            window.set_visual(Some(&visual));
            window.style_context().add_class("rounded");
        }
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.style_context().add_class("cinnaclip-root");
        window.add(&root);

        // ---------- Header: search box, incognito and menu; below, the tabs ----------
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
        menu_btn.set_tooltip_text(Some(tr("Menu")));
        let incog_btn = gtk::ToggleButton::new();
        incog_btn.set_relief(gtk::ReliefStyle::None);
        incog_btn.set_image(Some(&gtk::Image::from_icon_name(
            Some("view-conceal-symbolic"),
            gtk::IconSize::Button,
        )));
        incog_btn.style_context().add_class("incog");
        incog_btn.set_tooltip_text(Some(tr(
            "Incognito mode: don't save what you copy (Super+Ctrl+Shift+V)",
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
                l.set_no_show_all(true); // shown or hidden by `set_tab_labels`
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

        // ---------- Page: clipboard ----------
        let clip_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        // Filters in view: one type (like Ctrl+Tab) and, separately, pinned only (like Alt).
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
                c.set_label(k.map_or(tr("All"), Kind::label));
                c.set_mode(false);
                c.set_can_focus(false); // the focus stays in the search box
                c.set_tooltip_text(Some(tr("Filter by type (Ctrl+Tab)")));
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
        pin_chip.set_tooltip_text(Some(tr("Pinned only (Alt)")));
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
            "Nothing here yet.\nCopy something and it will show up in this list.",
        )));
        empty.set_justify(gtk::Justification::Center);
        empty.style_context().add_class("dim-label");
        empty.show();
        list.set_placeholder(Some(&empty));
        let list_scroll = scrolled(&list);
        list.set_adjustment(Some(&list_scroll.vadjustment()));
        let clip_status = status_label();
        // Large preview (6.4): a layer over the list, visible while Space is held.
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
        preview_stack.add_named(&preview_image, "image");
        preview_stack.add_named(&preview_text_scroll, "text");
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
        clip_foot.add_named(&key_hints(), "keys");
        clip_foot.add_named(&clip_status, "text");
        clip_page.pack_start(&foot(&clip_foot), false, false, 0);
        stack.add_named(&clip_page, Mode::Clipboard.page());

        // ---------- Page: emoji ----------
        let emoji_page = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let cats_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        cats_row.set_margin_start(8);
        cats_row.set_margin_end(8);
        cats_row.set_margin_top(8);
        let cats_box = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        let recent = gtk::RadioButton::with_label("🕘");
        recent.set_tooltip_text(Some(tr("Recent")));
        let favs = gtk::RadioButton::with_label_from_widget(&recent, "★");
        favs.set_tooltip_text(Some(tr("Favorites (Ctrl+S on an emoji)")));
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
        tone_btn.set_tooltip_text(Some(tr("Skin tone")));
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

        // ---------- Page: characters ----------
        let char_page = gtk::Box::new(gtk::Orientation::Vertical, 6);
        // Blocks: a popover with the list, inside the window. (A GtkComboBox with such a long list
        // opens a menu as tall as the screen, with a gap at the top.)
        let char_list = gtk::ListBox::new();
        let block_names = [
            format!("🕘 {}", tr("Recent")),
            format!("★ {}", tr("Favorites")),
        ]
        .into_iter()
        .chain(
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
            grabs: RefCell::new(None),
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
            char_block: Cell::new(chars_page::FIRST_BLOCK + 1),
            char_recent,
            char_shown: RefCell::new(vec![]),
            gestures: RefCell::new(vec![]),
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
        let clear = add(tr("Clear history (keeps pinned and tagged items)"));
        let clear_all = add(tr("Delete the WHOLE history…"));
        let prefs = add(tr("Preferences…"));
        let config = add(tr("Open config.toml"));
        let about = add(&trf!("About {}", crate::APP_NAME));
        let quit = add(&trf!("Quit {}", crate::APP_NAME));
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
            // Two steps, no dialogs (a dialog would take the focus and close the window).
            let confirm = tr("Sure? Click again to delete everything");
            if b.label().is_some_and(|l| l == confirm) {
                app.db.clear(true);
                app.refresh_clipboard();
                b.set_label(tr("Delete the WHOLE history…"));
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
            app.show_preferences(Some("about"));
        }));
        config.connect_clicked(weak!(self, app, |_| {
            app.hide();
            app.open_config();
        }));
        quit.connect_clicked(weak!(self, app, |_| app.gtk_app.quit()));
    }

    /// Restarts CinnaClip (to apply the language): launches a new instance that waits for this one to
    /// release its D-Bus name (see `main`) and then quits. With `prefs`, the new one opens the
    /// preferences again.
    pub fn restart(&self, prefs: bool) {
        // If it was reinstalled while running, /proc/self/exe ends in " (deleted)".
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
                crate::debug!("restart: new instance launched");
                self.gtk_app.quit();
            }
            Err(e) => crate::debug!("restart: could not launch ({e})"),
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
            // Decided a moment later: when a menu opens, the focus goes away and comes back
            // (ADR-022).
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
        // The macro doesn't return values, so the keyboard signals are connected by hand.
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

        // Clipboard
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
        // Right click → item menu. It goes on the ListBox: the rows (ListBoxRow) have no window of
        // their own and get no button events (that's why the menu never opened in 0.1.0).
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
                        app.search.set_text(""); // triggers refresh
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
        // Right click → menu of the emoji or character. With a gesture: the FlowBox has no window
        // of its own and gets no button events.
        for (flow, emoji) in [(&self.emoji_flow, true), (&self.char_flow, false)] {
            let g = gtk::GestureMultiPress::new(flow);
            g.set_button(3);
            let w = Rc::downgrade(self);
            let f = flow.clone();
            g.connect_pressed(move |g, _, x, y| {
                let (Some(app), Some(child)) = (w.upgrade(), f.child_at_pos(x as i32, y as i32))
                else {
                    return;
                };
                g.set_state(gtk::EventSequenceState::Claimed);
                f.select_child(&child);
                if emoji {
                    app.show_emoji_menu(&child);
                } else {
                    app.show_char_menu(&child);
                }
            });
            self.gestures.borrow_mut().push(g);
        }

        // Characters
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

    // ---------------- Show / hide ----------------

    /// Opens the window in the given mode, or closes it if it was already open in that mode.
    pub fn toggle(self: &Rc<Self>, mode: Mode) {
        if self.window.is_visible() && self.mode.get() == mode {
            self.leave();
            return;
        }
        self.show(mode);
    }

    /// Outside Cinnamon: listens for the shortcuts (again, if they or the keyboard changed). Returns
    /// those another program already has.
    pub fn start_grabs(self: &Rc<Self>) -> Result<Vec<(String, String)>, String> {
        self.grabs.replace(None); // first release the previous ones, or they would be "taken"
        let w = Rc::downgrade(self);
        let (grabs, taken) = crate::grab::start(&self.cfg.borrow().shortcuts, move |signal| {
            let w = w.clone();
            // In the next turn of the loop: the action may replace the source that is calling.
            glib::idle_add_local_once(move || {
                let Some(app) = w.upgrade() else { return };
                match signal {
                    crate::grab::Signal::Pressed("--clipboard") => app.toggle(Mode::Clipboard),
                    crate::grab::Signal::Pressed("--emoji") => app.toggle(Mode::Emoji),
                    crate::grab::Signal::Pressed("--chars") => app.toggle(Mode::Chars),
                    crate::grab::Signal::Pressed("--incognito") => {
                        app.set_incognito(!app.incognito.get())
                    }
                    crate::grab::Signal::Pressed(_) => {}
                    crate::grab::Signal::KeyboardChanged => {
                        let _ = app.start_grabs();
                    }
                }
            });
        })?;
        *self.grabs.borrow_mut() = Some(grabs);
        Ok(taken)
    }

    pub fn show(self: &Rc<Self>, mode: Mode) {
        if !self.window.is_visible() {
            // With no other window, the window manager may still report ours as the active one.
            let own = self
                .window
                .window()
                .and_then(|w| w.downcast::<gdkx11::X11Window>().ok())
                .map(|w| w.xid() as u32);
            self.origin
                .set(x11::active_window().filter(|w| Some(*w) != own));
        }
        self.syncing.set(true);
        self.search.set_text("");
        self.syncing.set(false);
        self.set_mode(mode);
        self.present();
    }

    /// Event sound from the system sound theme (6.6), if the user turned it on.
    /// `canberra.enable=1`: the option is explicit in CinnaClip, so it plays even if the system's
    /// event sounds are off.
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
            "sound: {id} ({})",
            if r.is_ok() { "ok" } else { "could not launch" }
        );
    }

    pub fn hide(&self) {
        self.preview.hide();
        self.window.hide();
    }

    /// Gives the focus back to the origin window and closes. That order matters (ADR-029): if
    /// CinnaClip closes while it has the focus, Muffin gives it to the topmost window; with an "always
    /// on top" one (a floating video), it would be that one, and asking it to switch afterwards
    /// isn't reliable.
    fn leave(&self) {
        if let Some(win) = self.origin.get().filter(|w| x11::is_viewable(*w)) {
            let time = self
                .window
                .window()
                .and_then(|w| w.downcast::<gdkx11::X11Window>().ok())
                .map_or(0, |w| gdkx11::functions::x11_get_server_time(&w));
            x11::activate_window(win, time);
            // It usually takes 1-5 ms; capped, so CinnaClip doesn't stay open if there is no answer.
            let start = Instant::now();
            while x11::active_window() != Some(win) && start.elapsed() < Duration::from_millis(150)
            {
                std::thread::sleep(Duration::from_millis(2));
            }
            crate::debug!(
                "origin: {win:#x}, focus returned = {} ({} ms)",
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
        // monitor_at_point, if the point falls in a gap between monitors, doesn't return the
        // closest one: it is chosen by hand (see `nearest_rect`).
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
        // 6.3: next to the text cursor of the active app, if it can be known (if not, the pointer).
        if cfg.open_at == "caret"
            && let Some(c) = crate::caret::position()
        {
            let pos = crate::caret::place_below(c, area_at(c.0, c.1)?, (cfg.width, cfg.height));
            crate::debug!("position: text cursor {c:?}, window {pos:?}");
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
            "position: pointer ({px}, {py}), area ({}, {}) {}×{}, window {:?}",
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
            Mode::Clipboard => tr("Search the history…"),
            Mode::Emoji => tr("Search emoji (English or Spanish)…"),
            Mode::Chars => tr("Search by name or code (U+00E9)…"),
        }));
        if mode == Mode::Emoji
            && self.emoji_group.get() == -1
            && self.db.recents("emoji").is_empty()
        {
            // No recents: favorites if there are any, otherwise the first category.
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
            tr("Incognito mode on")
        } else {
            tr("Incognito mode off")
        });
        n.set_body(Some(if on {
            tr("What you copy won't be saved in the history.")
        } else {
            tr("The history saves what you copy again.")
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

    /// Copies, closes and (if enabled) pastes into the previous window.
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
                // The focus change is asynchronous: give it up to half a second more.
                for _ in 0..20 {
                    if origin.is_none() || x11::active_window() == origin {
                        break;
                    }
                    glib::timeout_future(Duration::from_millis(25)).await;
                }
                if x11::active_window() != origin && origin.is_some_and(x11::is_viewable) {
                    // Better not to paste than to type in another window; the chosen item is
                    // already copied.
                    crate::debug!(
                        "paste: the focus did not return to the origin window; not pasting"
                    );
                    return;
                }
                let terminal = x11::active_is_terminal(&classes);
                // With Shift+Insert many terminals (xterm, urxvt, kitty) paste the primary
                // selection, not the clipboard: the same text is put in both.
                if terminal
                    && key == "shift+insert"
                    && let Some(text) = Self::clipboard().wait_for_text()
                {
                    gtk::Clipboard::get(&gdk::SELECTION_PRIMARY).set_text(&text);
                }
                if let Err(e) = x11::send_paste(terminal, &key) {
                    eprintln!("could not paste: {e}");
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

    // Abel's real layout (xrandr): left 1366×768+0+259, center 1920×1080+1366+81,
    // right 1920×1080+3286+0. Default window 440×540.
    const LEFT: (i32, i32, i32, i32) = (0, 259, 1366, 768);
    const CENTER: (i32, i32, i32, i32) = (1366, 81, 1920, 1080);
    const RIGHT: (i32, i32, i32, i32) = (3286, 0, 1920, 1080);
    const WINDOW: (i32, i32) = (440, 540);

    fn inside(pos: (i32, i32), a: (i32, i32, i32, i32)) -> bool {
        pos.0 >= a.0
            && pos.1 >= a.1
            && pos.0 + WINDOW.0 <= a.0 + a.2
            && pos.1 + WINDOW.1 <= a.1 + a.3
    }

    #[test]
    fn pointer_monitor_or_the_closest() {
        use super::nearest_rect;
        let m = [CENTER, RIGHT, LEFT];
        assert_eq!(nearest_rect((2000, 500), &m), Some(0));
        assert_eq!(nearest_rect((3286, 0), &m), Some(1));
        assert_eq!(nearest_rect((0, 259), &m), Some(2));
        // Gaps: bottom right → right; top left → left.
        assert_eq!(nearest_rect((5205, 1160), &m), Some(1));
        assert_eq!(nearest_rect((100, 0), &m), Some(2));
        assert_eq!(nearest_rect((1365, 1160), &m), Some(0));
        assert_eq!(nearest_rect((0, 0), &[]), None);
    }

    #[test]
    fn next_to_the_pointer() {
        assert_eq!(place((2000, 400), CENTER, WINDOW, false), (1976, 376));
    }

    #[test]
    fn never_leaves_the_monitor() {
        for (a, points) in [
            (
                LEFT,
                [(0, 259), (1365, 1026), (1365, 259), (0, 1026), (683, 640)],
            ),
            (
                CENTER,
                [
                    (1366, 81),
                    (3285, 1160),
                    (3285, 81),
                    (1366, 1160),
                    (2300, 600),
                ],
            ),
            (
                RIGHT,
                [
                    (3286, 0),
                    (5205, 1079),
                    (5205, 0),
                    (3286, 1079),
                    (4200, 500),
                ],
            ),
        ] {
            for p in points {
                let pos = place(p, a, WINDOW, false);
                assert!(
                    inside(pos, a),
                    "pointer {p:?} → {pos:?} falls outside {a:?}"
                );
            }
        }
    }

    #[test]
    fn bottom_right_corner_sticks_to_the_edge() {
        assert_eq!(
            place((5205, 1079), RIGHT, WINDOW, false),
            (5206 - 440, 1080 - 540)
        );
    }

    #[test]
    fn centered() {
        let (x, y) = place((4000, 900), RIGHT, WINDOW, true);
        assert_eq!(x, 3286 + (1920 - 440) / 2);
        assert_eq!(y, (1080 - 540) / 3);
        assert!(inside((x, y), RIGHT));
    }

    #[test]
    fn monitor_smaller_than_the_window() {
        // Window taller than the area: aligned to the top (not left with a negative y or outside).
        assert_eq!(
            place((50, 300), (0, 259, 1366, 400), WINDOW, false),
            (26, 259)
        );
    }
}
