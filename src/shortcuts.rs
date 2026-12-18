//! Cinnamon global shortcuts ("custom shortcuts") registered with `gio::Settings`, without Python.
//!
//! Cinnamon stores the custom shortcuts in `org.cinnamon.desktop.keybindings custom-list` (names
//! `customN`) and each one in the relocatable schema `…custom-keybinding` under
//! `/org/cinnamon/desktop/keybindings/custom-keybindings/customN/` (`name`, `command`, `binding`).
//! The planning (what to delete, which names to use, what conflicts) is pure and has tests;
//! `install` and `remove` only read and write GSettings.
use crate::i18n::tr;
use crate::trf;
use gtk::gio;
use gtk::gio::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

/// Shortcuts chosen by the user (`Config::shortcuts`): option → shortcut.
pub type Overrides = BTreeMap<String, String>;

/// (title, command-line option, shortcut)
pub const SHORTCUTS: [(&str, &str, &str); 4] = [
    ("CinnaClip: clipboard", "--clipboard", "<Super>v"),
    ("CinnaClip: emoji", "--emoji", "<Primary><Super>v"),
    ("CinnaClip: character map", "--chars", "<Primary><Super>c"),
    (
        "CinnaClip: incognito mode",
        "--incognito",
        "<Primary><Super><Shift>v",
    ),
];

const SCHEMA: &str = "org.cinnamon.desktop.keybindings";
const CUSTOM_SCHEMA: &str = "org.cinnamon.desktop.keybindings.custom-keybinding";
const BASE: &str = "/org/cinnamon/desktop/keybindings/custom-keybindings/";
/// Schemas where Cinnamon and Muffin store their own shortcuts (to detect conflicts).
const SYSTEM_SCHEMAS: [&str; 4] = [
    "org.cinnamon.desktop.keybindings",
    "org.cinnamon.desktop.keybindings.wm",
    "org.cinnamon.desktop.keybindings.media-keys",
    "org.cinnamon.muffin.keybindings",
];

/// An existing custom shortcut.
#[derive(Clone, Debug, PartialEq)]
pub struct Custom {
    pub id: String,
    pub name: String,
    pub command: String,
    pub binding: Vec<String>,
}

/// Is this custom shortcut CinnaClip's? (created by this code or by the old shortcuts.py)
pub fn is_ours(command: &str) -> bool {
    // "canela" is the app's old name (ADR-031): its shortcuts are replaced by the new ones.
    (command.contains("cinnaclip") || command.contains("canela"))
        && SHORTCUTS.iter().any(|(_, flag, _)| command.contains(flag))
}

/// Canonical form of a shortcut for comparing: sorted modifiers + lowercase key.
/// `<Primary><Super>V` and `<Super><Control>v` give the same. `None` if it is empty or disabled.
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

/// What to do to install (or remove) CinnaClip's shortcuts.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    /// Old CinnaClip entries to delete.
    pub reset: Vec<String>,
    /// (customN id, title, command, shortcut) to write.
    pub add: Vec<(String, String, String, String)>,
    /// (title, shortcut, what it conflicts with): not registered, so as not to overwrite another
    /// one.
    pub conflicts: Vec<(String, String, String)>,
    /// Final `custom-list`.
    pub list: Vec<String>,
}

/// Effective shortcut of an option: the one chosen by the user or the one in `SHORTCUTS`.
pub fn binding_for(flag: &str, overrides: &Overrides) -> String {
    overrides
        .get(flag)
        .cloned()
        .or_else(|| {
            SHORTCUTS
                .iter()
                .find(|s| s.1 == flag)
                .map(|s| s.2.to_string())
        })
        .unwrap_or_default()
}

