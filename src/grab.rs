//! Global shortcuts without the desktop's help (ADR-035): where Cinnamon's settings aren't available
//! (other X11 desktops, or inside Flatpak), CinnaClip asks the X server for its combinations while it
//! is running. Everything happens in the GTK thread: the connection's socket is one more source of the
//! main loop.
use crate::i18n::tr;
use crate::shortcuts::{Overrides, SHORTCUTS, binding_for};
use gtk::{gdk, glib};
use std::os::fd::AsRawFd;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, ModMask};
use x11rb::rust_connection::RustConnection;

/// Caps Lock and Num Lock count as modifiers for X: each combination is requested with and without them.
const LOCKS: [ModMask; 2] = [ModMask::LOCK, ModMask::M2];

/// `<Primary><Super>v` → (modifiers, "v"). None if it is empty or has a modifier X can't grab.
fn parse(accel: &str) -> Option<(ModMask, &str)> {
    let mut rest = accel.trim();
    let mut mods = ModMask::from(0u16);
    while let Some(r) = rest.strip_prefix('<') {
        let end = r.find('>')?;
        mods |= match r[..end].to_ascii_lowercase().as_str() {
            "primary" | "control" | "ctrl" => ModMask::CONTROL,
            "shift" => ModMask::SHIFT,
            "alt" | "mod1" => ModMask::M1,
            "super" | "mod4" => ModMask::M4,
            _ => return None,
        };
        rest = r[end + 1..].trim_start();
    }
    // Without a modifier, the key would stop working in every other app.
    (!rest.is_empty() && rest != "disabled" && mods != ModMask::from(0u16)).then_some((mods, rest))
}

/// Tells real presses from the repetitions of a key held down, which X sends as a release and a press
/// with the same time.
#[derive(Default)]
struct Repeat {
    released: Option<(u8, u32)>,
}

impl Repeat {
    fn release(&mut self, key: u8, time: u32) {
        self.released = Some((key, time));
    }
    fn is_real_press(&self, key: u8, time: u32) -> bool {
        self.released != Some((key, time))
    }
}

/// The combinations in use. Dropping it closes the connection, and X releases them.
pub struct Grabs {
    source: Option<glib::SourceId>,
}

impl Drop for Grabs {
    fn drop(&mut self) {
        if let Some(s) = self.source.take() {
            s.remove();
        }
    }
}

pub enum Signal {
    /// Option of the shortcut pressed ("--clipboard"…).
    Pressed(&'static str),
    /// The keyboard layout changed: the keys have to be requested again.
    KeyboardChanged,
}

/// Requests the shortcuts. Returns also those that could not be obtained: (title, combination).
pub fn start(
    overrides: &Overrides,
    on_signal: impl Fn(Signal) + 'static,
) -> Result<(Grabs, Vec<(String, String)>), String> {
    let (conn, screen) = x11rb::connect(None).map_err(|e| e.to_string())?;
    let root = conn.setup().roots[screen].root;
    let mut keys: Vec<(u8, ModMask, &'static str)> = vec![];
    let mut symbols: Vec<(u32, Option<u8>)> = vec![];
    let mut taken = vec![];
    for (title, flag, _) in SHORTCUTS {
        let accel = binding_for(flag, overrides);
        if accel.is_empty() {
            continue;
        }
        let key = parse(&accel).and_then(|(mods, name)| {
            let sym = *gdk::keys::Key::from_name(name);
            let code = crate::x11::keycode(&conn, sym);
            symbols.push((sym, code));
            Some((code?, mods))
        });
        match key {
            Some((code, mods)) if grab(&conn, root, code, mods) => keys.push((code, mods, flag)),
            _ => taken.push((tr(title).to_string(), accel)),
        }
    }
    let _ = conn.flush();
    crate::debug!("grab: {} shortcuts, {} taken", keys.len(), taken.len());

    let fd = conn.stream().as_raw_fd();
    let mut repeat = Repeat::default();
    let source = glib::unix_fd_add_local(fd, glib::IOCondition::IN, move |_, _| {
        loop {
            match conn.poll_for_event() {
                Ok(Some(Event::KeyPress(e))) => {
                    if repeat.is_real_press(e.detail, e.time) {
                        let state = ModMask::from(u16::from(e.state) & MODS);
                        if let Some(k) = keys.iter().find(|k| k.0 == e.detail && k.1 == state) {
                            on_signal(Signal::Pressed(k.2));
                        }
                    }
                }
                Ok(Some(Event::KeyRelease(e))) => repeat.release(e.detail, e.time),
                // It also comes when nothing that matters changed. Requesting the keys again leaves
                // an instant without them, so only if some key moved.
                Ok(Some(Event::MappingNotify(_))) => {
                    let moved = symbols
                        .iter()
                        .any(|(sym, code)| crate::x11::keycode(&conn, *sym) != *code);
                    if moved {
                        on_signal(Signal::KeyboardChanged);
                    }
                }
                Ok(Some(_)) => {}
                Ok(None) => return glib::ControlFlow::Continue,
                Err(e) => {
                    crate::debug!("grab: connection lost ({e})");
                    return glib::ControlFlow::Break;
                }
            }
        }
    });
    Ok((
        Grabs {
            source: Some(source),
        },
        taken,
    ))
}

/// Shift, Control, Alt and Super: the modifiers compared (not the locks).
const MODS: u16 = 0x1 | 0x4 | 0x8 | 0x40;

fn grab(conn: &RustConnection, root: u32, key: u8, mods: ModMask) -> bool {
    let none = ModMask::from(0u16);
    let [caps, num] = LOCKS;
    let ok = [none, caps, num, caps | num].iter().all(|extra| {
        conn.grab_key(
            false,
            root,
            mods | *extra,
            key,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
        )
        .is_ok_and(|c| c.check().is_ok())
    });
    if !ok {
        let _ = conn.ungrab_key(key, root, ModMask::ANY);
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_combinations() {
        let m = |s: &str| parse(s).map(|(m, k)| (u16::from(m), k.to_string()));
        assert_eq!(m("<Super>v"), Some((0x40, "v".into())));
        assert_eq!(
            m("<Primary><Super><Shift>v"),
            Some((0x4 | 0x40 | 0x1, "v".into()))
        );
        assert_eq!(m("<Alt>Insert"), Some((0x8, "Insert".into())));
        assert_eq!(m("v"), None, "never a bare key");
        assert_eq!(m("<Hyper>v"), None);
        assert_eq!(m("<Super>"), None);
        assert_eq!(m(""), None);
        for (_, flag, accel) in SHORTCUTS {
            assert!(parse(accel).is_some(), "{flag}");
        }
    }

    #[test]
    fn a_key_held_down_counts_once() {
        let mut r = Repeat::default();
        assert!(r.is_real_press(55, 100));
        r.release(55, 600);
        assert!(!r.is_real_press(55, 600), "repetition");
        r.release(55, 700);
        assert!(r.is_real_press(55, 780), "pressed again");
        assert!(r.is_real_press(54, 700), "another key");
    }
}
