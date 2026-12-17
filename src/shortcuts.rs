//! Atajos globales de Cinnamon ("atajos personalizados") registrados con `gio::Settings`, sin Python.
//!
//! Cinnamon guarda los atajos personalizados en `org.cinnamon.desktop.keybindings custom-list`
//! (nombres `customN`) y cada uno en el esquema reubicable `…custom-keybinding` bajo
//! `/org/cinnamon/desktop/keybindings/custom-keybindings/customN/` (`name`, `command`, `binding`).
//! La planificación (qué borrar, qué nombres usar, qué choca) es pura y tiene tests; `install` y
//! `remove` solo leen y escriben GSettings.
use gtk::gio;
use gtk::gio::prelude::*;
use std::collections::BTreeSet;

/// (título, opción de la línea de comandos, atajo)
pub const SHORTCUTS: [(&str, &str, &str); 4] = [
    ("Canela: portapapeles", "--clipboard", "<Super>v"),
    ("Canela: emoji", "--emoji", "<Primary><Super>v"),
    ("Canela: mapa de caracteres", "--chars", "<Primary><Super>c"),
    (
        "Canela: modo incógnito",
        "--incognito",
        "<Primary><Super><Shift>v",
    ),
];

const SCHEMA: &str = "org.cinnamon.desktop.keybindings";
const CUSTOM_SCHEMA: &str = "org.cinnamon.desktop.keybindings.custom-keybinding";
const BASE: &str = "/org/cinnamon/desktop/keybindings/custom-keybindings/";
/// Esquemas donde Cinnamon y Muffin guardan sus propios atajos (para detectar conflictos).
const SYSTEM_SCHEMAS: [&str; 4] = [
    "org.cinnamon.desktop.keybindings",
    "org.cinnamon.desktop.keybindings.wm",
    "org.cinnamon.desktop.keybindings.media-keys",
    "org.cinnamon.muffin.keybindings",
];

/// Un atajo personalizado existente.
#[derive(Clone, Debug, PartialEq)]
pub struct Custom {
    pub id: String,
    pub name: String,
    pub command: String,
    pub binding: Vec<String>,
}

/// ¿Este atajo personalizado es de Canela? (lo creó este código o el viejo shortcuts.py)
pub fn is_ours(command: &str) -> bool {
    command.contains("canela") && SHORTCUTS.iter().any(|(_, flag, _)| command.contains(flag))
}

/// Forma canónica de un atajo para comparar: modificadores ordenados + tecla en minúsculas.
/// `<Primary><Super>V` y `<Super><Control>v` dan lo mismo. `None` si está vacío o desactivado.
pub fn normalize(accel: &str) -> Option<String> {
    let mut rest = accel.trim();
    let mut mods = BTreeSet::new();
    while let Some(r) = rest.strip_prefix('<') {
        let end = r.find('>')?;
        let m = r[..end].to_ascii_lowercase();
        mods.insert(match m.as_str() {
            "primary" | "control" | "ctrl" | "ctl" => "control".to_string(),
            "alt" | "mod1" => "alt".to_string(),
            "super" | "mod4" => "super".to_string(),
            _ => m,
        });
        rest = &r[end + 1..];
    }
    let key = rest.trim().to_ascii_lowercase();
    if key.is_empty() || key == "disabled" {
        return None;
    }
    Some(
        mods.into_iter()
            .chain(std::iter::once(key))
            .collect::<Vec<_>>()
            .join("+"),
    )
}

/// Qué hacer para instalar (o quitar) los atajos de Canela.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    /// Entradas viejas de Canela a borrar.
    pub reset: Vec<String>,
    /// (id customN, título, comando, atajo) a escribir.
    pub add: Vec<(String, String, String, String)>,
    /// (título, atajo, con qué choca): no se registran para no pisar otro atajo.
    pub conflicts: Vec<(String, String, String)>,
    /// `custom-list` final.
    pub list: Vec<String>,
}

/// Planifica la instalación. `others` son los atajos que no son de Canela: (quién, atajos).
/// Con `exe = None` planifica la desinstalación (solo borra lo de Canela).
pub fn plan(
    list: &[String],
    customs: &[Custom],
    others: &[(String, Vec<String>)],
    exe: Option<&str>,
) -> Plan {
    let ours = |id: &str| customs.iter().any(|c| c.id == id && is_ours(&c.command));
    let mut p = Plan {
        reset: list.iter().filter(|id| ours(id)).cloned().collect(),
        list: list.iter().filter(|id| !ours(id)).cloned().collect(),
        ..Plan::default()
    };
    let Some(exe) = exe else { return p };
    let exe = if exe.contains(' ') {
        format!("'{exe}'")
    } else {
        exe.to_string()
    };
    let mut used: BTreeSet<String> = p.list.iter().cloned().collect();
    let mut n = 0;
    for (title, flag, binding) in SHORTCUTS {
        let key = normalize(binding);
        if let Some((who, _)) = others.iter().find(|(_, bs)| {
            bs.iter()
                .any(|b| normalize(b).is_some() && normalize(b) == key)
        }) {
            p.conflicts
                .push((title.into(), binding.into(), who.clone()));
            continue;
        }
        while used.contains(&format!("custom{n}")) {
            n += 1;
        }
        let id = format!("custom{n}");
        used.insert(id.clone());
        p.list.push(id.clone());
        p.add
            .push((id, title.into(), format!("{exe} {flag}"), binding.into()));
    }
    p
}

