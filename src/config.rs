//! Configuración en ~/.config/canela/config.toml (`canela-dev` en dev; se crea con valores por defecto).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Máximo de elementos en el historial (los fijados y etiquetados no cuentan).
    pub max_history: u32,
    /// Pegar automáticamente (Ctrl+V simulado) al elegir un elemento.
    pub auto_paste: bool,
    /// Espera antes de pegar, para que la ventana anterior recupere el foco.
    pub paste_delay_ms: u64,
    /// "pointer" (junto al puntero del mouse), "center" (centro del monitor) o "caret" (junto al
    /// cursor de texto de la app activa, si expone accesibilidad; si no, junto al puntero).
    pub open_at: String,
    pub width: i32,
    pub height: i32,
    /// Ocultar la ventana cuando pierde el foco.
    pub hide_on_focus_out: bool,
    /// Tono de piel: 0 = amarillo, 1..5 = claro → oscuro.
    pub skin_tone: u8,
    /// Versión máxima de emoji a mostrar (según la fuente instalada; Mint 22 trae 15.1).
    pub emoji_max_version: f32,
    /// Ignorar contenido marcado como secreto por gestores de contraseñas.
    pub ignore_secrets: bool,
    /// Textos más grandes que esto (en bytes) no se guardan.
    pub max_text_bytes: usize,
    /// Guardar imágenes copiadas.
    pub save_images: bool,
    /// Búsqueda en el historial: "fuzzy" (por letras, en orden aunque falten otras) o "words"
    /// (cada palabra tal cual).
    pub search_mode: String,
    /// Clases de ventana (WM_CLASS) que pegan con `terminal_paste`.
    pub terminal_classes: Vec<String>,
    /// Combinación para pegar en esas terminales: "ctrl+shift+v", "shift+insert" o "ctrl+v"
    /// (`x11::TERMINAL_PASTE_KEYS`). Con Shift+Insert también se llena la selección primaria.
    pub terminal_paste: String,
    /// No guardar lo que se copie mientras la ventana activa sea de estas apps (WM_CLASS, sin
    /// distinguir mayúsculas; basta con que la contenga). Ej.: ["keepassxc", "bitwarden"].
    pub excluded_apps: Vec<String>,
    /// Acciones personalizadas (Fase 5): menú del elemento y, la marcada `default`, Ctrl+Enter.
    pub actions: Vec<crate::actions::Action>,
    /// Si la app de la que copiaste se cierra y el portapapeles queda vacío, volver a poner lo
    /// último del historial (6.1).
    pub keep_clipboard: bool,
    /// Sonido al guardar algo nuevo en el historial (6.6; con canberra-gtk-play).
    pub sounds: bool,
    /// Mostrar el icono de Canela en el panel (bandeja del sistema).
    pub show_tray_icon: bool,
    /// Mostrar el nombre de cada pestaña (Portapapeles, Emoji, Caracteres) además del icono.
    pub show_tab_labels: bool,
    /// Idioma de la interfaz: "auto" (el del sistema), "es" o "en". Se aplica al reiniciar.
    pub language: String,
    /// Atajos globales elegidos por el usuario, por opción: {"--clipboard" = "<Super>v"}.
    /// Lo que falte usa el atajo por defecto de `shortcuts::SHORTCUTS`.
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

