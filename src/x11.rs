//! Funciones X11 de bajo nivel: pegar simulando el teclado (XTest),
//! detectar la ventana activa y forzar el foco de nuestra ventana.
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, KEY_PRESS_EVENT,
    KEY_RELEASE_EVENT, MapState,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

const XK_CONTROL_L: u32 = 0xffe3;
const XK_SHIFT_L: u32 = 0xffe1;
const XK_V: u32 = 0x0076;
const XK_INSERT: u32 = 0xff63;

/// Combinaciones para pegar en terminales (`terminal_paste` en config.toml): (valor, nombre).
pub const TERMINAL_PASTE_KEYS: [(&str, &str); 3] = [
    ("ctrl+shift+v", "Ctrl+Shift+V"),
    ("shift+insert", "Shift+Insert"),
    ("ctrl+v", "Ctrl+V"),
];

/// Teclas a pulsar en orden (y a soltar al revés): Ctrl+V en las apps normales; en las
/// terminales, la combinación elegida.
pub fn paste_keysyms(terminal: bool, terminal_key: &str) -> Vec<u32> {
    match (terminal, terminal_key) {
        (true, "shift+insert") => vec![XK_SHIFT_L, XK_INSERT],
        (true, "ctrl+v") | (false, _) => vec![XK_CONTROL_L, XK_V],
        (true, _) => vec![XK_CONTROL_L, XK_SHIFT_L, XK_V],
    }
}

fn connect() -> Option<(RustConnection, u32)> {
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen].root;
    Some((conn, root))
}

fn atom(conn: &RustConnection, name: &str) -> Option<u32> {
    conn.intern_atom(false, name.as_bytes())
        .ok()?
        .reply()
        .ok()
        .map(|r| r.atom)
}

fn keycode(conn: &RustConnection, keysym: u32) -> Option<u8> {
    let setup = conn.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let reply = conn
        .get_keyboard_mapping(min, max - min + 1)
        .ok()?
        .reply()
        .ok()?;
    let per = reply.keysyms_per_keycode as usize;
    reply
        .keysyms
        .chunks(per.max(1))
        .position(|syms| syms.contains(&keysym))
        .map(|i| min + i as u8)
}

fn active(conn: &RustConnection, root: u32) -> Option<u32> {
    let net_active = atom(conn, "_NET_ACTIVE_WINDOW")?;
    conn.get_property(false, root, net_active, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?
        .value32()?
        .next()
        .filter(|w| *w != 0)
}

/// La ventana que tiene el foco, según el gestor de ventanas.
pub fn active_window() -> Option<u32> {
    let (conn, root) = connect()?;
    active(&conn, root)
}

/// ¿La ventana sigue existiendo y a la vista?
pub fn is_viewable(win: u32) -> bool {
    connect()
        .and_then(|(conn, _)| conn.get_window_attributes(win).ok()?.reply().ok())
        .is_some_and(|a| a.map_state == MapState::VIEWABLE)
}

/// WM_CLASS de la ventana que tiene el foco (en minúsculas).
pub fn active_window_class() -> Option<String> {
    let (conn, root) = connect()?;
    let win = active(&conn, root)?;
    let class = conn
        .get_property(false, win, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)
        .ok()?
        .reply()
        .ok()?;
    Some(
        String::from_utf8_lossy(&class.value)
            .replace('\0', " ")
            .to_lowercase(),
    )
}

/// PID del proceso de la ventana que tiene el foco (`_NET_WM_PID`), si lo publica.
pub fn active_window_pid() -> Option<u32> {
    let (conn, root) = connect()?;
    let win = active(&conn, root)?;
    let pid_atom = atom(&conn, "_NET_WM_PID")?;
    conn.get_property(false, win, pid_atom, AtomEnum::CARDINAL, 0, 1)
        .ok()?
        .reply()
        .ok()?
        .value32()?
        .next()
}

/// ¿La ventana activa es una de las terminales de la configuración?
pub fn active_is_terminal(terminal_classes: &[String]) -> bool {
    let class = active_window_class();
    crate::debug!("pegar: ventana activa = {class:?}");
    class
        .map(|c| {
            terminal_classes
                .iter()
                .any(|t| c.contains(&t.to_lowercase()))
        })
        .unwrap_or(false)
}

/// Simula la combinación de pegar (ver `paste_keysyms`) en la ventana activa.
pub fn send_paste(terminal: bool, terminal_key: &str) -> Result<(), String> {
    let (conn, root) = connect().ok_or("no hay conexión con X11")?;
    let codes = paste_keysyms(terminal, terminal_key)
        .into_iter()
        .map(|k| keycode(&conn, k).ok_or(format!("sin keycode para {k:#x}")))
        .collect::<Result<Vec<u8>, String>>()?;
    crate::debug!("pegar: keycodes {codes:?} terminal={terminal} ({terminal_key})");
    let mut seq: Vec<(u8, u8)> = codes.iter().map(|&c| (KEY_PRESS_EVENT, c)).collect();
    seq.extend(codes.iter().rev().map(|&c| (KEY_RELEASE_EVENT, c)));
    // Pequeñas pausas entre eventos: algunas apps (GTK/XI2) ignoran ráfagas instantáneas.
    for (kind, code) in seq {
        conn.xtest_fake_input(kind, code, 0, root, 0, 0, 0)
            .map_err(|e| e.to_string())?;
        conn.flush().map_err(|e| e.to_string())?;
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    conn.sync().map_err(|e| e.to_string())?;
    Ok(())
}

/// Pide al gestor de ventanas (Muffin) que active la ventana indicando que la
/// petición viene de un "pager" (fuente = 2): así evita la prevención de robo de foco.
pub fn activate_window(xid: u32, time: u32) {
    let Some((conn, root)) = connect() else {
        return;
    };
    let Some(net_active) = atom(&conn, "_NET_ACTIVE_WINDOW") else {
        return;
    };
    let ev = ClientMessageEvent::new(32, xid, net_active, [2u32, time, 0, 0, 0]);
    let sent = conn
        .send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            ev,
        )
        .map_err(|e| e.to_string())
        .and_then(|c| c.check().map_err(|e| e.to_string())); // espera al servidor
    if let Err(e) = sent {
        crate::debug!("activar ventana {xid:#x}: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teclas_para_pegar() {
        assert_eq!(paste_keysyms(false, "shift+insert"), [XK_CONTROL_L, XK_V]);
        assert_eq!(
            paste_keysyms(true, "ctrl+shift+v"),
            [XK_CONTROL_L, XK_SHIFT_L, XK_V]
        );
        assert_eq!(paste_keysyms(true, "shift+insert"), [XK_SHIFT_L, XK_INSERT]);
        assert_eq!(paste_keysyms(true, "ctrl+v"), [XK_CONTROL_L, XK_V]);
        assert_eq!(
            paste_keysyms(true, "otra"),
            [XK_CONTROL_L, XK_SHIFT_L, XK_V]
        );
        for (v, _) in TERMINAL_PASTE_KEYS {
            assert!(!paste_keysyms(true, v).is_empty());
        }
    }
}
