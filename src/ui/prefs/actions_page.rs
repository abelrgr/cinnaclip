//! Actions page of the preferences: the list (reorder, edit, delete) and the form of an action.
//! Both live on the same page, in a `gtk::Stack`: no dialogs.
use super::*;
use crate::actions::{self, Action};

/// What has to be kept to rebuild the list when the actions change.
#[derive(Clone)]
pub(in crate::ui) struct ActionsPage {
    /// "list" or "form" (the latter is created when opened and removed when closed).
    stack: gtk::Stack,
    list: gtk::Box,
    add: gtk::Button,
}

const KINDS: [Kind; 6] = [
    Kind::Text,
    Kind::Code,
    Kind::Link,
    Kind::Color,
    Kind::Image,
    Kind::File,
];

// Position of each button in an action's row (to give it the focus back when rebuilding the list).
const UP: usize = 0;
const DOWN: usize = 1;
const EDIT: usize = 2;

fn icon_button(icon: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(Some(icon), gtk::IconSize::Button);
    b.set_relief(gtk::ReliefStyle::None);
    b.set_valign(gtk::Align::Center);
    b.set_tooltip_text(Some(tip));
    b
}

/// Summary of an action for the list: where it is shown and whether it can be used.
fn summary(a: &Action) -> String {
    let kinds = if a.kinds.is_empty() {
        tr("any item").to_string()
    } else {
        a.kinds
            .iter()
            .map(|k| Kind::parse(k).label().to_lowercase())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut s = trf!("Shown for: {}", kinds);
    if !a.matches.is_empty() {
        s.push_str(&trf!(" · only if the text matches “{}”", a.matches));
    }
    if a.default {
        s.push_str(" · Ctrl+Enter");
    }
    if let Some(prog) = a.command.first()
        && glib::find_program_in_path(prog).is_none()
    {
        s.push_str(&trf!(" · not available: “{}” is not installed", prog));
    }
    s
}

impl App {
    /// The page, the control that gets the focus when it opens and what is needed to refresh it.
    pub(super) fn actions_page(self: &Rc<Self>) -> (gtk::Grid, gtk::Widget, ActionsPage) {
        let outer = gtk::Grid::new();
        let stack = gtk::Stack::new();
        stack.set_vhomogeneous(false); // the form is taller than the list
        stack.set_hexpand(true);
        outer.attach(&stack, 0, 0, 1, 1);

        let vb = gtk::Box::new(gtk::Orientation::Vertical, 10);
        for text in [
            tr(
                "Actions do something with a history item using another program: search the text \
                 on the web, open it in the editor, format a JSON, turn it into a QR code…",
            ),
            tr(
                "To use them, open the clipboard, right-click an item (or press Shift+F10) and \
                 choose the action. The ones marked Ctrl+Enter run directly with that key.",
            ),
        ] {
            let l = gtk::Label::new(Some(text));
            l.set_xalign(0.0);
            l.set_line_wrap(true);
            l.set_max_width_chars(60);
            vb.pack_start(&l, false, false, 0);
        }
        let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        list.style_context().add_class("card");
        vb.pack_start(&list, false, false, 0);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let add = gtk::Button::with_label(tr("Add action"));
        let examples = gtk::Button::with_label(tr("Restore the examples"));
        examples.set_tooltip_text(Some(tr("Adds back the example actions you deleted")));
        buttons.pack_start(&add, false, false, 0);
        buttons.pack_start(&examples, false, false, 0);
        vb.pack_start(&buttons, false, false, 0);
        stack.add_named(&vb, "list");

        let p = ActionsPage { stack, list, add };
        let page = p.clone();
        p.add
            .connect_clicked(weak!(self, app, |_| app.open_action_form(&page, None)));
        examples.connect_clicked(weak!(self, app, |_| {
            app.update_cfg(|c| {
                for d in actions::defaults() {
                    if !c.actions.iter().any(|a| a.command == d.command) {
                        c.actions.push(d);
                    }
                }
            })
        }));
        self.fill_actions(&p);
        (outer, p.add.clone().upcast(), p)
    }

    /// Rebuilds the list with the actions of the current configuration.
    pub(super) fn fill_actions(self: &Rc<Self>, p: &ActionsPage) {
        for c in p.list.children() {
            p.list.remove(&c);
        }
        let all = self.cfg.borrow().actions.clone();
        if all.is_empty() {
            let l = gtk::Label::new(Some(tr("No actions")));
            l.style_context().add_class("set-row");
            p.list.pack_start(&l, false, false, 0);
        }
        let last = all.len().saturating_sub(1);
        for (i, a) in all.into_iter().enumerate() {
            let hb = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            hb.style_context().add_class("set-row");
            if i > 0 {
                hb.style_context().add_class("sep");
            }
            let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let name = gtk::Label::new(Some(&a.name));
            let help = gtk::Label::new(Some(&summary(&a)));
            help.style_context().add_class("status");
            for l in [&name, &help] {
                l.set_xalign(0.0);
                l.set_line_wrap(true);
                l.set_max_width_chars(44);
                text.pack_start(l, false, false, 0);
            }
            hb.pack_start(&text, true, true, 0);

            let up = icon_button("go-up-symbolic", tr("Move up"));
            up.set_sensitive(i > 0);
            let down = icon_button("go-down-symbolic", tr("Move down"));
            down.set_sensitive(i < last);
            let edit = icon_button("document-edit-symbolic", tr("Edit"));
            let del = icon_button("user-trash-symbolic", tr("Delete"));
            for b in [&up, &down, &edit, &del] {
                hb.pack_start(b, false, false, 0);
            }
            for (b, to, which) in [(&up, i.wrapping_sub(1), UP), (&down, i + 1, DOWN)] {
                let page = p.clone();
                b.connect_clicked(weak!(self, app, |_| {
                    app.update_cfg(|c| {
                        if i < c.actions.len() && to < c.actions.len() {
                            c.actions.swap(i, to);
                        }
                    });
                    page.focus(to, which);
                }));
            }
            let (page, original) = (p.clone(), a.clone());
            edit.connect_clicked(weak!(self, app, |_| {
                app.open_action_form(&page, Some(original.clone()))
            }));
            // Deleting asks for a second click, like the rest of the app (no dialogs).
            let page = p.clone();
            del.connect_clicked(weak!(self, app, |b| {
                if b.label().is_some() {
                    app.update_cfg(|c| {
                        if let Some(i) = c.actions.iter().position(|x| *x == a) {
                            c.actions.remove(i);
                        }
                    });
                    page.add.grab_focus();
                } else {
                    b.set_image(gtk::Widget::NONE);
                    b.set_label(tr("Delete?"));
                    b.style_context().add_class("destructive-action");
                }
            }));
            p.list.pack_start(&hb, false, false, 0);
        }
        p.list.show_all();
    }

    /// Form to create an action or change `original`.
    fn open_action_form(self: &Rc<Self>, p: &ActionsPage, original: Option<Action>) {
        p.close_form();
        let a = original.clone().unwrap_or_else(|| Action {
            kinds: vec!["text".into()],
            ..Action::default()
        });
        let form = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let g = card();
        let title = gtk::Label::new(None);
        title.set_markup(&format!(
            "<b>{}</b>",
            if original.is_some() {
                tr("Change action")
            } else {
                tr("New action")
            }
        ));
        title.set_xalign(0.0);
        form.pack_start(&title, false, false, 0);
        form.pack_start(&g, false, false, 0);

        let name = gtk::Entry::new();
        name.set_text(&a.name);
        block(&g, tr("Name"), tr("What you will see in the menu."), &name);

        let command = gtk::Entry::new();
        command.set_text(&actions::format_command(&a.command));
        command.style_context().add_class("mono");
        block(
            &g,
            tr("Command"),
            tr(
                "The program and its arguments. If an argument has spaces, put it in quotes. These \
                 buttons insert the item's data:",
            ),
            &command,
        );
        // They insert the variable at the cursor of the command.
        let vars = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        for (var, label, tip) in [
            ("{text}", tr("Text"), tr("The text, as is")),
            (
                "{text_url}",
                tr("Text for URL"),
                tr("The text, encoded to go in a web address"),
            ),
            ("{path}", tr("Path"), tr("The path of the file or image")),
            (
                "{uri}",
                tr("Address"),
                tr("The link, or the file:// address of the file or image"),
            ),
            (
                "{file}",
                tr("File with the text"),
                tr("The path of a temporary file containing the text"),
            ),
        ] {
            let b = gtk::Button::with_label(label);
            b.set_tooltip_text(Some(&format!("{var} · {tip}")));
            let e = command.clone();
            b.connect_clicked(move |_| {
                let mut pos = e.position();
                e.insert_text(var, &mut pos);
                e.grab_focus_without_selecting();
                e.set_position(pos);
            });
            vars.pack_start(&b, false, false, 0);
        }
        cell(&g, &vars, false);

        let kinds = gtk::Grid::new();
        kinds.set_column_spacing(18);
        let checks: Vec<gtk::CheckButton> = KINDS
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let c = gtk::CheckButton::with_label(k.label());
                c.set_active(
                    a.kinds.is_empty()
                        || a.kinds.iter().any(|x| x.eq_ignore_ascii_case(k.as_str())),
                );
                kinds.attach(&c, i as i32 % 3, i as i32 / 3, 1, 1);
                c
            })
            .collect();
        block(
            &g,
            tr("Shown for"),
            tr("The item types that show this action."),
            &kinds,
        );

        let matches = gtk::Entry::new();
        matches.set_text(&a.matches);
        matches.style_context().add_class("mono");
        block(
            &g,
            tr("Only if the text matches (optional)"),
            tr("A regular expression. For example, ^[0-9]+$ shows it only for numbers."),
            &matches,
        );

        let output = gtk::ComboBoxText::new();
        output.append(Some("none"), tr("Nothing"));
        output.append(Some("copy"), tr("Copy it"));
        output.append(Some("paste"), tr("Copy and paste it"));
        output.append(Some("image"), tr("Paste it as a PNG image"));
        output.set_active_id(Some(if a.output.is_empty() {
            "none"
        } else {
            &a.output
        }));
        row(
            &g,
            tr("What to do with the result"),
            Some(tr("With what the program prints when it ends.")),
            &output,
        );
        let stdin = switch(a.stdin);
        row(
            &g,
            tr("Send the text through standard input"),
            Some(tr(
                "For programs that read from it, such as jq, sort or wc.",
            )),
            &stdin,
        );
        let default = switch(a.default);
        row(
            &g,
            tr("Run with Ctrl+Enter"),
            Some(tr(
                "Replaces what Ctrl+Enter does for those items. If several match, the first one in \
                 the list wins.",
            )),
            &default,
        );

        let error = gtk::Label::new(None);
        error.set_xalign(0.0);
        error.set_line_wrap(true);
        error.set_max_width_chars(60);
        error.style_context().add_class("error");
        error.set_no_show_all(true);
        form.pack_start(&error, false, false, 0);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        buttons.set_halign(gtk::Align::End);
        let cancel = gtk::Button::with_label(tr("Cancel"));
        let save = gtk::Button::with_label(tr("Save"));
        save.style_context().add_class("suggested-action");
        buttons.pack_start(&cancel, false, false, 0);
        buttons.pack_start(&save, false, false, 0);
        form.pack_start(&buttons, false, false, 0);

        let page = p.clone();
        cancel.connect_clicked(move |_| {
            page.close_form();
            page.add.grab_focus();
        });
        let (page, n, c, m) = (p.clone(), name.clone(), command.clone(), matches.clone());
        save.connect_clicked(weak!(self, app, |_| {
            let result = actions::parse_command(&c.text()).and_then(|command| {
                let on: Vec<String> = KINDS
                    .iter()
                    .zip(&checks)
                    .filter(|(_, c)| c.is_active())
                    .map(|(k, _)| k.as_str().to_string())
                    .collect();
                if on.is_empty() {
                    return Err(tr("Check at least one item type.").to_string());
                }
                let new = Action {
                    name: n.text().trim().to_string(),
                    kinds: if on.len() == KINDS.len() { vec![] } else { on },
                    matches: m.text().to_string(),
                    command,
                    default: default.is_active(),
                    output: match output.active_id().as_deref() {
                        Some("none") => String::new(),
                        Some(o) => o.to_string(),
                        None => a.output.clone(), // a value written by hand that we don't know
                    },
                    stdin: stdin.is_active(),
                };
                actions::validate(&new).map(|()| new)
            });
            match result {
                Err(e) => {
                    crate::debug!("actions: not saved ({e})");
                    error.set_text(&e);
                    error.show();
                    page.scroll(true); // the message is at the end of the form
                }
                Ok(new) => {
                    let mut at = 0;
                    app.update_cfg(|cfg| {
                        // Looked up by content: the list may have changed from config.toml.
                        let old = original
                            .as_ref()
                            .and_then(|o| cfg.actions.iter().position(|x| x == o));
                        at = old.unwrap_or(cfg.actions.len());
                        match old {
                            Some(i) => cfg.actions[i] = new,
                            None => cfg.actions.push(new),
                        }
                    });
                    page.close_form();
                    page.focus(at, EDIT);
                }
            }
        }));
        // Enter in any field saves.
        for e in [&name, &command, &matches] {
            let s = save.clone();
            e.connect_activate(move |_| s.clicked());
        }
        p.stack.add_named(&form, "form");
        form.show_all();
        p.stack.set_visible_child_name("form");
        p.scroll(false);
        name.grab_focus();
    }
}

