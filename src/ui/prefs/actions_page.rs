//! Página Acciones de las preferencias: la lista (ordenar, editar, borrar) y el formulario de una
//! acción. Las dos viven en la misma página, en un `gtk::Stack`: sin diálogos.
use super::*;
use crate::actions::{self, Action};

/// Lo que hay que conservar para rehacer la lista cuando cambian las acciones.
#[derive(Clone)]
pub(in crate::ui) struct ActionsPage {
    /// "lista" o "form" (este se crea al abrirlo y se quita al cerrarlo).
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

// Posición de cada botón en la fila de una acción (para devolverle el foco al rehacer la lista).
const UP: usize = 0;
const DOWN: usize = 1;
const EDIT: usize = 2;

fn grid() -> gtk::Grid {
    let g = page();
    for side in ["margin-start", "margin-end", "margin-top", "margin-bottom"] {
        g.set_property(side, 0); // ya los tiene la página
    }
    g
}

fn icon_button(icon: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(Some(icon), gtk::IconSize::Button);
    b.set_relief(gtk::ReliefStyle::None);
    b.set_valign(gtk::Align::Center);
    b.set_tooltip_text(Some(tip));
    b
}

/// Resumen de una acción para la lista: dónde aparece y si se puede usar.
fn summary(a: &Action) -> String {
    let kinds = if a.kinds.is_empty() {
        tr("cualquier elemento").to_string()
    } else {
        a.kinds
            .iter()
            .map(|k| Kind::parse(k).label().to_lowercase())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut s = trf!("Aparece en: {}", kinds);
    if !a.matches.is_empty() {
        s.push_str(&trf!(" · solo si el texto coincide con «{}»", a.matches));
    }
    if a.default {
        s.push_str(" · Ctrl+Enter");
    }
    if let Some(prog) = a.command.first()
        && glib::find_program_in_path(prog).is_none()
    {
        s.push_str(&trf!(" · no disponible: falta instalar «{}»", prog));
    }
    s
}

impl App {
    /// La página, el control que recibe el foco al abrirla y lo necesario para refrescarla.
    pub(super) fn actions_page(self: &Rc<Self>) -> (gtk::Grid, gtk::Widget, ActionsPage) {
        let outer = page();
        let stack = gtk::Stack::new();
        stack.set_vhomogeneous(false); // el formulario es más alto que la lista
        stack.set_hexpand(true);
        outer.attach(&stack, 0, 0, 1, 1);

        let vb = gtk::Box::new(gtk::Orientation::Vertical, 10);
        for text in [
            tr(
                "Las acciones hacen algo con un elemento del historial usando otro programa: buscar el \
                 texto en la web, abrirlo en el editor, ordenar un JSON, convertirlo en código QR…",
            ),
            tr(
                "Para usarlas, abre el portapapeles, haz clic derecho sobre un elemento (o pulsa \
                 Shift+F10) y elige la acción. Las marcadas con Ctrl+Enter se ejecutan directamente \
                 con esa tecla.",
            ),
        ] {
            let l = gtk::Label::new(Some(text));
            l.set_xalign(0.0);
            l.set_line_wrap(true);
            l.set_max_width_chars(60);
            vb.pack_start(&l, false, false, 0);
        }
        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        list.set_margin_top(6);
        vb.pack_start(&list, false, false, 0);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let add = gtk::Button::with_label(tr("Agregar acción"));
        let examples = gtk::Button::with_label(tr("Recuperar las de ejemplo"));
        examples.set_tooltip_text(Some(tr(
            "Vuelve a agregar las acciones de ejemplo que hayas borrado",
        )));
        buttons.pack_start(&add, false, false, 0);
        buttons.pack_start(&examples, false, false, 0);
        vb.pack_start(&buttons, false, false, 0);
        stack.add_named(&vb, "lista");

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

    /// Rehace la lista con las acciones de la configuración actual.
    pub(super) fn fill_actions(self: &Rc<Self>, p: &ActionsPage) {
        for c in p.list.children() {
            p.list.remove(&c);
        }
        let all = self.cfg.borrow().actions.clone();
        if all.is_empty() {
            let l = gtk::Label::new(Some(tr("No hay acciones")));
            l.style_context().add_class("dim-label");
            p.list.pack_start(&l, false, false, 0);
        }
        let last = all.len().saturating_sub(1);
        for (i, a) in all.into_iter().enumerate() {
            let hb = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let name = gtk::Label::new(Some(&a.name));
            let help = gtk::Label::new(Some(&summary(&a)));
            help.style_context().add_class("dim-label");
            help.style_context().add_class("status");
            for l in [&name, &help] {
                l.set_xalign(0.0);
                l.set_line_wrap(true);
                l.set_max_width_chars(44);
                text.pack_start(l, false, false, 0);
            }
            hb.pack_start(&text, true, true, 0);

            let up = icon_button("go-up-symbolic", tr("Subir"));
            up.set_sensitive(i > 0);
            let down = icon_button("go-down-symbolic", tr("Bajar"));
            down.set_sensitive(i < last);
            let edit = icon_button("document-edit-symbolic", tr("Editar"));
            let del = icon_button("user-trash-symbolic", tr("Borrar"));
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
            // Borrar pide un segundo clic, como el resto de la app (sin diálogos).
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
                    b.set_label(tr("¿Borrar?"));
                    b.style_context().add_class("destructive-action");
                }
            }));
            p.list.pack_start(&hb, false, false, 0);
        }
        p.list.show_all();
    }

    /// Formulario para crear una acción o cambiar `original`.
    fn open_action_form(self: &Rc<Self>, p: &ActionsPage, original: Option<Action>) {
        p.close_form();
        let a = original.clone().unwrap_or_else(|| Action {
            kinds: vec!["text".into()],
            ..Action::default()
        });
        let g = grid();
        let title = gtk::Label::new(None);
        title.set_markup(&format!(
            "<b>{}</b>",
            if original.is_some() {
                tr("Cambiar acción")
            } else {
                tr("Acción nueva")
            }
        ));
        title.set_xalign(0.0);
        g.attach(&title, 0, 0, 2, 1);

        let name = gtk::Entry::new();
        name.set_text(&a.name);
        block(&g, tr("Nombre"), tr("El que verás en el menú."), &name);

        let command = gtk::Entry::new();
        command.set_text(&actions::format_command(&a.command));
        command.style_context().add_class("mono");
        block(
            &g,
            tr("Comando"),
            tr(
                "El programa y sus argumentos. Si un argumento lleva espacios, ponlo entre comillas. \
                 Con estos botones insertas los datos del elemento:",
            ),
            &command,
        );
        // Insertan la variable donde está el cursor del comando.
        let vars = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        for (var, label, tip) in [
            ("{text}", tr("Texto"), tr("El texto, tal cual")),
            (
                "{text_url}",
                tr("Texto para URL"),
                tr("El texto, codificado para ponerlo en una dirección web"),
            ),
            ("{path}", tr("Ruta"), tr("La ruta del archivo o la imagen")),
            (
                "{uri}",
                tr("Dirección"),
                tr("El enlace, o la dirección file:// del archivo o la imagen"),
            ),
            (
                "{file}",
                tr("Archivo con el texto"),
                tr("La ruta de un archivo temporal que contiene el texto"),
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
        let r = next_row(&g);
        g.attach(&vars, 0, r, 2, 1);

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
            tr("Aparece en"),
            tr("Los tipos de elemento que muestran esta acción."),
            &kinds,
        );

        let matches = gtk::Entry::new();
        matches.set_text(&a.matches);
        matches.style_context().add_class("mono");
        block(
            &g,
            tr("Solo si el texto coincide con (opcional)"),
            tr("Una expresión regular. Por ejemplo, ^[0-9]+$ la muestra solo en números."),
            &matches,
        );

        let output = gtk::ComboBoxText::new();
        output.append(Some("none"), tr("Nada"));
        output.append(Some("copy"), tr("Copiarlo"));
        output.append(Some("paste"), tr("Copiarlo y pegarlo"));
        output.append(Some("image"), tr("Pegarlo como imagen PNG"));
        output.set_active_id(Some(if a.output.is_empty() {
            "none"
        } else {
            &a.output
        }));
        row(
            &g,
            tr("Qué hacer con el resultado"),
            Some(tr("Con lo que imprime el programa al terminar.")),
            &output,
        );
        let stdin = switch(a.stdin);
        row(
            &g,
            tr("Enviar el texto por la entrada estándar"),
            Some(tr("Para programas que leen de ahí, como jq, sort o wc.")),
            &stdin,
        );
        let default = switch(a.default);
        row(
            &g,
            tr("Ejecutar con Ctrl+Enter"),
            Some(tr(
                "Reemplaza lo que hace Ctrl+Enter en esos elementos. Si varias coinciden, gana la \
                 primera de la lista.",
            )),
            &default,
        );

        let error = gtk::Label::new(None);
        error.set_xalign(0.0);
        error.set_line_wrap(true);
        error.set_max_width_chars(60);
        error.style_context().add_class("error");
        error.set_no_show_all(true);
        let r = next_row(&g);
        g.attach(&error, 0, r, 2, 1);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        buttons.set_halign(gtk::Align::End);
        let cancel = gtk::Button::with_label(tr("Cancelar"));
        let save = gtk::Button::with_label(tr("Guardar"));
        save.style_context().add_class("suggested-action");
        buttons.pack_start(&cancel, false, false, 0);
        buttons.pack_start(&save, false, false, 0);
        g.attach(&buttons, 0, r + 1, 2, 1);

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
                    return Err(tr("Marca al menos un tipo de elemento.").to_string());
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
                        None => a.output.clone(), // un valor escrito a mano que no conocemos
                    },
                    stdin: stdin.is_active(),
                };
                actions::validate(&new).map(|()| new)
            });
            match result {
                Err(e) => {
                    crate::debug!("acciones: no se guarda ({e})");
                    error.set_text(&e);
                    error.show();
                    page.scroll(true); // el mensaje está al final del formulario
                }
                Ok(new) => {
                    let mut at = 0;
                    app.update_cfg(|cfg| {
                        // Se busca por contenido: la lista pudo cambiar desde config.toml.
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
        // Enter en cualquier campo guarda.
        for e in [&name, &command, &matches] {
            let s = save.clone();
            e.connect_activate(move |_| s.clicked());
        }
        p.stack.add_named(&g, "form");
        g.show_all();
        p.stack.set_visible_child_name("form");
        p.scroll(false);
        name.grab_focus();
    }
}

impl ActionsPage {
    /// Lleva la página al final o al principio, cuando GTK ya calculó su alto nuevo.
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
        self.stack.set_visible_child_name("lista");
        if let Some(f) = self.stack.child_by_name("form") {
            self.stack.remove(&f);
        }
    }

    /// Foco en un botón de la fila `i` (o en el de editar, si ese quedó desactivado).
    fn focus(&self, i: usize, button: usize) {
        let Some(hb) = self
            .list
            .children()
            .get(i)
            .and_then(|r| r.clone().downcast::<gtk::Box>().ok())
        else {
            return;
        };
        let c = hb.children(); // [texto, subir, bajar, editar, borrar]
        match c.get(button + 1).filter(|b| b.is_sensitive()) {
            Some(b) => b.grab_focus(),
            None => c[EDIT + 1].grab_focus(),
        }
    }
}
