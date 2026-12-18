//! Characters tab: Unicode blocks, search by name/code.
use super::*;

/// How many recent characters are always shown, in the top row (Ctrl+1…5).
pub(super) const RECENT_CHARS: usize = 5;

impl App {
    // ---------------- Characters ----------------

    /// Chooses a block (row of `char_list`) and shows its characters.
    pub(super) fn set_char_block(self: &Rc<Self>, i: usize) {
        self.char_block.set(i);
        self.show_block_name();
        crate::debug!("characters: block {i}");
        if !self.search.text().is_empty() {
            self.search.set_text(""); // triggers refresh
        } else {
            self.refresh_chars();
        }
    }

    /// The button shows the name of the chosen block.
    pub(super) fn show_block_name(&self) {
        let label = self
            .char_list
            .row_at_index(self.char_block.get() as i32)
            .and_then(|r| r.child())
            .and_then(|c| c.downcast::<gtk::Label>().ok());
        if let Some(l) = label {
            self.char_btn_label.set_text(&l.text());
        }
    }

    /// When the list opens: as wide as the button, a height that fits in the window, and the
    /// current block in view and focused (arrows and Enter).
    pub(super) fn open_char_blocks(self: &Rc<Self>) {
        let Some(row) = self.char_list.row_at_index(self.char_block.get() as i32) else {
            return;
        };
        let room = self.window.allocated_height() - 190;
        if let Some(sw) = self
            .char_btn
            .popover()
            .and_then(|p| p.child())
            .and_then(|c| c.downcast::<gtk::ScrolledWindow>().ok())
        {
            sw.set_size_request(self.char_btn.allocated_width() - 24, room.clamp(100, 420));
        }
        self.char_list.select_row(Some(&row));
        glib::idle_add_local_once(move || {
            row.grab_focus(); // already laid out: GTK scrolls the list to it
        });
    }

    pub fn refresh_chars(self: &Rc<Self>) {
        let q = self.search.text().to_string();
        let list: Vec<char> = if !q.trim().is_empty() {
            chars::search(&q, 400)
        } else {
            match self.char_block.get() {
                0 => self
                    .db
                    .recents("char")
                    .iter()
                    .filter_map(|s| s.chars().next())
                    .collect(),
                i => chars::block_chars(i - 1),
            }
        };
        Self::fill_flow(
            &self.char_flow,
            &self.char_scroll,
            list.iter().map(|c| {
                // Combining diacritics are shown over a dotted circle.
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
        self.fill_char_recents();
    }

    /// The last characters used, always at hand (also inside a block or while searching).
    fn char_recents(&self) -> Vec<char> {
        self.db
            .recents("char")
            .iter()
            .filter_map(|s| s.chars().next())
            .take(RECENT_CHARS)
            .collect()
    }

    fn fill_char_recents(self: &Rc<Self>) {
        let row = &self.char_recent;
        for c in row.children() {
            row.remove(&c);
        }
        let recents = self.char_recents();
        if recents.is_empty() {
            row.hide();
            return;
        }
        let title = gtk::Label::new(Some(tr("Last used:")));
        title.style_context().add_class("dim-label");
        title.set_margin_end(4);
        row.pack_start(&title, false, false, 0);
        for (i, c) in recents.into_iter().enumerate() {
            let b = gtk::Button::with_label(&c.to_string());
            b.set_relief(gtk::ReliefStyle::None);
            b.set_can_focus(false);
            b.style_context().add_class("glyph");
            b.set_tooltip_text(Some(&format!(
                "{} · {}   ·   Ctrl+{}",
                chars::codepoint(c),
                chars::name(c).unwrap_or_default(),
                i + 1
            )));
            b.connect_clicked(weak!(self, app, |_| app.use_char(c, false)));
            row.pack_start(&b, false, false, 0);
        }
        // `show_all` does nothing on a widget with `no_show_all`: children and row separately.
        for c in row.children() {
            c.show_all();
        }
        row.show();
    }

    /// Ctrl+1…5: the recent character number `n` (from 0).
    pub(super) fn activate_recent_char(self: &Rc<Self>, n: usize) -> bool {
        match self.char_recents().get(n) {
            Some(&c) => {
                self.use_char(c, false);
                true
            }
            None => false,
        }
    }

    pub(super) fn update_char_info(&self) {
        let shown = self.char_shown.borrow();
        let sel = self
            .char_flow
            .selected_children()
            .first()
            .map(|c| c.index() as usize);
        let text = match sel.and_then(|i| shown.get(i)) {
            Some(c) => trf!(
                "{}   {}   {}   ·   Ctrl+Enter: copy code",
                c,
                chars::codepoint(*c),
                chars::name(*c).unwrap_or_default()
            ),
            None if !self.search.text().is_empty() => tr("No results").into(),
            None => tr("No recent characters yet").into(),
        };
        self.char_info.set_text(&text);
    }

    pub fn activate_char(self: &Rc<Self>, index: usize, codepoint: bool) {
        let Some(c) = self.char_shown.borrow().get(index).copied() else {
            return;
        };
        self.use_char(c, codepoint);
    }

    /// Copies the character (or its code), adds it to the recents and pastes.
    fn use_char(self: &Rc<Self>, c: char, codepoint: bool) {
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
}
