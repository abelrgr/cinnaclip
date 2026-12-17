//! Posición del cursor de texto de la app activa (6.3), por accesibilidad (AT-SPI, por D-Bus):
//! así la ventana puede abrirse donde estás escribiendo y no donde quedó el ratón.
//!
//! 1. PID de la ventana activa (`_NET_WM_PID`) → la app de AT-SPI con ese PID (lo responde el
//!    propio bus). Solo se pregunta a esa app: preguntarle a todas es lento (Cinnamon tarda >1 s).
//! 2. Camino rápido: `Cache.GetItems` devuelve todo el árbol de la app con estados e interfaces en
//!    una llamada; se busca el control enfocado (FOCUSED) con interfaz Text.
//! 3. Si la app no tiene Cache: recorrido desde su ventana activa (ACTIVE), solo por nodos
//!    visibles (SHOWING), con tope de nodos y de tiempo.
//! 4. `CaretOffset` + `GetCharacterExtents` → rectángulo del cursor en pantalla.
//!
//! Si algo falla o tarda, `None` y se usa el puntero. Las apps GTK3 siempre exponen AT-SPI;
//! Firefox y Chrome solo con la accesibilidad del sistema activada.
//! (Collection.GetMatches existe en GTK3 pero devuelve vacío incluso sin filtros: se probó.)
use gtk::gio;
use gtk::glib::prelude::ToVariant;
use gtk::glib::{self, Variant};
use std::time::{Duration, Instant};

/// Bits de `GetState` (AtspiStateType).
const ACTIVE: u32 = 1;
const FOCUSED: u32 = 12;
const SHOWING: u32 = 25;

const REGISTRY: &str = "org.a11y.atspi.Registry";
const ROOT: &str = "/org/a11y/atspi/accessible/root";
const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const TEXT: &str = "org.a11y.atspi.Text";
/// Tiempo total de la búsqueda y de cada llamada.
const BUDGET: Duration = Duration::from_millis(150);
const CALL_MS: i32 = 80;
const MAX_NODES: usize = 4000;

/// ¿Tiene este conjunto de estados (`au` de AT-SPI: dos palabras de 32 bits) el estado `bit`?
pub fn has_state(words: &[u32], bit: u32) -> bool {
    words
        .get((bit / 32) as usize)
        .is_some_and(|w| w & (1 << (bit % 32)) != 0)
}

/// Dónde abrir la ventana junto al cursor de texto `caret` (x, y, ancho, alto): justo debajo
/// de la línea; si no cabe, justo encima; siempre dentro del área de trabajo `area`.
pub fn place_below(
    caret: (i32, i32, i32, i32),
    area: (i32, i32, i32, i32),
    size: (i32, i32),
) -> (i32, i32) {
    let ((cx, cy, _, ch), (ax, ay, aw, ah), (w, h)) = (caret, area, size);
    let below = cy + ch + 4;
    let y = if below + h <= ay + ah {
        below
    } else {
        cy - h - 4
    };
    (
        cx.clamp(ax, (ax + aw - w).max(ax)),
        y.clamp(ay, (ay + ah - h).max(ay)),
    )
}

type Node = (String, String); // (bus, ruta)

struct Bus {
    conn: gio::DBusConnection,
    deadline: Instant,
}

impl Bus {
    fn call_on(
        &self,
        bus: &str,
        path: &str,
        iface: &str,
        method: &str,
        args: Option<&Variant>,
    ) -> Option<Variant> {
        if Instant::now() > self.deadline {
            return None;
        }
        self.conn
            .call_sync(
                Some(bus),
                path,
                iface,
                method,
                args,
                None,
                gio::DBusCallFlags::NO_AUTO_START,
                CALL_MS,
                gio::Cancellable::NONE,
            )
            .ok()
    }

    fn call(
        &self,
        node: &Node,
        iface: &str,
        method: &str,
        args: Option<&Variant>,
    ) -> Option<Variant> {
        self.call_on(&node.0, &node.1, iface, method, args)
    }

    fn children(&self, node: &Node) -> Vec<Node> {
        self.call(node, ACCESSIBLE, "GetChildren", None)
            .and_then(|v| {
                v.child_value(0)
                    .get::<Vec<(String, glib::variant::ObjectPath)>>()
            })
            .map(|v| v.into_iter().map(|(b, p)| (b, p.to_string())).collect())
            .unwrap_or_default()
    }

    fn state(&self, node: &Node) -> Vec<u32> {
        self.call(node, ACCESSIBLE, "GetState", None)
            .and_then(|v| v.child_value(0).get::<Vec<u32>>())
            .unwrap_or_default()
    }

    fn has_text(&self, node: &Node) -> bool {
        self.call(node, ACCESSIBLE, "GetInterfaces", None)
            .and_then(|v| v.child_value(0).get::<Vec<String>>())
            .is_some_and(|ifs| ifs.iter().any(|i| i == TEXT))
    }

    /// La app de AT-SPI con este PID (pregunta al bus, no a las apps).
    fn app_with_pid(&self, apps: &[Node], pid: u32) -> Option<Node> {
        apps.iter()
            .find(|(bus, _)| {
                self.call_on(
                    "org.freedesktop.DBus",
                    "/org/freedesktop/DBus",
                    "org.freedesktop.DBus",
                    "GetConnectionUnixProcessID",
                    Some(&(bus.as_str(),).to_variant()),
                )
                .and_then(|v| v.child_value(0).get::<u32>())
                    == Some(pid)
            })
            .cloned()
    }

