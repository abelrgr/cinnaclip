//! Clipboard tab: list, rows, context menu and actions on items.
use super::*;

/// Does the program exist (in the PATH, or at the given path)?
fn program_exists(prog: &str) -> bool {
    glib::find_program_in_path(prog).is_some()
}

/// Writes the item's text to a private temporary file (for the {file} variable).
fn temp_text_file(item: &Item) -> Result<String, String> {
    let dir = glib::user_runtime_dir().join(crate::DIR_NAME);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    // Nobody uses the ones older than a day any more (the directory is emptied on logout, but a
    // session can last for weeks).
    if let Ok(entries) = std::fs::read_dir(&dir) {
        let day = std::time::Duration::from_secs(24 * 3600);
        for e in entries.flatten() {
            let old = e
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.elapsed().ok());
            if e.file_name().to_string_lossy().starts_with("text-") && old.is_some_and(|o| o > day)
            {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let path = dir.join(format!("text-{}.txt", crate::db::now_ms()));
    let text =
        crate::actions::variable("{text}", item.kind, &item.content, None).unwrap_or_default();
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

fn ago(ms: i64) -> String {
    let s = (crate::db::now_ms() - ms) / 1000;
    match s {
        i64::MIN..=44 => tr("now").into(),
        45..=3599 => trf!("{} min ago", (s + 30) / 60),
        3600..=86_399 => trf!("{} h ago", s / 3600),
        _ => trf!("{} d ago", s / 86_400),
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
                trf!("{} files: {}", names.len(), names.join(", "))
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

/// Symbolic icon of the type, with a generic fallback in case the icon theme doesn't have it.
fn kind_image(kind: Kind) -> gtk::Image {
    let icon = gio::ThemedIcon::from_names(&[kind.icon(), "text-x-generic-symbolic"]);
    gtk::Image::from_gicon(&icon, gtk::IconSize::Menu)
}

/// Which row ends up selected when the list is rebuilt.
#[derive(Clone, Copy)]
pub(super) enum Keep {
    /// The last thing copied (the first row that isn't pinned).
    Latest,
    /// The same position (e.g. after deleting).
    Index(usize),
    /// The same item, wherever it ended up (e.g. after pinning it).
    Item(i64),
}

/// Side of the tile (icon or color) of each row.
const TILE: i32 = 34;

/// The type's icon inside its tile.
fn kind_tile(kind: Kind) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    b.set_size_request(TILE, TILE);
    b.set_valign(gtk::Align::Center);
    b.style_context().add_class("tile");
    b.pack_start(&kind_image(kind), true, true, 0);
    b
}

impl App {
    // ---------------- Clipboard ----------------

    pub fn refresh_clipboard(self: &Rc<Self>) {
        self.refresh_clipboard_keep(Keep::Latest);
    }

    pub(super) fn refresh_clipboard_keep(self: &Rc<Self>, keep: Keep) {
        let query = self.search.text().to_string();
        let filter = Filter {
            query: String::new(), // the search is fuzzy (6.5): it is ranked below, not in SQL
            kind: KIND_CYCLE[self.filter_kind.get()],
            tag: self.filter_tag.get(),
            pinned_only: self.pinned_only.get(),
        };
        let mut items = self.db.list(&filter, self.cfg.borrow().max_history + 500);
        crate::db::pinned_first(&mut items);
        if !query.trim().is_empty() {
            // Images have no text to search; files are searched by their readable path.
            items.retain(|i| i.kind != Kind::Image);
            let texts: Vec<String> = items
                .iter()
                .map(|i| {
                    crate::actions::variable("{text}", i.kind, &i.content, None).unwrap_or_default()
                })
                .collect();
            let by_words = self.cfg.borrow().search_mode == "words";
            let order = crate::fuzzy::rank(&query, &texts, by_words);
            let mut slots: Vec<Option<Item>> = items.into_iter().map(Some).collect();
            items = order.into_iter().filter_map(|i| slots[i].take()).collect();
        }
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
        let pick = match keep {
            // With the pinned items on top, opening and pressing Enter still pastes the last thing
            // copied. When searching, the best match.
            Keep::Latest if query.trim().is_empty() => items.iter().position(|i| !i.pinned),
            Keep::Latest => None,
            Keep::Index(i) => Some(i),
            Keep::Item(id) => items.iter().position(|i| i.id == id),
        };
        let pick = pick.unwrap_or(0).min(items.len().saturating_sub(1));
        *self.items.borrow_mut() = items;
        if let Some(r) = self.list.row_at_index(pick as i32) {
            self.list.select_row(Some(&r));
        }
        if matches!(keep, Keep::Latest) {
            self.list_scroll.vadjustment().set_value(0.0);
        }
        // New rows have no position until GTK lays them out, in the next frame.
        let w = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_millis(50), move || {
            if let Some(app) = w.upgrade()
                && let Some(i) = app.selected_index()
            {
                app.select_row(i);
            }
        });
        self.sync_chips();
        self.update_clip_status(None);
    }

    pub(super) fn update_clip_status(&self, message: Option<&str>) {
        let mut parts: Vec<String> = vec![];
        // The type and "pinned only" can already be seen in the filter buttons.
        if let Some(t) = self.filter_tag.get() {
            parts.push(trf!("Tag: {}", tr(TAG_COLORS[t as usize].0)));
        }
        if self.incognito.get() {
            parts.push(tr("🕶 Incognito").into());
        }
        let text = message.map_or_else(|| parts.join(" · "), str::to_string);
        self.clip_status.set_text(&text);
        let child = if text.is_empty() { "keys" } else { "text" };
        self.clip_foot.set_visible_child_name(child);
    }

    /// Sets the filter buttons to match the state (which Ctrl+Tab and Alt also change) and keeps
    /// the active one in view.
    fn sync_chips(&self) {
        let was = self.syncing.replace(true);
        let chip = &self.kind_chips[self.filter_kind.get()];
        chip.set_active(true);
        self.pin_chip.set_active(self.pinned_only.get());
        self.syncing.set(was);
        if let Some((x, _)) = self
            .chip_scroll
            .child()
            .and_then(|v| v.downcast::<gtk::Viewport>().ok())
            .and_then(|v| v.child())
            .and_then(|inner| chip.translate_coordinates(&inner, 0, 0))
        {
            let (x, w) = (x as f64, chip.allocated_width() as f64);
            self.chip_scroll.hadjustment().clamp_page(x, x + w);
        }
    }

    /// Thumbnail of 96×48 logical pixels. At scale N (HiDPI) it is loaded at 96N×48N px and drawn
    /// as a surface of scale N, so it doesn't come out stretched and blurry.
    pub(super) fn thumbnail(&self, item: &Item) -> Option<(Pixbuf, i32)> {
        let scale = self.window.scale_factor().max(1);
        let key = (item.id, scale);
        if let Some(p) = self.thumbs.borrow().get(&key) {
            return Some((p.clone(), scale));
        }
        let p = Pixbuf::from_file_at_scale(&item.content, 96 * scale, 48 * scale, true).ok()?;
        self.thumbs.borrow_mut().insert(key, p.clone());
        Some((p, scale))
    }

    pub(super) fn make_row(self: &Rc<Self>, i: usize, item: &Item) -> gtk::ListBoxRow {
        let row = gtk::ListBoxRow::new();
        let sc = row.style_context();
        sc.add_class("clip-row");
        let hb = gtk::Box::new(gtk::Orientation::Horizontal, 11);
        hb.set_margin_start(9);
        hb.set_margin_end(11);
        hb.set_margin_top(7);
        hb.set_margin_bottom(7);

        let idx = gtk::Label::new(Some(&if i < 10 {
            ((i + 1) % 10).to_string()
        } else {
            " ".into()
        }));
        idx.style_context().add_class("idx");
        hb.pack_end(&idx, false, false, 0);

        let mut subtitle = item.kind.label().to_string();
        let rich = item.rich && self.cfg.borrow().keep_formatting;
        if rich {
            subtitle = trf!("{} with formatting", subtitle);
        }
        match item.kind {
            Kind::Color => {
                let da = gtk::DrawingArea::new();
                da.set_size_request(TILE, TILE);
                da.set_valign(gtk::Align::Center);
                let rgba = gdk::RGBA::parse(item.content.trim()).ok();
                da.connect_draw(move |_, cr| {
                    if let Some(c) = &rgba {
                        // Square with rounded corners, like the other tiles.
                        let (q, r, n) = (std::f64::consts::FRAC_PI_2, 7.5, TILE as f64 - 0.5);
                        cr.new_sub_path();
                        cr.arc(n - r, 0.5 + r, r, -q, 0.0);
                        cr.arc(n - r, n - r, r, 0.0, q);
                        cr.arc(0.5 + r, n - r, r, q, 2.0 * q);
                        cr.arc(0.5 + r, 0.5 + r, r, 2.0 * q, 3.0 * q);
                        cr.close_path();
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
                Some((p, scale)) => {
                    if let Some((_, w, h)) = Pixbuf::file_info(&item.content) {
                        subtitle = trf!("Image {}×{}", w, h);
                    }
                    let img = match p.create_surface(scale, self.window.window().as_ref()) {
                        Some(s) => gtk::Image::from_surface(Some(&s)),
                        None => gtk::Image::from_pixbuf(Some(&p)),
                    };
                    hb.pack_start(&img, false, false, 0);
                }
                None => hb.pack_start(&kind_tile(item.kind), false, false, 0),
            },
            _ => hb.pack_start(&kind_tile(item.kind), false, false, 0),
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
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 5);
        line.pack_start(&sub, false, false, 0);
        if let Some(t) = item.tag {
            let dot = gtk::Label::new(Some("●"));
            dot.style_context().add_class(&format!("tag-{t}"));
            let name = gtk::Label::new(Some(tr(TAG_COLORS[t as usize].0)));
            name.style_context().add_class("status");
            line.pack_start(&dot, false, false, 0);
            line.pack_start(&name, false, false, 0);
        }
        vb.pack_start(&line, false, false, 0);
        hb.pack_start(&vb, true, true, 0);
        if item.pinned {
            let pin = gtk::Image::from_icon_name(Some("view-pin-symbolic"), gtk::IconSize::Menu);
            hb.pack_end(&pin, false, false, 0);
        }
        row.add(&hb);
        row.set_tooltip_text(Some(&item.content.chars().take(1500).collect::<String>()));
        // Right click is handled in the ListBox (see connect_signals): a row has no window of its
        // own and never gets button events.
        row
    }

    pub(super) fn selected_index(&self) -> Option<usize> {
        self.list.selected_row().map(|r| r.index() as usize)
    }

    pub(super) fn selected_item(&self) -> Option<Item> {
        self.selected_index()
            .and_then(|i| self.items.borrow().get(i).cloned())
    }

    pub(super) fn show_row_menu(self: &Rc<Self>, row: &gtk::ListBoxRow) {
        let index = row.index() as usize;
        let Some(item) = self.items.borrow().get(index).cloned() else {
            return;
        };
        let pop = gtk::Popover::new(Some(row));
        // The buttons keep a reference to the popover (to close it): that cycle isn't freed by
        // itself. On close it is destroyed (disconnects its signals); ~120 KB per opening measured.
        pop.connect_closed(|p| {
            let p = p.clone();
            glib::idle_add_local_once(move || unsafe { p.destroy() });
        });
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

        let copy = button(tr("Copy"));
        let w = Rc::downgrade(self);
        let p = pop.clone();
        copy.connect_clicked(move |_| {
            p.popdown();
            if let Some(app) = w.upgrade() {
                app.activate_clip(index, false);
            }
        });
        let action_label = match item.kind {
            Kind::Link => Some(tr("Open link")),
            Kind::File => Some(tr("Open file")),
            Kind::Color => Some(tr("Copy in another format (hex ↔ rgb)")),
            _ => None,
        };
        let custom_default =
            crate::actions::default_for(&self.cfg.borrow().actions, item.kind, &item.content)
                .filter(|a| program_exists(&a.command[0]))
                .is_some();
        if let Some(label) = action_label {
            let label = if custom_default {
                label.to_string()
            } else {
                format!("{label} (Ctrl+Enter)")
            };
            let b = button(&label);
            let w = Rc::downgrade(self);
            let p = pop.clone();
            let it = item.clone();
            b.connect_clicked(move |_| {
                p.popdown();
                if let Some(app) = w.upgrade() {
                    app.activate_builtin(&it, true);
                }
            });
        }
        // Custom actions (Phase 5) that apply to this item and whose program exists.
        let actions: Vec<crate::actions::Action> =
            crate::actions::applicable(&self.cfg.borrow().actions, item.kind, &item.content)
                .into_iter()
                .filter(|a| program_exists(&a.command[0]))
                .cloned()
                .collect();
        for a in actions {
            let label = if a.default {
                format!("{} (Ctrl+Enter)", a.name)
            } else {
                a.name.clone()
            };
            let b = button(&label);
            let w = Rc::downgrade(self);
            let p = pop.clone();
            let it = item.clone();
            b.connect_clicked(move |_| {
                p.popdown();
                if let Some(app) = w.upgrade() {
                    app.run_action(&a, &it);
                }
            });
        }
        let rich = item.rich && self.cfg.borrow().keep_formatting;
        if rich || matches!(item.kind, Kind::File | Kind::Image) {
            let b = button(if rich {
                tr("Paste without formatting  ·  Shift+Enter")
            } else {
                tr("Paste as text (paths)  ·  Shift+Enter")
            });
            let w = Rc::downgrade(self);
            let p = pop.clone();
            b.connect_clicked(move |_| {
                p.popdown();
                if let Some(app) = w.upgrade() {
                    app.activate_plain(index);
                }
            });
        }
        if item.kind != Kind::File {
            let b = button(tr("Preview  ·  hold Space"));
            let w = Rc::downgrade(self);
            let p = pop.clone();
            b.connect_clicked(move |_| {
                p.popdown();
                if let Some(app) = w.upgrade() {
                    app.show_preview(index);
                }
            });
        }
        let pin = button(if item.pinned { tr("Unpin") } else { tr("Pin") });
        let w = Rc::downgrade(self);
        let p = pop.clone();
        let id = item.id;
        let pinned = item.pinned;
        pin.connect_clicked(move |_| {
            p.popdown();
            if let Some(app) = w.upgrade() {
                app.db.set_pinned(id, !pinned);
                app.refresh_clipboard_keep(Keep::Item(id));
            }
        });

        let tags = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        #[allow(clippy::needless_range_loop)] // includes the extra "no tag" option
        for t in 0..=TAG_COLORS.len() {
            let (name, label) = if t < TAG_COLORS.len() {
                let (name, color) = (TAG_COLORS[t].0, theme::tag_color(t, self.dark.get()));
                (
                    tr(name),
                    format!("<span foreground=\"{color}\" size=\"large\">●</span>"),
                )
            } else {
                (tr("No tag"), "✕".to_string())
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
                    app.refresh_clipboard_keep(Keep::Index(index));
                }
            });
            tags.pack_start(&b, false, false, 0);
        }
        vb.pack_start(&tags, false, false, 0);

        let del = button(tr("Delete"));
        let w = Rc::downgrade(self);
        let p = pop.clone();
        del.connect_clicked(move |_| {
            p.popdown();
            if let Some(app) = w.upgrade() {
                app.db.delete(id);
                app.refresh_clipboard_keep(Keep::Index(index));
            }
        });
        pop.add(&vb);
        vb.show_all();
        pop.popup();
    }

    /// The item's formatting, unless the user turned it off.
    fn saved_html(&self, item: &Item) -> Option<String> {
        (item.rich && self.cfg.borrow().keep_formatting)
            .then(|| self.db.html(item.id))
            .flatten()
    }

    pub(super) fn copy_item(&self, item: &Item) {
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
            _ => match self.saved_html(item) {
                Some(html) => {
                    let (text, html_info) = (item.content.clone(), 0);
                    let mut targets = vec![gtk::TargetEntry::new(
                        clip::HTML,
                        gtk::TargetFlags::empty(),
                        html_info,
                    )];
                    // The names each app may use to ask for the plain text.
                    targets.extend(
                        [
                            "UTF8_STRING",
                            "text/plain;charset=utf-8",
                            "text/plain",
                            "STRING",
                            "TEXT",
                            "COMPOUND_TEXT",
                        ]
                        .map(|t| gtk::TargetEntry::new(t, gtk::TargetFlags::empty(), 1)),
                    );
                    cb.set_with_data(&targets, move |_, sd, info| {
                        if info == html_info {
                            sd.set(&gdk::Atom::intern(clip::HTML), 8, html.as_bytes());
                        } else {
                            sd.set_text(&text);
                        }
                    });
                }
                None => cb.set_text(&item.content),
            },
        }
    }

    /// Choosing an item: Enter copies (and pastes); Ctrl+Enter (`default_action`) runs the custom
    /// action marked `default` if there is one for this item, or the type's own.
    pub fn activate_clip(self: &Rc<Self>, index: usize, default_action: bool) {
        let Some(item) = self.items.borrow().get(index).cloned() else {
            return;
        };
        if default_action {
            let custom =
                crate::actions::default_for(&self.cfg.borrow().actions, item.kind, &item.content)
                    .filter(|a| program_exists(&a.command[0]))
                    .cloned();
            if let Some(a) = custom {
                self.run_action(&a, &item);
                return;
            }
        }
        self.activate_builtin(&item, default_action);
    }

    /// The type's own action (open link or file, convert color) or, if none, copy.
    pub(super) fn activate_builtin(self: &Rc<Self>, item: &Item, default_action: bool) {
        let item = item.clone();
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

    pub(super) fn move_selection(&self, delta: i32) {
        let n = self.items.borrow().len() as i32;
        if n == 0 {
            return;
        }
        let cur = self.selected_index().map(|i| i as i32).unwrap_or(-1);
        let next = (cur + delta).clamp(0, n - 1);
        self.select_row(next as usize);
    }

    pub(super) fn select_row(&self, i: usize) {
        if let Some(row) = self.list.row_at_index(i as i32) {
            self.list.select_row(Some(&row));
            let a = row.allocation();
            self.list_scroll
                .vadjustment()
                .clamp_page(a.y() as f64, (a.y() + a.height()) as f64);
        }
    }

    pub(super) fn delete_selected(self: &Rc<Self>, force: bool) {
        let (Some(i), Some(item)) = (self.selected_index(), self.selected_item()) else {
            return;
        };
        if (item.pinned || item.tag.is_some()) && !force {
            self.update_clip_status(Some(tr(
                "It is pinned or tagged: use Shift+Del to delete it.",
            )));
            return;
        }
        self.db.delete(item.id);
        self.refresh_clipboard_keep(Keep::Index(i));
    }

    pub(super) fn toggle_pin_selected(self: &Rc<Self>) {
        let Some(item) = self.selected_item() else {
            return;
        };
        self.db.set_pinned(item.id, !item.pinned);
        self.refresh_clipboard_keep(Keep::Item(item.id));
    }

    pub(super) fn cycle_tag_selected(self: &Rc<Self>, back: bool) {
        let (Some(i), Some(item)) = (self.selected_index(), self.selected_item()) else {
            return;
        };
        let n = TAG_COLORS.len() as i32 + 1; // 9 colors + "no tag"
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
        self.refresh_clipboard_keep(Keep::Index(i));
    }

    /// Runs a custom action (Phase 5) on an item: direct arguments with `gio::Subprocess`, never a
    /// shell. If the action produces output, it is awaited in the GTK loop (without blocking) and
    /// copied, pasted or copied as an image depending on `output`.
    pub(super) fn run_action(self: &Rc<Self>, a: &crate::actions::Action, item: &Item) {
        let file = if a.uses("{file}") {
            match temp_text_file(item) {
                Ok(p) => Some(p),
                Err(e) => return self.action_error(&a.name, &e),
            }
        } else {
            None
        };
        let argv = match a.expand(item.kind, &item.content, file.as_deref()) {
            Ok(v) => v,
            Err(e) => return self.action_error(&a.name, &e),
        };
        if !program_exists(&argv[0]) {
            return self.action_error(&a.name, &trf!("program “{}” not found", argv[0]));
        }
        let input = a.input(item.kind, &item.content);
        let want = a.output.clone();
        let mut flags = gio::SubprocessFlags::NONE;
        if input.is_some() {
            flags |= gio::SubprocessFlags::STDIN_PIPE;
        }
        if !want.is_empty() {
            flags |= gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_PIPE;
        }
        let args: Vec<&std::ffi::OsStr> = argv.iter().map(std::ffi::OsStr::new).collect();
        let proc = match gio::Subprocess::newv(&args, flags) {
            Ok(p) => p,
            Err(e) => return self.action_error(&a.name, &e.to_string()),
        };
        crate::debug!("action “{}”: {argv:?}", a.name);
        self.db.touch(item.id);
        self.hide();
        if want.is_empty() && input.is_none() {
            return; // launch and forget (gio reaps the process when it ends)
        }
        let app = self.clone();
        let name = a.name.clone();
        glib::MainContext::default().spawn_local(async move {
            let stdin = input.map(|s| glib::Bytes::from_owned(s.into_bytes()));
            match proc.communicate_future(stdin.as_ref()).await {
                Err(e) => app.action_error(&name, &e.to_string()),
                Ok(_) if !proc.is_successful() => {
                    app.action_error(&name, tr("the program ended with an error"));
                }
                Ok((out, _)) => {
                    app.action_output(&name, &want, out.map(|b| b.to_vec()).unwrap_or_default())
                }
            }
        });
    }

    fn action_output(&self, name: &str, want: &str, out: Vec<u8>) {
        match want {
            "copy" | "paste" => {
                let text = String::from_utf8_lossy(&out);
                Self::clipboard().set_text(text.trim_end_matches('\n'));
                self.finish(want == "paste");
            }
            "image" => {
                let loader = gtk::gdk_pixbuf::PixbufLoader::new();
                let ok = loader.write(&out).is_ok() && loader.close().is_ok();
                match loader.pixbuf().filter(|_| ok) {
                    Some(p) => {
                        Self::clipboard().set_image(&p);
                        self.finish(true);
                    }
                    None => self.action_error(name, tr("the output is not an image")),
                }
            }
            _ => {}
        }
    }

    fn action_error(&self, name: &str, msg: &str) {
        crate::debug!("action “{name}”: {msg}");
        let n = gio::Notification::new(&trf!("Could not run “{}”", name));
        n.set_body(Some(msg));
        self.gtk_app.send_notification(Some("action"), &n);
    }

    /// Shift+Enter (6.2): paste as plain text: without the formatting of the text; files, as their
    /// paths (one per line), and images, as the path of the saved PNG.
    pub(super) fn activate_plain(self: &Rc<Self>, index: usize) {
        let Some(item) = self.items.borrow().get(index).cloned() else {
            return;
        };
        let text = match item.kind {
            Kind::Image => item.content.clone(),
            k => crate::actions::variable("{text}", k, &item.content, None).unwrap_or_default(),
        };
        // The app itself sets it: it must not enter the history again as new text.
        *self.ignore_next.borrow_mut() = Some(text.clone());
        Self::clipboard().set_text(&text);
        self.db.touch(item.id);
        self.finish(true);
    }

    /// Puts the last history item back in the clipboard (6.1).
    pub fn restore_latest(&self) {
        if let Some(item) = self.db.list(&Filter::default(), 1).first() {
            crate::debug!(
                "clipboard: the owner is gone; restoring the last item ({})",
                item.kind.as_str()
            );
            self.copy_item(item);
        }
    }

    /// Large preview of the item `index` (6.4): image at full width or the complete text.
    pub(super) fn show_preview(&self, index: usize) {
        if self.preview.is_visible() {
            return; // the key repeats while held: it is already shown
        }
        let Some(item) = self.items.borrow().get(index).cloned() else {
            return;
        };
        let alloc = self.list_scroll.allocation();
        let (w, h) = (
            (alloc.width() - 40).max(100),
            (alloc.height() - 30).max(100),
        );
        if item.kind == Kind::Image {
            let scale = self.window.scale_factor().max(1);
            let Ok(p) = Pixbuf::from_file_at_scale(&item.content, w * scale, h * scale, true)
            else {
                return;
            };
            match p.create_surface(scale, self.window.window().as_ref()) {
                Some(s) => self.preview_image.set_from_surface(Some(&s)),
                None => self.preview_image.set_from_pixbuf(Some(&p)),
            }
            self.preview_stack.set_visible_child_name("image");
        } else {
            let text = crate::actions::variable("{text}", item.kind, &item.content, None)
                .unwrap_or_default();
            let text: String = text.chars().take(200_000).collect();
            if let Some(b) = self.preview_text.buffer() {
                b.set_text(&text);
            }
            self.preview_text.set_monospace(item.kind == Kind::Code);
            self.preview_stack.set_visible_child_name("text");
        }
        self.preview.show();
        crate::debug!("preview: {}", item.kind.as_str());
    }

    pub(super) fn hide_preview(&self) {
        self.preview.hide();
        crate::debug!("preview: hidden");
    }
}
