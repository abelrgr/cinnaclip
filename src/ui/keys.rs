//! Keyboard: all the shortcuts inside the window.
use super::*;

impl App {
    // ---------------- Keyboard ----------------

    pub(super) fn on_key_release(self: &Rc<Self>, ev: &gdk::EventKey) -> glib::Propagation {
        use gdk::keys::constants as k;
        let key = ev.keyval();
        if key == k::space && self.preview.is_visible() {
            self.hide_preview();
            return glib::Propagation::Stop;
        }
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

    pub(super) fn on_key_press(self: &Rc<Self>, ev: &gdk::EventKey) -> glib::Propagation {
        use gdk::keys::constants as k;
        use glib::Propagation::{Proceed, Stop};
        let key = ev.keyval();
        let st = ev.state();
        let ctrl = st.contains(gdk::ModifierType::CONTROL_MASK);
        let shift = st.contains(gdk::ModifierType::SHIFT_MASK);
        let alt = st.contains(gdk::ModifierType::MOD1_MASK);

        // With the focus inside a menu (item popover or ☰), the keys belong to the menu: otherwise,
        // Enter would activate the row instead of the button and you could never choose by
        // keyboard.
        if self
            .window
            .focused_widget()
            .and_then(|f| f.ancestor(gtk::Popover::static_type()))
            .is_some()
        {
            return Proceed;
        }

        if key == k::Alt_L || key == k::Alt_R {
            self.alt_alone.set(true);
            return Proceed;
        }
        self.alt_alone.set(false);

        let in_search = self.search.has_focus();
        let mode = self.mode.get();

        // The preview opened from the menu (or with Space) closes with any key.
        if self.preview.is_visible() && key != k::space {
            self.hide_preview();
            return Stop;
        }

        if key == k::Escape {
            if !self.search.text().is_empty() {
                self.search.set_text("");
            } else {
                self.leave();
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
        // 6.4: in the clipboard, holding Space = preview (if no search is being typed: with the
        // search box empty a space is useless).
        if mode == Mode::Clipboard
            && key == k::space
            && !ctrl
            && !alt
            && (!in_search || self.search.text().is_empty())
        {
            if let Some(i) = self.selected_index() {
                self.show_preview(i);
            }
            return Stop;
        }
        let space = key == k::space && !in_search;
        if enter || space {
            match mode {
                Mode::Clipboard => {
                    if let Some(i) = self.selected_index() {
                        if shift && enter {
                            self.activate_plain(i); // 6.2: Shift+Enter, as plain text
                        } else {
                            self.activate_clip(i, ctrl);
                        }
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
                // Menu key or Shift+F10: menu of the selected item (like right click).
                if key == k::Menu || (shift && key == k::F10) {
                    if let Some(row) = self.list.selected_row() {
                        self.show_row_menu(&row);
                    }
                    return Stop;
                }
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
                    // Filters by tag: none → red → … → gray → none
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
                if ctrl && let Some(d) = key.to_unicode().and_then(|c| c.to_digit(10)) {
                    self.select_row(((d + 9) % 10) as usize);
                    return Stop;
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
                if mode == Mode::Chars
                    && ctrl
                    && let Some(d) = key.to_unicode().and_then(|c| c.to_digit(10))
                    && (1..=chars_page::RECENT_CHARS as u32).contains(&d)
                    && self.activate_recent_char(d as usize - 1)
                {
                    return Stop;
                }
                if ctrl && (key == k::s || key == k::S) {
                    if mode == Mode::Emoji {
                        self.toggle_favorite_emoji();
                    } else {
                        self.toggle_favorite_char();
                    }
                    return Stop;
                }
                // Menu key or Shift+F10: menu of the selected emoji or character.
                if key == k::Menu || (shift && key == k::F10) {
                    let flow = if mode == Mode::Emoji {
                        &self.emoji_flow
                    } else {
                        &self.char_flow
                    };
                    if let Some(c) = flow.selected_children().first() {
                        if mode == Mode::Emoji {
                            self.show_emoji_menu(c);
                        } else {
                            self.show_char_menu(c);
                        }
                    }
                    return Stop;
                }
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

        // Typing with the focus on the list sends it to the search box.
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
            if let Some(c) = key.to_unicode()
                && !c.is_control()
                && c != ' '
            {
                self.search.grab_focus_without_selecting();
                let text = format!("{}{}", self.search.text(), c);
                self.search.set_text(&text);
                self.search.set_position(-1);
                return Stop;
            }
        }
        Proceed
    }
}