impl ActionsPage {
    /// Takes the page to the bottom or the top, once GTK has computed its new height.
    fn scroll(&self, bottom: bool) {
        let sw = self.stack.ancestor(gtk::ScrolledWindow::static_type());
        let Some(sw) = sw.and_then(|w| w.downcast::<gtk::ScrolledWindow>().ok()) else {
            return;
        };
        glib::timeout_add_local_once(Duration::from_millis(50), move || {
            let v = sw.vadjustment();
            v.set_value(if bottom { v.upper() } else { 0.0 });
        });
    }

    fn close_form(&self) {
        self.stack.set_visible_child_name("list");
        if let Some(f) = self.stack.child_by_name("form") {
            self.stack.remove(&f);
        }
    }

    /// Focus on a button of row `i` (or on the edit one, if that one became disabled).
    fn focus(&self, i: usize, button: usize) {
        let Some(hb) = self
            .list
            .children()
            .get(i)
            .and_then(|r| r.clone().downcast::<gtk::Box>().ok())
        else {
            return;
        };
        let c = hb.children(); // [text, up, down, edit, delete]
        match c.get(button + 1).filter(|b| b.is_sensitive()) {
            Some(b) => b.grab_focus(),
            None => c[EDIT + 1].grab_focus(),
        }
    }
}