/// Plans the installation. `others` are the shortcuts that aren't CinnaClip's: (who, shortcuts). With
/// `exe = None` it plans the removal (only deletes what is CinnaClip's).
pub fn plan(
    list: &[String],
    customs: &[Custom],
    others: &[(String, Vec<String>)],
    exe: Option<&str>,
    overrides: &Overrides,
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
    for (title, flag, _) in SHORTCUTS {
        let binding = binding_for(flag, overrides);
        let binding = binding.as_str();
        let key = normalize(binding);
        if let Some((who, _)) = others.iter().find(|(_, bs)| {
            bs.iter()
                .any(|b| normalize(b).is_some() && normalize(b) == key)
        }) {
            p.conflicts
                .push((tr(title).into(), binding.into(), who.clone()));
            continue;
        }
        while used.contains(&format!("custom{n}")) {
            n += 1;
        }
        let id = format!("custom{n}");
        used.insert(id.clone());
        p.list.push(id.clone());
        p.add.push((
            id,
            tr(title).into(),
            format!("{exe} {flag}"),
            binding.into(),
        ));
    }
    p
}

/// Shortcut in Cinnamon's format from a pressed key. `None` if it has no Ctrl, Alt or Super (a
/// global shortcut without them would block the key in every app) or if it is only a modifier.
pub fn accel_from(ctrl: bool, alt: bool, shift: bool, sup: bool, key: &str) -> Option<String> {
    let key = key.trim();
    let modifier_only = key.is_empty()
        || [
            "Control",
            "Shift",
            "Alt",
            "Super",
            "Meta",
            "Hyper",
            "ISO_Level3",
        ]
        .iter()
        .any(|m| key.starts_with(m));
    if modifier_only || !(ctrl || alt || sup) {
        return None;
    }
    let mut s = String::new();
    if ctrl {
        s.push_str("<Primary>");
    }
    if alt {
        s.push_str("<Alt>");
    }
    if sup {
        s.push_str("<Super>");
    }
    if shift {
        s.push_str("<Shift>");
    }
    let key = if key.chars().count() == 1 {
        key.to_lowercase()
    } else {
        key.to_string()
    };
    s.push_str(&key);
    Some(s)
}

/// For display: `<Primary><Super>v` → `Ctrl+Super+V`.
pub fn pretty(accel: &str) -> String {
    let mut rest = accel.trim();
    let mut parts: Vec<String> = Vec::new();
    while let Some(r) = rest.strip_prefix('<') {
        let Some(end) = r.find('>') else { break };
        parts.push(match r[..end].to_ascii_lowercase().as_str() {
            "primary" | "control" | "ctrl" => "Ctrl".into(),
            "alt" | "mod1" => "Alt".into(),
            "super" | "mod4" => "Super".into(),
            "shift" => "Shift".into(),
            m => m.to_string(),
        });
        rest = &r[end + 1..];
    }
    if rest.is_empty() {
        return tr("No shortcut").into();
    }
    parts.push(if rest.chars().count() == 1 {
        rest.to_uppercase()
    } else {
        rest.to_string()
    });
    parts.join("+")
}

/// Can `accel` be used for the option `flag`? `Err(who)` if another shortcut already uses it: a
/// foreign one (`others`) or another of CinnaClip's.
pub fn check_binding(
    flag: &str,
    accel: &str,
    others: &[(String, Vec<String>)],
    overrides: &Overrides,
) -> Result<(), String> {
    let key = normalize(accel).ok_or(tr("empty shortcut"))?;
    for (title, f, _) in SHORTCUTS {
        if f != flag && normalize(&binding_for(f, overrides)).as_deref() == Some(key.as_str()) {
            return Err(trf!("“{}”", tr(title)));
        }
    }
    match others.iter().find(|(_, bs)| {
        bs.iter()
            .any(|b| normalize(b).as_deref() == Some(key.as_str()))
    }) {
        Some((who, _)) => Err(who.clone()),
        None => Ok(()),
    }
}

/// Checks `accel` against the desktop's current shortcuts.
pub fn check(flag: &str, accel: &str, overrides: &Overrides) -> Result<(), String> {
    let others = if available() { read().2 } else { vec![] };
    check_binding(flag, accel, &others, overrides)
}

/// Can the shortcuts be changed from this build? Not in dev (they would point to target/debug and
/// replace those of the installed CinnaClip), except against the tests' own GSettings.
pub fn editable() -> bool {
    !cfg!(debug_assertions) || std::env::var("GSETTINGS_BACKEND").as_deref() == Ok("keyfile")
}

