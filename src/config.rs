//! Configuración en ~/.config/canela/config.toml (se crea con valores por defecto).
use serde::{Deserialize, Serialize};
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
    /// "pointer" (junto al puntero del mouse) o "center" (centro del monitor).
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
    /// Clases de ventana (WM_CLASS) que pegan con Ctrl+Shift+V.
    pub terminal_classes: Vec<String>,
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
        }
    }
}

pub fn dir() -> PathBuf {
    gtk::glib::user_config_dir().join(crate::BIN)
}

pub fn path() -> PathBuf {
    dir().join("config.toml")
}

impl Config {
    pub fn load() -> Self {
        match std::fs::read_to_string(path()) {
            Ok(s) => toml::from_str(&s).unwrap_or_else(|e| {
                eprintln!("config.toml inválido ({e}); usando valores por defecto");
                Config::default()
            }),
            Err(_) => {
                let c = Config::default();
                c.save();
                c
            }
        }
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(dir());
        if let Ok(s) = toml::to_string_pretty(self) {
            let _ = std::fs::write(path(), s);
        }
    }
}