fn schema(id: &str) -> Option<gio::SettingsSchema> {
    // Settings::new aborta el proceso si el esquema no existe: siempre comprobar antes.
    gio::SettingsSchemaSource::default()?.lookup(id, true)
}

/// ¿Hay Cinnamon (sus esquemas de atajos) en este sistema?
pub fn available() -> bool {
    schema(SCHEMA).is_some() && schema(CUSTOM_SCHEMA).is_some()
}

/// ¿Se puede usar como parte de la ruta de GSettings? Con un id vacío o con '/' la ruta sería
/// inválida y GLib abortaría el proceso; esos se dejan en la lista sin abrirlos.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn custom_settings(id: &str) -> gio::Settings {
    gio::Settings::with_path(CUSTOM_SCHEMA, &format!("{BASE}{id}/"))
}

/// Atajos que no son de Canela: (quién, sus combinaciones).
type Others = Vec<(String, Vec<String>)>;

/// Lee los atajos personalizados y los del sistema que no son de Canela.
fn read() -> (Vec<String>, Vec<Custom>, Others) {
    let root = gio::Settings::new(SCHEMA);
    let list: Vec<String> = root
        .strv("custom-list")
        .iter()
        .map(|s| s.to_string())
        .collect();
    let customs: Vec<Custom> = list
        .iter()
        .filter(|id| valid_id(id))
        .map(|id| {
            let s = custom_settings(id);
            Custom {
                id: id.clone(),
                name: s.string("name").into(),
                command: s.string("command").into(),
                binding: s.strv("binding").iter().map(|b| b.to_string()).collect(),
            }
        })
        .collect();
    let mut others: Others = customs
        .iter()
        .filter(|c| !is_ours(&c.command))
        .map(|c| {
            (
                format!("el atajo personalizado «{}»", c.name),
                c.binding.clone(),
            )
        })
        .collect();
    for id in SYSTEM_SCHEMAS {
        let Some(sch) = schema(id) else { continue };
        let s = gio::Settings::new(id);
        for key in sch.list_keys() {
            if key == "custom-list" || sch.key(&key).value_type().as_str() != "as" {
                continue;
            }
            let v: Vec<String> = s.strv(&key).iter().map(|b| b.to_string()).collect();
            others.push((format!("«{key}» de Cinnamon ({id})"), v));
        }
    }
    (list, customs, others)
}

fn apply(p: &Plan) {
    for id in &p.reset {
        let s = custom_settings(id);
        for key in ["name", "command", "binding"] {
            s.reset(key);
        }
    }
    for (id, title, command, binding) in &p.add {
        let s = custom_settings(id);
        let _ = s.set_string("name", title);
        let _ = s.set_string("command", command);
        let _ = s.set_strv("binding", [binding.as_str()]);
    }
    // Volver a escribir la lista hace que Cinnamon recargue los atajos.
    let refs: Vec<&str> = p.list.iter().map(String::as_str).collect();
    let _ = gio::Settings::new(SCHEMA).set_strv("custom-list", refs.as_slice());
    gio::Settings::sync();
}

/// Registra (o vuelve a registrar) los atajos de Canela apuntando a `exe`. Idempotente.
pub fn install(exe: &str) -> Result<Plan, String> {
    if !available() {
        return Err("no se encontró Cinnamon (esquema org.cinnamon.desktop.keybindings)".into());
    }
    let (list, customs, others) = read();
    let p = plan(&list, &customs, &others, Some(exe));
    apply(&p);
    Ok(p)
}

