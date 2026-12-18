//! Icono en el panel (4.1): StatusNotifierItem con `ksni`. Cinnamon lo muestra con
//! `xapp-sn-watcher`. `ksni` corre en su propio hilo: sus clics llegan como `Cmd` por un canal
//! y se atienden en el hilo de GTK (nunca se tocan widgets desde el hilo de ksni).
use super::*;
use ksni::MenuItem;
use ksni::blocking::TrayMethods;
use ksni::menu::{CheckmarkItem, StandardItem};

/// Órdenes del icono, ejecutadas en el hilo de GTK.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    Toggle(Mode),
    Incognito,
    Clear,
    Preferences,
    Quit,
}

pub struct CanelaTray {
    pub incognito: bool,
    tx: async_channel::Sender<Cmd>,
}

impl CanelaTray {
    fn send(&self, c: Cmd) {
        let _ = self.tx.send_blocking(c);
    }
}

/// Icono simbólico (toma el color del panel); distinto en incógnito.
pub fn icon_for(incognito: bool) -> &'static str {
    if incognito {
        "view-conceal-symbolic"
    } else {
        icons::symbolic()
    }
}

fn item(label: &str, cmd: Cmd) -> MenuItem<CanelaTray> {
    StandardItem {
        label: label.into(),
        activate: Box::new(move |t: &mut CanelaTray| t.send(cmd)),
        ..Default::default()
    }
    .into()
}

impl ksni::Tray for CanelaTray {
    fn id(&self) -> String {
        crate::APP_ID.into()
    }
    fn title(&self) -> String {
        if self.incognito {
            trf!("{} (incógnito)", crate::APP_NAME)
        } else {
            crate::APP_NAME.into()
        }
    }
    fn icon_name(&self) -> String {
        icon_for(self.incognito).into()
    }
    fn icon_theme_path(&self) -> String {
        icons::panel_path().into()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: self.title(),
            description: if self.incognito {
                tr("Modo incógnito: no se guarda lo que copies").into()
            } else {
                tr("Clic: historial del portapapeles").into()
            },
            ..Default::default()
        }
    }
    /// Clic izquierdo: abrir/cerrar el portapapeles.
    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(Cmd::Toggle(Mode::Clipboard));
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            item(tr("Portapapeles"), Cmd::Toggle(Mode::Clipboard)),
            item(tr("Emoji"), Cmd::Toggle(Mode::Emoji)),
            item(tr("Caracteres"), Cmd::Toggle(Mode::Chars)),
            MenuItem::Separator,
            CheckmarkItem {
                label: tr("Modo incógnito").into(),
                checked: self.incognito,
                activate: Box::new(|t: &mut Self| t.send(Cmd::Incognito)),
                ..Default::default()
            }
            .into(),
            item(
                tr("Limpiar historial (conserva fijados y etiquetados)"),
                Cmd::Clear,
            ),
            MenuItem::Separator,
            item(tr("Preferencias…"), Cmd::Preferences),
            item(&trf!("Salir de {}", crate::APP_NAME), Cmd::Quit),
        ]
    }
}

impl App {
    /// Muestra u oculta el icono del panel (4.2: opción `show_tray_icon`, en caliente).
    pub(crate) fn set_tray(self: &Rc<Self>, on: bool) {
        let running = self.tray.borrow().as_ref().is_some_and(|h| !h.is_closed());
        if on == running {
            return;
        }
        if !on {
            if let Some(h) = self.tray.borrow_mut().take() {
                let _ = h.shutdown(); // no hace falta esperar: el hilo se cierra solo
            }
            crate::debug!("panel: icono quitado");
            return;
        }
        let (tx, rx) = async_channel::unbounded();
        let tray = CanelaTray {
            incognito: self.incognito.get(),
            tx,
        };
        match tray.spawn() {
            Ok(h) => {
                *self.tray.borrow_mut() = Some(h);
                crate::debug!("panel: icono registrado");
            }
            // Sin StatusNotifierWatcher (otros escritorios): no es un error, solo no hay icono.
            Err(e) => {
                crate::debug!("panel: sin icono ({e})");
                return;
            }
        }
        let w = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            while let Ok(cmd) = rx.recv().await {
                let Some(app) = w.upgrade() else { break };
                crate::debug!("panel: {cmd:?}");
                app.tray_cmd(cmd);
            }
        });
    }

    fn tray_cmd(self: &Rc<Self>, cmd: Cmd) {
        match cmd {
            Cmd::Toggle(m) => self.toggle(m),
            Cmd::Incognito => self.set_incognito(!self.incognito.get()),
            Cmd::Clear => {
                self.db.clear(false);
                self.refresh_clipboard();
            }
            Cmd::Preferences => self.show_preferences(None),
            Cmd::Quit => self.gtk_app.quit(),
        }
    }

    /// Avisa al icono de un cambio de incógnito (cambia el icono y la casilla del menú).
    pub(crate) fn tray_incognito(&self, on: bool) {
        if let Some(h) = self.tray.borrow().as_ref() {
            h.update(|t| t.incognito = on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icono_distinto_en_incognito() {
        assert_ne!(icon_for(true), icon_for(false));
        assert!(icon_for(false).ends_with("-symbolic") && icon_for(true).ends_with("-symbolic"));
    }

    #[test]
    fn menu_completo() {
        let (tx, rx) = async_channel::unbounded();
        let t = CanelaTray {
            incognito: true,
            tx,
        };
        let menu = ksni::Tray::menu(&t);
        let labels: Vec<String> = menu
            .iter()
            .filter_map(|m| match m {
                MenuItem::Standard(s) => Some(s.label.clone()),
                MenuItem::Checkmark(c) => {
                    assert!(c.checked, "la casilla refleja el incógnito");
                    Some(c.label.clone())
                }
                _ => None,
            })
            .collect();
        for l in [
            "Portapapeles",
            "Emoji",
            "Caracteres",
            "Modo incógnito",
            "Preferencias…",
        ] {
            assert!(labels.iter().any(|x| x == l), "falta «{l}»");
        }
        assert!(
            labels.iter().any(|x| x.starts_with("Limpiar"))
                && labels.iter().any(|x| x.starts_with("Salir"))
        );
        // Activar "Emoji" manda la orden por el canal.
        let mut t = t;
        if let MenuItem::Standard(s) = &menu[1] {
            (s.activate)(&mut t);
        }
        assert_eq!(rx.try_recv(), Ok(Cmd::Toggle(Mode::Emoji)));
    }
}