/// Lista escrita una por línea (o separada por comas) → minúsculas, sin vacíos ni repetidos.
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
    /// Carga config.toml; si no existe, lo crea con los valores por defecto.
    pub fn load() -> Self {
        if !path().exists() {
            let c = Config::default();
            c.save();
            return c;
        }
        Self::try_load().unwrap_or_else(|e| {
            eprintln!("{e}; usando valores por defecto");
            Config::default()
        })
    }

    /// Lee config.toml sin crearlo ni caer a los valores por defecto: para la recarga en caliente
    /// (si el archivo quedó a medio escribir o con un error, se conserva la configuración actual)
    /// y para `--setup-shortcuts` (que no debe crear el archivo y saltarse el primer arranque).
    pub fn try_load() -> Result<Self, String> {
        let s = std::fs::read_to_string(path())
            .map_err(|e| format!("no se pudo leer config.toml ({e})"))?;
        Self::parse(&s)
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        toml::from_str::<Config>(s)
            .map(Config::sanitized)
            .map_err(|e| format!("config.toml inválido ({})", e.message()))
    }

    /// Acota valores fuera de rango (escritos a mano en el TOML) a algo usable.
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
    fn listas_una_por_linea() {
        assert_eq!(
            parse_list(" KeePassXC \n\nbitwarden, keepassxc\n"),
            vec!["keepassxc", "bitwarden"]
        );
        assert!(parse_list("  \n , ").is_empty());
    }

    #[test]
    fn valores_fuera_de_rango_se_acotan() {
        let c = Config::parse("max_history = 0\nwidth = 5\nskin_tone = 9\nopen_at = \"arriba\"\nexcluded_apps = [\"Zenity\", \"zenity\"]").unwrap();
        assert_eq!(c.max_history, 10);
        assert_eq!(c.width, 320);
        assert_eq!(c.skin_tone, 5);
        assert_eq!(c.open_at, "pointer");
        assert_eq!(c.excluded_apps, vec!["zenity"]);
    }

    #[test]
    fn idioma_y_pestanas() {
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
    fn archivo_con_error_no_pisa_la_config() {
        assert!(Config::parse("max_history = \"muchos\"").is_err());
        assert!(Config::parse("width = 500\n[sin cerrar").is_err());
    }

    #[test]
    fn atajos_elegidos_por_el_usuario() {
        let c = Config::parse("[shortcuts]\n\"--clipboard\" = \"<Super><Alt>v\"").unwrap();
        assert_eq!(
            c.shortcuts.get("--clipboard").map(String::as_str),
            Some("<Super><Alt>v")
        );
        let back = Config::parse(&toml::to_string_pretty(&c).unwrap()).unwrap();
        assert_eq!(back.shortcuts, c.shortcuts);
    }

    #[test]
    fn acciones_en_toml() {
        let c = Config::parse(
            r#"
[[actions]]
name = "Buscar"
kinds = ["text"]
command = ["xdg-open", "https://x.org/?q={text_url}"]
default = true

[[actions]]
name = ""
command = ["sin-nombre"]
"#,
        )
        .unwrap();
        assert_eq!(c.actions.len(), 1, "la que no tiene nombre se descarta");
        assert!(c.actions[0].default && !c.actions[0].stdin && c.actions[0].output.is_empty());
        assert_eq!(
            Config::parse("").unwrap().actions,
            crate::actions::defaults(),
            "sin la clave: las de ejemplo"
        );
        assert!(
            Config::parse("actions = []").unwrap().actions.is_empty(),
            "vaciarla es respetado"
        );
        let back = Config::parse(&toml::to_string_pretty(&Config::default()).unwrap()).unwrap();
        assert_eq!(back.actions, crate::actions::defaults());
    }

    #[test]
    fn valores_por_defecto() {
        let c = Config::default();
        assert!(c.max_history > 0 && c.width > 0 && c.height > 0);
        assert!(c.skin_tone <= 5);
        assert!(c.terminal_classes.iter().any(|t| t == "terminal"));
    }

    #[test]
    fn archivo_parcial_o_viejo_sigue_funcionando() {
        let c: Config = toml::from_str("max_history = 50\nclave_que_ya_no_existe = 1\n").unwrap();
        assert_eq!(c.max_history, 50);
        assert_eq!(c.width, Config::default().width);
        let vacio: Config = toml::from_str("").unwrap();
        assert_eq!(vacio.paste_delay_ms, Config::default().paste_delay_ms);
    }

    #[test]
    fn ida_y_vuelta() {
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
