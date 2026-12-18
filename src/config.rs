//! Configuration in ~/.config/cinnaclip/config.toml (`cinnaclip-dev` in dev; created with default
//! values).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Maximum number of items in the history (pinned and tagged ones don't count).
    pub max_history: u32,
    /// Paste automatically (simulated Ctrl+V) when an item is chosen.
    pub auto_paste: bool,
    /// Delay before pasting, so the previous window gets the focus back.
    pub paste_delay_ms: u64,
    /// "pointer" (next to the mouse pointer), "center" (center of the monitor) or "caret" (next to
    /// the text cursor of the active app, if it exposes accessibility; otherwise, next to the
    /// pointer).
    pub open_at: String,
    pub width: i32,
    pub height: i32,
    /// Hide the window when it loses the focus.
    pub hide_on_focus_out: bool,
    /// Skin tone: 0 = yellow, 1..5 = light → dark.
    pub skin_tone: u8,
    /// Highest emoji version to show (depends on the installed font; Mint 22 ships 15.1).
    pub emoji_max_version: f32,
    /// Ignore content marked as secret by password managers.
    pub ignore_secrets: bool,
    /// Texts larger than this (in bytes) are not saved.
    pub max_text_bytes: usize,
    /// Save the formatting of the text too (bold, links, tables) and paste with it.
    pub keep_formatting: bool,
    /// Save copied images.
    pub save_images: bool,
    /// History search: "fuzzy" (by letters, in order even if others are missing) or "words" (each
    /// word as is).
    pub search_mode: String,
    /// Window classes (WM_CLASS) that paste with `terminal_paste`.
    pub terminal_classes: Vec<String>,
    /// Key combination for pasting in those terminals: "ctrl+shift+v", "shift+insert" or "ctrl+v"
    /// (`x11::TERMINAL_PASTE_KEYS`). With Shift+Insert the primary selection is filled too.
    pub terminal_paste: String,
    /// Don't save what is copied while the active window belongs to one of these apps (WM_CLASS,
    /// case-insensitive; containing the text is enough). E.g. ["keepassxc", "bitwarden"].
    pub excluded_apps: Vec<String>,
    /// Custom actions (Phase 5): item menu and, for the one marked `default`, Ctrl+Enter.
    pub actions: Vec<crate::actions::Action>,
    /// If the app you copied from closes and the clipboard is left empty, put the latest history
    /// item back (6.1).
    pub keep_clipboard: bool,
    /// Sound when something new is saved to the history (6.6; with canberra-gtk-play).
    pub sounds: bool,
    /// Show the CinnaClip icon in the panel (system tray).
    pub show_tray_icon: bool,
    /// Show the name of each tab (Clipboard, Emoji, Characters) next to its icon.
    pub show_tab_labels: bool,
    /// Interface language: "auto" (the system's), "es" or "en". Applied on restart.
    pub language: String,
    /// Global shortcuts chosen by the user, per option: {"--clipboard" = "<Super>v"}. Anything
    /// missing uses the default shortcut from `shortcuts::SHORTCUTS`.
    pub shortcuts: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_history: 300,
            auto_paste: true,
            paste_delay_ms: 120,
            open_at: "pointer".into(),
            width: 440,
            height: 540,
            hide_on_focus_out: true,
            skin_tone: 0,
            emoji_max_version: 15.1,
            ignore_secrets: true,
            max_text_bytes: 1_000_000,
            keep_formatting: true,
            save_images: true,
            terminal_paste: "ctrl+shift+v".into(),
            search_mode: "fuzzy".into(),
            terminal_classes: [
                "terminal",
                "tilix",
                "kitty",
                "alacritty",
                "terminator",
                "konsole",
                "xterm",
                "urxvt",
                "wezterm",
                "guake",
                "tilda",
                "foot",
                "st-256color",
                "ghostty",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            excluded_apps: vec![],
            show_tray_icon: true,
            show_tab_labels: true,
            language: "auto".into(),
            keep_clipboard: true,
            sounds: false,
            actions: crate::actions::defaults(),
            shortcuts: BTreeMap::new(),
        }
    }
}