/// Quita los atajos de Canela, sin tocar los demás.
pub fn remove() -> Result<Plan, String> {
    if !available() {
        return Err("no se encontró Cinnamon (esquema org.cinnamon.desktop.keybindings)".into());
    }
    let (list, customs, others) = read();
    let p = plan(&list, &customs, &others, None);
    apply(&p);
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: &str, name: &str, command: &str, binding: &str) -> Custom {
        Custom {
            id: id.into(),
            name: name.into(),
            command: command.into(),
            binding: vec![binding.into()],
        }
    }
    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn normaliza_atajos() {
        assert_eq!(
            normalize("<Primary><Super>V").as_deref(),
            Some("control+super+v")
        );
        assert_eq!(
            normalize("<Super><Control>v"),
            normalize("<Primary><Super>v")
        );
        assert_eq!(normalize("<Super>v").as_deref(), Some("super+v"));
        assert_ne!(normalize("<Super>v"), normalize("<Super><Shift>v"));
        assert_eq!(normalize(""), None);
        assert_eq!(normalize("disabled"), None);
        assert_eq!(normalize("<Super"), None);
    }

    #[test]
    fn reconoce_los_de_canela() {
        assert!(is_ours("/home/a/.local/bin/canela --clipboard"));
        assert!(is_ours("'/opt/mi carpeta/canela' --emoji"));
        assert!(!is_ours("flameshot gui"));
        assert!(!is_ours("canela-de-otro --algo"));
    }

    #[test]
    fn instalacion_nueva() {
        let p = plan(&[], &[], &[], Some("/usr/bin/canela"));
        assert_eq!(p.list, ids(&["custom0", "custom1", "custom2", "custom3"]));
        assert_eq!(p.add[0].2, "/usr/bin/canela --clipboard");
        assert_eq!(p.add[0].3, "<Super>v");
        assert!(p.reset.is_empty() && p.conflicts.is_empty());
    }

    #[test]
    fn idempotente_y_respeta_los_ajenos() {
        let list = ids(&["custom0", "custom1", "custom2"]);
        let customs = [
            c(
                "custom0",
                "Canela: portapapeles",
                "/x/canela --clipboard",
                "<Super><Shift>v",
            ),
            c("custom1", "Captura", "flameshot gui", "Print"),
            c(
                "custom2",
                "Canela: emoji",
                "/x/canela --emoji",
                "<Primary><Super>v",
            ),
        ];
        let others = [("Captura".to_string(), vec!["Print".to_string()])];
        let p = plan(&list, &customs, &others, Some("/x/canela"));
        assert_eq!(
            p.reset,
            ids(&["custom0", "custom2"]),
            "se borran las viejas de Canela"
        );
        assert!(
            p.list.contains(&"custom1".to_string()),
            "el ajeno se conserva"
        );
        assert_eq!(p.add.len(), 4);
        assert!(
            p.add.iter().all(|(id, ..)| id != "custom1"),
            "no reutiliza el id ajeno"
        );
        assert_eq!(p.list.len(), 5, "1 ajeno + 4 de Canela, sin duplicados");
    }

    #[test]
    fn desinstalar_solo_quita_lo_de_canela() {
        let list = ids(&["custom0", "custom1"]);
        let customs = [
            c(
                "custom0",
                "Canela: portapapeles",
                "canela --clipboard",
                "<Super>v",
            ),
            c("custom1", "Terminal", "gnome-terminal", "<Primary><Alt>t"),
        ];
        let p = plan(&list, &customs, &[], None);
        assert_eq!(p.reset, ids(&["custom0"]));
        assert_eq!(p.list, ids(&["custom1"]));
        assert!(p.add.is_empty());
    }

    #[test]
    fn no_pisa_atajos_en_conflicto() {
        let others = [
            (
                "«show-desktop» de Cinnamon".to_string(),
                vec!["<Super>d".to_string()],
            ),
            (
                "el atajo personalizado «Notas»".to_string(),
                vec!["<Super><Control>V".to_string()],
            ),
        ];
        let p = plan(&[], &[], &others, Some("/usr/bin/canela"));
        assert_eq!(p.conflicts.len(), 1);
        assert_eq!(p.conflicts[0].0, "Canela: emoji");
        assert!(p.conflicts[0].2.contains("Notas"));
        assert_eq!(p.add.len(), 3, "los demás sí se registran");
    }

    #[test]
    fn ids_validos() {
        assert!(valid_id("custom0") && valid_id("__dummy__") && valid_id("mi-atajo"));
        assert!(!valid_id("") && !valid_id("a/b") && !valid_id("custom 1"));
    }

    #[test]
    fn ids_raros_se_conservan_sin_tocarlos() {
        // "" no tiene entrada leída (no es válido): no es de Canela, se conserva tal cual.
        let p = plan(&ids(&["", "custom1"]), &[], &[], Some("/x/canela"));
        assert_eq!(p.list[0], "");
        assert!(p.add.iter().all(|(id, ..)| id != "custom1"));
    }

    #[test]
    fn ruta_con_espacios_entre_comillas() {
        let p = plan(&[], &[], &[], Some("/opt/mi carpeta/canela"));
        assert_eq!(p.add[0].2, "'/opt/mi carpeta/canela' --clipboard");
        assert!(is_ours(&p.add[0].2));
    }
}
