//! Pestaña Caracteres: bloques Unicode, búsqueda por nombre/código.
use super::*;

impl App {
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

    pub(super) fn update_char_info(&self) {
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
}
