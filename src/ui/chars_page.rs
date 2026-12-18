//! Pestaña Caracteres: bloques Unicode, búsqueda por nombre/código.
use super::*;

/// Cuántos caracteres recientes se muestran siempre, en la fila de arriba (Ctrl+1…5).
pub(super) const RECENT_CHARS: usize = 5;

impl App {
    // ---------------- Caracteres ----------------

    /// Elige un bloque (fila de `char_list`) y muestra sus caracteres.
    pub(super) fn set_char_block(self: &Rc<Self>, i: usize) {
        self.char_block.set(i);
        self.show_block_name();
        crate::debug!("caracteres: bloque {i}");
        if !self.search.text().is_empty() {
            self.search.set_text(""); // dispara refresh
        } else {
            self.refresh_chars();
        }
    }

    /// El botón muestra el nombre del bloque elegido.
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

    /// Al desplegar la lista: ancho del botón, alto que quepa en la ventana y el bloque actual a
    /// la vista y con el foco (flechas y Enter).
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
            row.grab_focus(); // ya acomodada: GTK desplaza la lista hasta ella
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
        self.fill_char_recents();
    }

    /// Los últimos caracteres usados, siempre a mano (también dentro de un bloque o buscando).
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
        let title = gtk::Label::new(Some(tr("Últimos:")));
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
        // `show_all` no hace nada en un widget con `no_show_all`: hijos y fila por separado.
        for c in row.children() {
            c.show_all();
        }
        row.show();
    }

    /// Ctrl+1…5: el carácter reciente número `n` (desde 0).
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
                "{}   {}   {}   ·   Ctrl+Enter: copiar código",
                c,
                chars::codepoint(*c),
                chars::name(*c).unwrap_or_default()
            ),
            None if !self.search.text().is_empty() => tr("Sin resultados").into(),
            None => tr("Aún no hay caracteres recientes").into(),
        };
        self.char_info.set_text(&text);
    }

    pub fn activate_char(self: &Rc<Self>, index: usize, codepoint: bool) {
        let Some(c) = self.char_shown.borrow().get(index).copied() else {
            return;
        };
        self.use_char(c, codepoint);
    }

    /// Copia el carácter (o su código), lo anota en recientes y pega.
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
