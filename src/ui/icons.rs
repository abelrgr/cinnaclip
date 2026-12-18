//! Icono propio (7.3): `packaging/icons/hicolor`, instalado por `install.sh` y el `.deb`. Si no
//! está instalado (binario suelto), se usan los genéricos del tema para no mostrar un hueco.
use gtk::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// Mismo nombre en dev y en la instalada: no depende de `APP_ID`.
const NAME: &str = "io.github.canela.Canela";
const SYMBOLIC: &str = "io.github.canela.Canela-symbolic";

/// En dev, los iconos se toman del repositorio, sin instalar nada.
const DEV_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/packaging/icons");

static OWN: AtomicBool = AtomicBool::new(false);

/// Busca el icono en el tema. Se llama una vez al arrancar, en el hilo de GTK; después, el hilo
/// del panel solo lee el resultado.
pub(super) fn init() {
    let Some(theme) = gtk::IconTheme::default() else {
        return;
    };
    if cfg!(debug_assertions) {
        theme.append_search_path(DEV_DIR);
    }
    let own = theme.has_icon(NAME) && theme.has_icon(SYMBOLIC);
    OWN.store(own, Ordering::Relaxed);
    crate::debug!("icono: {}", if own { "propio" } else { "genérico" });
}

/// Icono a color, para las ventanas.
pub(super) fn app() -> &'static str {
    if OWN.load(Ordering::Relaxed) {
        NAME
    } else {
        "edit-paste"
    }
}

/// Icono simbólico, para el panel (toma su color).
pub(super) fn symbolic() -> &'static str {
    if OWN.load(Ordering::Relaxed) {
        SYMBOLIC
    } else {
        "edit-paste-symbolic"
    }
}

/// Carpeta extra donde el panel debe buscar el icono (solo en dev).
pub(super) fn panel_path() -> &'static str {
    if cfg!(debug_assertions) { DEV_DIR } else { "" }
}
