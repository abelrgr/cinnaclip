//! Panel icon (4.1): StatusNotifierItem with `ksni`. Cinnamon shows it with `xapp-sn-watcher`.
//! `ksni` runs on its own thread: its clicks arrive as `Cmd` through a channel and are handled on
//! the GTK thread (widgets are never touched from the ksni thread).
use super::*;
use ksni::MenuItem;
use ksni::blocking::TrayMethods;
use ksni::menu::{CheckmarkItem, StandardItem};

/// Commands from the icon, run on the GTK thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    Toggle(Mode),
    Incognito,
    Clear,
    Preferences,
    Quit,
}

pub struct CinnaClipTray {
    pub incognito: bool,
    tx: async_channel::Sender<Cmd>,
}

impl CinnaClipTray {
    fn send(&self, c: Cmd) {
        let _ = self.tx.send_blocking(c);
    }
}

/// Symbolic icon (takes the panel's color); a different one in incognito.
pub fn icon_for(incognito: bool) -> &'static str {
    if incognito {
        "view-conceal-symbolic"
    } else {
        icons::symbolic()
    }
}

fn item(label: &str, cmd: Cmd) -> MenuItem<CinnaClipTray> {
    StandardItem {
        label: label.into(),
        activate: Box::new(move |t: &mut CinnaClipTray| t.send(cmd)),
        ..Default::default()
    }
    .into()
}

impl ksni::Tray for CinnaClipTray {
    fn id(&self) -> String {
        crate::APP_ID.into()
    }
    fn title(&self) -> String {
        if self.incognito {
            trf!("{} (incognito)", crate::APP_NAME)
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
                tr("Incognito mode: what you copy is not saved").into()
            } else {
                tr("Click: clipboard history").into()
            },
            ..Default::default()
        }
    }
    /// Left click: open/close the clipboard.
    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(Cmd::Toggle(Mode::Clipboard));
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            item(tr("Clipboard"), Cmd::Toggle(Mode::Clipboard)),
            item(tr("Emoji"), Cmd::Toggle(Mode::Emoji)),
            item(tr("Characters"), Cmd::Toggle(Mode::Chars)),
            MenuItem::Separator,
            CheckmarkItem {
                label: tr("Incognito mode").into(),
                checked: self.incognito,
                activate: Box::new(|t: &mut Self| t.send(Cmd::Incognito)),
                ..Default::default()
            }
            .into(),
            item(
                tr("Clear history (keeps pinned and tagged items)"),
                Cmd::Clear,
            ),
            MenuItem::Separator,
            item(tr("Preferences…"), Cmd::Preferences),
            item(&trf!("Quit {}", crate::APP_NAME), Cmd::Quit),
        ]
    }
}

impl App {
    /// Shows or hides the panel icon (4.2: `show_tray_icon` option, hot-applied).
    pub(crate) fn set_tray(self: &Rc<Self>, on: bool) {
        let running = self.tray.borrow().as_ref().is_some_and(|h| !h.is_closed());
        if on == running {
            return;
        }
        if !on {
            if let Some(h) = self.tray.borrow_mut().take() {
                let _ = h.shutdown(); // no need to wait: the thread closes by itself
            }
            crate::debug!("panel: icon removed");
            return;
        }
        let (tx, rx) = async_channel::unbounded();
        let tray = CinnaClipTray {
            incognito: self.incognito.get(),
            tx,
        };
        // Flatpak doesn't let an app own the usual name of these icons; panels accept it without one.
        match tray.disable_dbus_name(crate::sandbox::in_flatpak()).spawn() {
            Ok(h) => {
                *self.tray.borrow_mut() = Some(h);
                crate::debug!("panel: icon registered");
            }
            // No StatusNotifierWatcher (other desktops): not an error, there is just no icon.
            Err(e) => {
                crate::debug!("panel: no icon ({e})");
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

    /// Tells the icon about an incognito change (changes the icon and the menu checkbox).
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
    fn different_icon_in_incognito() {
        assert_ne!(icon_for(true), icon_for(false));
        assert!(icon_for(false).ends_with("-symbolic") && icon_for(true).ends_with("-symbolic"));
    }

    #[test]
    fn complete_menu() {
        let (tx, rx) = async_channel::unbounded();
        let t = CinnaClipTray {
            incognito: true,
            tx,
        };
        let menu = ksni::Tray::menu(&t);
        let labels: Vec<String> = menu
            .iter()
            .filter_map(|m| match m {
                MenuItem::Standard(s) => Some(s.label.clone()),
                MenuItem::Checkmark(c) => {
                    assert!(c.checked, "the checkbox reflects incognito");
                    Some(c.label.clone())
                }
                _ => None,
            })
            .collect();
        for l in [
            "Clipboard",
            "Emoji",
            "Characters",
            "Incognito mode",
            "Preferences…",
        ] {
            assert!(labels.iter().any(|x| x == l), "missing “{l}”");
        }
        assert!(
            labels.iter().any(|x| x.starts_with("Clear"))
                && labels.iter().any(|x| x.starts_with("Quit"))
        );
        // Activating "Emoji" sends the command through the channel.
        let mut t = t;
        if let MenuItem::Standard(s) = &menu[1] {
            (s.activate)(&mut t);
        }
        assert_eq!(rx.try_recv(), Ok(Cmd::Toggle(Mode::Emoji)));
    }
}