    /// Camino rápido: el árbol entero de la app en una llamada (interfaz Cache).
    fn focused_by_cache(&self, app_bus: &str) -> Option<Node> {
        let v = self.call_on(
            app_bus,
            "/org/a11y/atspi/cache",
            "org.a11y.atspi.Cache",
            "GetItems",
            None,
        )?;
        let items = v.child_value(0);
        for i in 0..items.n_children() {
            // ((so) objeto, (so) app, (so) padre, i, i, as interfaces, s nombre, u rol, s desc, au estados)
            let it = items.child_value(i);
            let states = it.child_value(9).get::<Vec<u32>>().unwrap_or_default();
            if !has_state(&states, FOCUSED) {
                continue;
            }
            let ifaces = it.child_value(5).get::<Vec<String>>().unwrap_or_default();
            if ifaces.iter().any(|x| x == TEXT) {
                let (b, p) = it
                    .child_value(0)
                    .get::<(String, glib::variant::ObjectPath)>()?;
                return Some((b, p.to_string()));
            }
        }
        None
    }

    /// Respaldo: recorrido desde las ventanas activas de `apps`, solo por nodos visibles.
    fn focused_by_walk(&self, apps: &[Node]) -> Option<Node> {
        let frames: Vec<Node> = apps
            .iter()
            .flat_map(|app| self.children(app))
            .filter(|f| has_state(&self.state(f), ACTIVE))
            .collect();
        let mut seen = 0;
        for frame in frames {
            let mut stack = vec![frame];
            while let Some(n) = stack.pop() {
                seen += 1;
                if seen > MAX_NODES || Instant::now() > self.deadline {
                    crate::debug!("cursor: se acabó el tiempo ({seen} nodos)");
                    return None;
                }
                let st = self.state(&n);
                if has_state(&st, FOCUSED) && self.has_text(&n) {
                    return Some(n);
                }
                if has_state(&st, SHOWING) {
                    stack.extend(self.children(&n).into_iter().rev());
                }
            }
        }
        None
    }

    /// Rectángulo del cursor en pantalla (x, y, ancho, alto).
    fn caret(&self, node: &Node) -> Option<(i32, i32, i32, i32)> {
        let off = self
            .call(
                node,
                "org.freedesktop.DBus.Properties",
                "Get",
                Some(&(TEXT, "CaretOffset").to_variant()),
            )?
            .child_value(0)
            .as_variant()?
            .get::<i32>()?;
        // Al final del texto no hay carácter: se mira el anterior y se pone el cursor a su derecha.
        for (o, after) in [(off, false), (off - 1, true)] {
            if o < 0 {
                continue;
            }
            let v = self.call(
                node,
                TEXT,
                "GetCharacterExtents",
                Some(&(o, 0u32).to_variant()),
            )?;
            let (x, y, w, h) = v.get::<(i32, i32, i32, i32)>()?;
            if w > 0 || h > 0 {
                return Some((if after { x + w } else { x }, y, 1, h.max(1)));
            }
        }
        None
    }
}

/// Cursor de texto de la app activa, en coordenadas de pantalla. `None` si no se puede saber.
pub fn position() -> Option<(i32, i32, i32, i32)> {
    let started = Instant::now();
    let session = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    let addr = session
        .call_sync(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            "org.a11y.Bus",
            "GetAddress",
            None,
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            CALL_MS,
            gio::Cancellable::NONE,
        )
        .ok()?
        .child_value(0)
        .get::<String>()?;
    let conn = gio::DBusConnection::for_address_sync(
        &addr,
        gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
            | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
        None,
        gio::Cancellable::NONE,
    )
    .ok()?;
    let bus = Bus {
        conn,
        deadline: started + BUDGET,
    };
    let apps = bus.children(&(REGISTRY.into(), ROOT.into()));
    let active = crate::x11::active_window_pid().and_then(|pid| bus.app_with_pid(&apps, pid));
    let (node, how) = match &active {
        Some(app) => match bus.focused_by_cache(&app.0) {
            Some(n) => (Some(n), "Cache"),
            None => (
                bus.focused_by_walk(std::slice::from_ref(app)),
                "recorrido de la app",
            ),
        },
        None => (bus.focused_by_walk(&apps), "recorrido de todas"),
    };
    let Some(node) = node else {
        crate::debug!(
            "cursor: no hay control de texto enfocado ({how}, {:?})",
            started.elapsed()
        );
        return None;
    };
    let c = bus.caret(&node);
    crate::debug!("cursor: {c:?} ({how}, {:?})", started.elapsed());
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_de_estado() {
        let st = [1 << ACTIVE | 1 << FOCUSED | 1 << SHOWING, 0];
        assert!(has_state(&st, ACTIVE) && has_state(&st, FOCUSED) && has_state(&st, SHOWING));
        assert!(!has_state(&st, 7));
        assert!(has_state(&[0, 1 << 2], 34), "segunda palabra");
        assert!(!has_state(&[], FOCUSED));
    }

    #[test]
    fn debajo_del_cursor_o_encima_si_no_cabe() {
        let area = (0, 0, 1920, 1040);
        assert_eq!(place_below((500, 300, 1, 18), area, (440, 540)), (500, 322));
        // Cerca del borde inferior: encima de la línea.
        assert_eq!(place_below((500, 900, 1, 18), area, (440, 540)), (500, 356));
        // Cerca del borde derecho: se corre hacia dentro.
        assert_eq!(
            place_below((1900, 300, 1, 18), area, (440, 540)).0,
            1920 - 440
        );
    }
}