/// Path of this binary, for the shortcuts' command.
pub fn current_exe() -> Option<String> {
    std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

fn schema(id: &str) -> Option<gio::SettingsSchema> {
    // Settings::new aborts the process if the schema doesn't exist: always check first.
    gio::SettingsSchemaSource::default()?.lookup(id, true)
}

/// Is Cinnamon (its shortcut schemas) present on this system?
fn has_schemas() -> bool {
    schema(SCHEMA).is_some() && schema(CUSTOM_SCHEMA).is_some()
}

/// Is this a Cinnamon session, so that its settings take care of the shortcuts? Otherwise, see
/// `grab.rs`. Having the schemas isn't enough: Cinnamon may be installed next to another desktop.
pub fn available() -> bool {
    has_schemas() && is_cinnamon(std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref())
}

/// `XDG_CURRENT_DESKTOP`, for example "X-Cinnamon" or "XFCE". Unknown (ssh, a minimal session): yes.
fn is_cinnamon(desktop: Option<&str>) -> bool {
    desktop.is_none_or(|d| d.trim().is_empty() || d.to_ascii_lowercase().contains("cinnamon"))
}

/// Can it be used as part of the GSettings path? With an empty id or one with '/' the path would be
/// invalid and GLib would abort the process; those are left in the list without opening them.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn custom_settings(id: &str) -> gio::Settings {
    gio::Settings::with_path(CUSTOM_SCHEMA, &format!("{BASE}{id}/"))
}

/// Shortcuts that aren't CinnaClip's: (who, their key combinations).
type Others = Vec<(String, Vec<String>)>;

/// Reads the custom shortcuts and the system ones that aren't CinnaClip's.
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
        .map(|c| (trf!("the custom shortcut “{}”", c.name), c.binding.clone()))
        .collect();
    for id in SYSTEM_SCHEMAS {
        let Some(sch) = schema(id) else { continue };
        let s = gio::Settings::new(id);
        for key in sch.list_keys() {
            if key == "custom-list" || sch.key(&key).value_type().as_str() != "as" {
                continue;
            }
            let v: Vec<String> = s.strv(&key).iter().map(|b| b.to_string()).collect();
            others.push((trf!("Cinnamon's “{}” ({})", key, id), v));
        }
    }
    (list, customs, others)
}

/// Cinnamon only reads the shortcuts again when the list changes: with the same one, it would keep
/// running the old commands until the next login. Like its own settings (`KeybindingTable.py`), an
/// entry that Cinnamon ignores is added or removed.
fn ensure_changes(current: &[String], list: &mut Vec<String>) {
    const DUMMY: &str = "__dummy__";
    list.retain(|id| id != DUMMY);
    if list == current {
        list.push(DUMMY.into());
    }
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
    let root = gio::Settings::new(SCHEMA);
    let mut list = p.list.clone();
    if !(p.reset.is_empty() && p.add.is_empty()) {
        let current: Vec<String> = root
            .strv("custom-list")
            .iter()
            .map(|s| s.to_string())
            .collect();
        ensure_changes(&current, &mut list);
    }
    let refs: Vec<&str> = list.iter().map(String::as_str).collect();
    let _ = root.set_strv("custom-list", refs.as_slice());
    gio::Settings::sync();
}

/// Registers (or re-registers) CinnaClip's shortcuts pointing to `exe`. Idempotent.
pub fn install(exe: &str, overrides: &Overrides) -> Result<Plan, String> {
    if !available() {
        return Err(tr("Cinnamon was not found (schema org.cinnamon.desktop.keybindings)").into());
    }
    let (list, customs, others) = read();
    let p = plan(&list, &customs, &others, Some(exe), overrides);
    apply(&p);
    Ok(p)
}

