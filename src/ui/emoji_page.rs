//! Pestaña Emoji: categorías, tono de piel, búsqueda y selección.
use super::*;

impl App {
    // ---------------- Emoji ----------------

    pub(super) fn select_emoji_cat(self: &Rc<Self>, i: usize) {
        self.emoji_group.set(if i == 0 {
            -1
        } else {
            emoji::GROUPS[i - 1].0 as i32
        });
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

    pub(super) fn update_emoji_info(&self) {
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
}
