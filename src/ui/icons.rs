//! Own icon (7.3): `packaging/icons/hicolor`, installed by `install.sh` and the `.deb`. If it
//! isn't installed (standalone binary), the theme's generic ones are used to avoid an empty gap.
use gtk::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// Same name in dev and in the installed one: it doesn't depend on `APP_ID`.
const NAME: &str = "io.github.abelrgr.CinnaClip";
const SYMBOLIC: &str = "io.github.abelrgr.CinnaClip-symbolic";

/// In dev, the icons are taken from the repository, without installing anything.
const DEV_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/packaging/icons");

static OWN: AtomicBool = AtomicBool::new(false);

/// Looks for the icon in the theme. Called once at startup, on the GTK thread; afterwards, the
/// panel thread only reads the result.
pub(super) fn init() {
    let Some(theme) = gtk::IconTheme::default() else {
        return;
    };
    if cfg!(debug_assertions) {
        theme.append_search_path(DEV_DIR);
    }
    let own = theme.has_icon(NAME) && theme.has_icon(SYMBOLIC);
    OWN.store(own, Ordering::Relaxed);
    crate::debug!("icon: {}", if own { "own" } else { "generic" });
}

/// Color icon, for the windows.
pub(super) fn app() -> &'static str {
    if OWN.load(Ordering::Relaxed) {
        NAME
    } else {
        "edit-paste"
    }
}

/// Symbolic icon, for the panel (takes its color).
pub(super) fn symbolic() -> &'static str {
    if OWN.load(Ordering::Relaxed) {
        SYMBOLIC
    } else {
        "edit-paste-symbolic"
    }
}

/// Extra folder where the panel must look for the icon (dev only).
pub(super) fn panel_path() -> &'static str {
    if cfg!(debug_assertions) { DEV_DIR } else { "" }
}