/// List written one per line (or comma-separated) → lowercase, without blanks or duplicates.
pub fn parse_list(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in text.split(['\n', ',']) {
        let item = item.trim().to_lowercase();
        if !item.is_empty() && !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

pub fn dir() -> PathBuf {
    gtk::glib::user_config_dir().join(crate::DIR_NAME)
}

pub fn path() -> PathBuf {
    dir().join("config.toml")
}

impl Config {
    /// Loads config.toml; if it doesn't exist, creates it with the default values.
    pub fn load() -> Self {
        if !path().exists() {
            let c = Config::default();
            c.save();
            return c;
        }
        Self::try_load().unwrap_or_else(|e| {
            eprintln!("{e}; using default values");
            Config::default()
        })
    }

    /// Reads config.toml without creating it or falling back to the defaults: for hot reload (if
    /// the file was left half-written or has an error, the current configuration is kept) and for
    /// `--setup-shortcuts` (which must not create the file and skip the first run).
    pub fn try_load() -> Result<Self, String> {
        let s = std::fs::read_to_string(path())
            .map_err(|e| format!("could not read config.toml ({e})"))?;
        Self::parse(&s)
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        toml::from_str::<Config>(s)
            .map(Config::sanitized)
            .map_err(|e| format!("invalid config.toml ({})", e.message()))
    }

    /// Clamps out-of-range values (written by hand in the TOML) to something usable.
    pub fn sanitized(mut self) -> Self {
        self.max_history = self.max_history.clamp(10, 100_000);
        self.paste_delay_ms = self.paste_delay_ms.min(5_000);
        self.width = self.width.clamp(320, 4000);
        self.height = self.height.clamp(300, 4000);
        self.skin_tone = self.skin_tone.min(5);
        self.emoji_max_version = self.emoji_max_version.clamp(1.0, 99.0);
        self.max_text_bytes = self.max_text_bytes.clamp(1_000, 100_000_000);
        if !matches!(self.open_at.as_str(), "center" | "caret") {
            self.open_at = "pointer".into();
        }
        if !crate::x11::TERMINAL_PASTE_KEYS
            .iter()
            .any(|(v, _)| *v == self.terminal_paste)
        {
            self.terminal_paste = "ctrl+shift+v".into();
        }
        if self.search_mode != "words" {
            self.search_mode = "fuzzy".into();
        }
        if !matches!(self.language.as_str(), "es" | "en") {
            self.language = "auto".into();
        }
        self.terminal_classes = parse_list(&self.terminal_classes.join("\n"));
        self.excluded_apps = parse_list(&self.excluded_apps.join("\n"));
        self.actions
            .retain(|a| !a.name.trim().is_empty() && !a.command.is_empty());
        self
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(dir());
        if let Ok(s) = toml::to_string_pretty(self) {
            let _ = std::fs::write(path(), s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_one_per_line() {
        assert_eq!(
            parse_list(" KeePassXC \n\nbitwarden, keepassxc\n"),
            vec!["keepassxc", "bitwarden"]
        );
        assert!(parse_list("  \n , ").is_empty());
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let c = Config::parse("max_history = 0\nwidth = 5\nskin_tone = 9\nopen_at = \"above\"\nexcluded_apps = [\"Zenity\", \"zenity\"]").unwrap();
        assert_eq!(c.max_history, 10);
        assert_eq!(c.width, 320);
        assert_eq!(c.skin_tone, 5);
        assert_eq!(c.open_at, "pointer");
        assert_eq!(c.excluded_apps, vec!["zenity"]);
    }

    #[test]
    fn language_and_tabs() {
        let c = Config::parse("").unwrap();
        assert_eq!(c.language, "auto");
        assert!(c.show_tab_labels);
        let c = Config::parse("language = \"en\"\nshow_tab_labels = false").unwrap();
        assert_eq!(c.language, "en");
        assert!(!c.show_tab_labels);
        assert_eq!(Config::parse("language = \"fr\"").unwrap().language, "auto");
        assert_eq!(c.terminal_paste, "ctrl+shift+v");
        assert_eq!(c.search_mode, "fuzzy");
        assert_eq!(
            Config::parse("search_mode = \"words\"")
                .unwrap()
                .search_mode,
            "words"
        );
        assert_eq!(
            Config::parse("search_mode = \"x\"").unwrap().search_mode,
            "fuzzy"
        );
        let c = Config::parse("terminal_paste = \"shift+insert\"").unwrap();
        assert_eq!(c.terminal_paste, "shift+insert");
        assert_eq!(
            Config::parse("terminal_paste = \"alt+v\"")
                .unwrap()
                .terminal_paste,
            "ctrl+shift+v"
        );
    }

    #[test]
    fn file_with_errors_does_not_replace_the_config() {
        assert!(Config::parse("max_history = \"many\"").is_err());
        assert!(Config::parse("width = 500\n[unclosed").is_err());
    }

    #[test]
    fn shortcuts_chosen_by_the_user() {
        let c = Config::parse("[shortcuts]\n\"--clipboard\" = \"<Super><Alt>v\"").unwrap();
        assert_eq!(
            c.shortcuts.get("--clipboard").map(String::as_str),
            Some("<Super><Alt>v")
        );
        let back = Config::parse(&toml::to_string_pretty(&c).unwrap()).unwrap();
        assert_eq!(back.shortcuts, c.shortcuts);
    }

    #[test]
    fn actions_in_toml() {
        let c = Config::parse(
            r#"
[[actions]]
name = "Search"
kinds = ["text"]
command = ["xdg-open", "https://x.org/?q={text_url}"]
default = true

[[actions]]
name = ""
command = ["no-name"]
"#,
        )
        .unwrap();
        assert_eq!(c.actions.len(), 1, "the one without a name is dropped");
        assert!(c.actions[0].default && !c.actions[0].stdin && c.actions[0].output.is_empty());
        assert_eq!(
            Config::parse("").unwrap().actions,
            crate::actions::defaults(),
            "without the key: the sample ones"
        );
        assert!(
            Config::parse("actions = []").unwrap().actions.is_empty(),
            "emptying it is respected"
        );
        let back = Config::parse(&toml::to_string_pretty(&Config::default()).unwrap()).unwrap();
        assert_eq!(back.actions, crate::actions::defaults());
    }

    #[test]
    fn default_values() {
        let c = Config::default();
        assert!(c.max_history > 0 && c.width > 0 && c.height > 0);
        assert!(c.skin_tone <= 5);
        assert!(c.terminal_classes.iter().any(|t| t == "terminal"));
    }

    #[test]
    fn partial_or_old_file_still_works() {
        let c: Config =
            toml::from_str("max_history = 50\nkey_that_no_longer_exists = 1\n").unwrap();
        assert_eq!(c.max_history, 50);
        assert_eq!(c.width, Config::default().width);
        let empty: Config = toml::from_str("").unwrap();
        assert_eq!(empty.paste_delay_ms, Config::default().paste_delay_ms);
    }

    #[test]
    fn round_trip() {
        let c = Config {
            open_at: "center".into(),
            skin_tone: 4,
            ..Default::default()
        };
        let back: Config = toml::from_str(&toml::to_string_pretty(&c).unwrap()).unwrap();
        assert_eq!(back.open_at, "center");
        assert_eq!(back.skin_tone, 4);
    }
}