/// Removes CinnaClip's shortcuts, leaving the others alone.
pub fn remove() -> Result<Plan, String> {
    if !has_schemas() {
        return Err(tr("Cinnamon was not found (schema org.cinnamon.desktop.keybindings)").into());
    }
    let (list, customs, others) = read();
    let p = plan(&list, &customs, &others, None, &Overrides::new());
    apply(&p);
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_cinnamon_sessions() {
        assert!(is_cinnamon(Some("X-Cinnamon")));
        assert!(is_cinnamon(Some("Cinnamon:GNOME")));
        assert!(is_cinnamon(None) && is_cinnamon(Some("")));
        assert!(!is_cinnamon(Some("XFCE")) && !is_cinnamon(Some("KDE")));
    }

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
    fn normalizes_shortcuts() {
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
    fn recognizes_its_own() {
        assert!(is_ours("/home/a/.local/bin/cinnaclip --clipboard"));
        assert!(is_ours("'/opt/my folder/cinnaclip' --emoji"));
        assert!(is_ours("/home/a/.local/bin/canela --clipboard"), "old name");
        assert!(!is_ours("flameshot gui"));
        assert!(!is_ours("someone-elses-cinnaclip --something"));
    }

    #[test]
    fn fresh_install() {
        let p = plan(&[], &[], &[], Some("/usr/bin/cinnaclip"), &Overrides::new());
        assert_eq!(p.list, ids(&["custom0", "custom1", "custom2", "custom3"]));
        assert_eq!(p.add[0].2, "/usr/bin/cinnaclip --clipboard");
        assert_eq!(p.add[0].3, "<Super>v");
        assert!(p.reset.is_empty() && p.conflicts.is_empty());
    }

    #[test]
    fn idempotent_and_respects_foreign_ones() {
        let list = ids(&["custom0", "custom1", "custom2"]);
        let customs = [
            c(
                "custom0",
                "CinnaClip: clipboard",
                "/x/cinnaclip --clipboard",
                "<Super><Shift>v",
            ),
            c("custom1", "Screenshot", "flameshot gui", "Print"),
            c(
                "custom2",
                "CinnaClip: emoji",
                "/x/cinnaclip --emoji",
                "<Primary><Super>v",
            ),
        ];
        let others = [("Screenshot".to_string(), vec!["Print".to_string()])];
        let p = plan(
            &list,
            &customs,
            &others,
            Some("/x/cinnaclip"),
            &Overrides::new(),
        );
        assert_eq!(
            p.reset,
            ids(&["custom0", "custom2"]),
            "CinnaClip's old ones are deleted"
        );
        assert!(
            p.list.contains(&"custom1".to_string()),
            "the foreign one is kept"
        );
        assert_eq!(p.add.len(), 4);
        assert!(
            p.add.iter().all(|(id, ..)| id != "custom1"),
            "doesn't reuse the foreign id"
        );
        assert_eq!(
            p.list.len(),
            5,
            "1 foreign + 4 of CinnaClip's, no duplicates"
        );
    }

    #[test]
    fn uninstall_only_removes_its_own() {
        let list = ids(&["custom0", "custom1"]);
        let customs = [
            c(
                "custom0",
                "CinnaClip: clipboard",
                "cinnaclip --clipboard",
                "<Super>v",
            ),
            c("custom1", "Terminal", "gnome-terminal", "<Primary><Alt>t"),
        ];
        let p = plan(&list, &customs, &[], None, &Overrides::new());
        assert_eq!(p.reset, ids(&["custom0"]));
        assert_eq!(p.list, ids(&["custom1"]));
        assert!(p.add.is_empty());
    }

    #[test]
    fn does_not_overwrite_conflicting_shortcuts() {
        let others = [
            (
                "Cinnamon's “show-desktop”".to_string(),
                vec!["<Super>d".to_string()],
            ),
            (
                "the custom shortcut “Notes”".to_string(),
                vec!["<Super><Control>V".to_string()],
            ),
        ];
        let p = plan(
            &[],
            &[],
            &others,
            Some("/usr/bin/cinnaclip"),
            &Overrides::new(),
        );
        assert_eq!(p.conflicts.len(), 1);
        assert_eq!(p.conflicts[0].0, "CinnaClip: emoji");
        assert!(p.conflicts[0].2.contains("Notes"));
        assert_eq!(p.add.len(), 3, "the others are registered");
    }

    #[test]
    fn shortcuts_chosen_by_the_user() {
        let mut o = Overrides::new();
        o.insert("--clipboard".into(), "<Super><Alt>v".into());
        let p = plan(&[], &[], &[], Some("/x/cinnaclip"), &o);
        assert_eq!(p.add[0].3, "<Super><Alt>v");
        assert_eq!(
            p.add[1].3, "<Primary><Super>v",
            "the others use the default"
        );
        assert_eq!(binding_for("--emoji", &o), "<Primary><Super>v");
    }

    #[test]
    fn pressed_key_to_shortcut() {
        assert_eq!(
            accel_from(true, false, false, true, "v").as_deref(),
            Some("<Primary><Super>v")
        );
        assert_eq!(
            accel_from(false, true, true, false, "V").as_deref(),
            Some("<Alt><Shift>v")
        );
        assert_eq!(
            accel_from(false, false, false, true, "F5").as_deref(),
            Some("<Super>F5")
        );
        assert_eq!(
            accel_from(false, false, true, false, "v"),
            None,
            "Shift alone is not enough"
        );
        assert_eq!(accel_from(false, false, false, false, "v"), None);
        assert_eq!(
            accel_from(true, false, false, false, "Control_L"),
            None,
            "only the modifier"
        );
        assert_eq!(accel_from(false, false, false, true, "Super_L"), None);
    }

    #[test]
    fn readable_shortcut() {
        assert_eq!(pretty("<Primary><Super>v"), "Ctrl+Super+V");
        assert_eq!(pretty("<Super>v"), "Super+V");
        assert_eq!(pretty("<Alt><Shift>F5"), "Alt+Shift+F5");
        assert_eq!(pretty(""), "No shortcut");
    }

    #[test]
    fn checks_conflicts_on_change() {
        let o = Overrides::new();
        let others = [(
            "Cinnamon's “show-desktop”".to_string(),
            vec!["<Super>d".to_string()],
        )];
        assert!(check_binding("--clipboard", "<Super><Alt>v", &others, &o).is_ok());
        assert!(
            check_binding("--clipboard", "<Super>d", &others, &o)
                .unwrap_err()
                .contains("show-desktop")
        );
        // Conflicts with another of CinnaClip's own shortcuts (emoji = Ctrl+Super+V).
        assert!(
            check_binding("--clipboard", "<Primary><Super>v", &others, &o)
                .unwrap_err()
                .contains("emoji")
        );
        // Setting the same shortcut again for the same option is not a conflict.
        assert!(check_binding("--clipboard", "<Super>v", &others, &o).is_ok());
    }

    #[test]
    fn the_list_always_changes() {
        let a = ids(&["custom0", "custom1"]);
        let mut l = a.clone();
        ensure_changes(&a, &mut l);
        assert_eq!(l, ids(&["custom0", "custom1", "__dummy__"]));
        let with_dummy = l.clone();
        ensure_changes(&with_dummy, &mut l);
        assert_eq!(l, a);
        // It isn't left behind when it isn't needed (uninstalling).
        let mut other = ids(&["custom0", "__dummy__"]);
        ensure_changes(&with_dummy, &mut other);
        assert_eq!(other, ids(&["custom0"]));
    }

    #[test]
    fn valid_ids() {
        assert!(valid_id("custom0") && valid_id("__dummy__") && valid_id("my-shortcut"));
        assert!(!valid_id("") && !valid_id("a/b") && !valid_id("custom 1"));
    }

    #[test]
    fn odd_ids_are_kept_untouched() {
        // "" has no entry read (it isn't valid): it isn't CinnaClip's, so it is kept as is.
        let p = plan(
            &ids(&["", "custom1"]),
            &[],
            &[],
            Some("/x/cinnaclip"),
            &Overrides::new(),
        );
        assert_eq!(p.list[0], "");
        assert!(p.add.iter().all(|(id, ..)| id != "custom1"));
    }

    #[test]
    fn path_with_spaces_is_quoted() {
        let p = plan(
            &[],
            &[],
            &[],
            Some("/opt/my folder/cinnaclip"),
            &Overrides::new(),
        );
        assert_eq!(p.add[0].2, "'/opt/my folder/cinnaclip' --clipboard");
        assert!(is_ours(&p.add[0].2));
    }
}
