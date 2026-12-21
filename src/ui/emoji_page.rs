//! Emoji tab: categories, skin tone, search and selection.
use super::*;

/// Special `emoji_group` values (the rest are ids from `emoji::GROUPS`).
pub(super) const GROUP_RECENT: i32 = -1;
pub(super) const GROUP_FAVORITES: i32 = -2;

/// Category button (index in `emoji_cats`) → group: 0 recent, 1 favorites, then GROUPS.
pub(super) fn cat_group(i: usize) -> i32 {
    match i {
        0 => GROUP_RECENT,
        1 => GROUP_FAVORITES,
        _ => emoji::GROUPS[i - 2].0 as i32,
    }
}

impl App {
    // ---------------- Emoji ----------------

    pub(super) fn select_emoji_cat(self: &Rc<Self>, i: usize) {
        self.emoji_group.set(cat_group(i));
        self.syncing.set(true);
        self.emoji_cats[i].set_active(true);
        self.syncing.set(false);
    }

    pub(super) fn fill_flow(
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
            emoji::search(&q, maxv, 400, &self.db.recents("emoji"))
        } else if self.emoji_group.get() == GROUP_RECENT {
            self.db
                .recents("emoji")
                .iter()
                .filter_map(|s| emoji::find(s))
                .collect()
        } else if self.emoji_group.get() == GROUP_FAVORITES {
            self.db
                .favorites("emoji")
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
                .map(|e| (e.with_tone(tone).to_string(), e.label().to_string())),
        );
        *self.emoji_shown.borrow_mut() = list;
        self.update_emoji_info();
    }

    pub(super) fn update_emoji_info(&self) {
        let shown = self.emoji_shown.borrow();
        let sel = self
            .emoji_flow
            .selected_children()
            .first()
            .map(|c| c.index() as usize);
        let favs = self.db.favorites("emoji");
        let text = match sel.and_then(|i| shown.get(i)) {
            Some(e) => trf!(
                "{}  {}{}   ·   Enter: copy and paste · Ctrl+S: {} · right click: more",
                e.with_tone(self.cfg.borrow().skin_tone),
                e.label(),
                if favs.iter().any(|f| f == e.base) {
                    "  ★"
                } else {
                    ""
                },
                if favs.iter().any(|f| f == e.base) {
                    tr("remove from favorites")
                } else {
                    tr("favorite")
                },
            ),
            None if !self.search.text().is_empty() => tr("No results").into(),
            None if self.emoji_group.get() == GROUP_FAVORITES => {
                tr("No favorites: Ctrl+S on an emoji to add it").into()
            }
            None => tr("No recent emoji yet").into(),
        };
        self.emoji_info.set_text(&text);
    }

    pub fn activate_emoji(self: &Rc<Self>, index: usize) {
        let Some(e) = self.emoji_shown.borrow().get(index).copied() else {
            return;
        };
        self.use_emoji(e, e.with_tone(self.cfg.borrow().skin_tone), true);
    }

    /// Copies `text` (the emoji, in one of its tones), adds it to the recents and, if `paste`,
    /// pastes it.
    fn use_emoji(self: &Rc<Self>, e: &Emoji, text: &str, paste: bool) {
        self.db.add_recent("emoji", e.base);
        self.put_text(text, paste);
    }

    /// Copies a text produced by the app itself (it doesn't enter the history) and closes; if
    /// `paste`, it pastes it too.
    pub(super) fn put_text(&self, text: &str, paste: bool) {
        *self.ignore_next.borrow_mut() = Some(text.to_string());
        Self::clipboard().set_text(text);
        self.finish(paste);
    }

    /// Menu of an emoji (right click, Menu key, Shift+F10).
    pub(super) fn show_emoji_menu(self: &Rc<Self>, child: &gtk::FlowBoxChild) {
        let index = child.index() as usize;
        let Some(e) = self.emoji_shown.borrow().get(index).copied() else {
            return;
        };
        let text = e.with_tone(self.cfg.borrow().skin_tone);
        crate::debug!("menu: emoji {text}");
        let (pop, vb) = item_menu(child);
        let w = Rc::downgrade(self);
        let entry = |label: &str, f: fn(&Rc<App>, &'static Emoji, &'static str)| {
            let w = w.clone();
            menu_entry(&vb, &pop, label, move || {
                if let Some(app) = w.upgrade() {
                    f(&app, e, text);
                }
            })
        };
        entry(tr("Paste  ·  Enter"), |app, e, t| {
            app.use_emoji(e, t, true)
        });
        entry(tr("Copy without pasting"), |app, e, t| {
            app.use_emoji(e, t, false)
        });
        // The other skin tones, for this emoji only (the general one doesn't change).
        if e.skins.len() == 5 {
            let tones = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            for t in 0..=5u8 {
                let b = gtk::Button::with_label(e.with_tone(t));
                b.set_relief(gtk::ReliefStyle::None);
                b.set_tooltip_text(Some(tr("Paste in this skin tone")));
                let w = w.clone();
                let p = pop.clone();
                b.connect_clicked(move |_| {
                    p.popdown();
                    if let Some(app) = w.upgrade() {
                        app.use_emoji(e, e.with_tone(t), true);
                    }
                });
                tones.pack_start(&b, false, false, 0);
            }
            vb.pack_start(&tones, false, false, 0);
        }
        let fav = self.db.favorites("emoji").iter().any(|f| f == e.base);
        entry(
            if fav {
                tr("Remove from favorites  ·  Ctrl+S")
            } else {
                tr("Add to favorites  ·  Ctrl+S")
            },
            |app, _, _| app.toggle_favorite_emoji(),
        );
        if self.db.recents("emoji").iter().any(|r| r == e.base) {
            entry(tr("Remove from recent"), |app, e, _| {
                app.db.remove_recent("emoji", e.base);
                app.refresh_emoji();
            });
        }
        entry(tr("Paste its name"), |app, e, _| {
            app.put_text(e.label(), true)
        });
        entry(tr("Paste its code (U+…)"), |app, _, t| {
            let code: Vec<String> = t.chars().map(chars::codepoint).collect();
            app.put_text(&code.join(" "), true)
        });
        open_menu(&pop, &vb);
    }

    /// Ctrl+S in the emoji tab: mark or unmark the selected one as a favorite (6.7).
    pub(super) fn toggle_favorite_emoji(self: &Rc<Self>) {
        let sel = self
            .emoji_flow
            .selected_children()
            .first()
            .map(|c| c.index() as usize);
        let Some(e) = sel.and_then(|i| self.emoji_shown.borrow().get(i).copied()) else {
            return;
        };
        self.db.toggle_favorite("emoji", e.base);
        if self.emoji_group.get() == GROUP_FAVORITES && self.search.text().is_empty() {
            self.refresh_emoji(); // in the favorites view, the removed one disappears
        } else {
            self.update_emoji_info();
        }
    }
}
