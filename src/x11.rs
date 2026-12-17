//! Funciones X11 de bajo nivel: pegar simulando el teclado (XTest),
//! detectar la ventana activa y forzar el foco de nuestra ventana.
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, KEY_PRESS_EVENT, KEY_RELEASE_EVENT,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

const XK_CONTROL_L: u32 = 0xffe3;
const XK_SHIFT_L: u32 = 0xffe1;
const XK_V: u32 = 0x0076;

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

/// WM_CLASS de la ventana que tiene el foco (en minúsculas).
pub fn active_window_class() -> Option<String> {
    let (conn, root) = connect()?;
    let net_active = atom(&conn, "_NET_ACTIVE_WINDOW")?;
    let win = conn
        .get_property(false, root, net_active, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?
        .value32()?
        .next()?;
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
    let net_active = atom(&conn, "_NET_ACTIVE_WINDOW")?;
    let win = conn
        .get_property(false, root, net_active, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?
        .value32()?
        .next()?;
    let pid_atom = atom(&conn, "_NET_WM_PID")?;
    conn.get_property(false, win, pid_atom, AtomEnum::CARDINAL, 0, 1)
        .ok()?
        .reply()
        .ok()?
        .value32()?
        .next()
}

/// Simula Ctrl+V (o Ctrl+Shift+V en terminales) en la ventana activa.
pub fn send_paste(terminal_classes: &[String]) -> Result<(), String> {
    let is_terminal = active_window_class()
        .map(|c| {
            terminal_classes
                .iter()
                .any(|t| c.contains(&t.to_lowercase()))
        })
        .unwrap_or(false);
    let (conn, root) = connect().ok_or("no hay conexión con X11")?;
    let ctrl = keycode(&conn, XK_CONTROL_L).ok_or("sin keycode Control")?;
    let shift = keycode(&conn, XK_SHIFT_L).ok_or("sin keycode Shift")?;
    let v = keycode(&conn, XK_V).ok_or("sin keycode V")?;
    crate::debug!("pegar: keycodes ctrl={ctrl} shift={shift} v={v} terminal={is_terminal}");
    let mut seq: Vec<(u8, u8)> = vec![(KEY_PRESS_EVENT, ctrl)];
    if is_terminal {
        seq.push((KEY_PRESS_EVENT, shift));
    }
    seq.push((KEY_PRESS_EVENT, v));
    seq.push((KEY_RELEASE_EVENT, v));
    if is_terminal {
        seq.push((KEY_RELEASE_EVENT, shift));
    }
    seq.push((KEY_RELEASE_EVENT, ctrl));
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
    let _ = conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        ev,
    );
    let _ = conn.flush();
}
