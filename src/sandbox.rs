//! What changes inside Flatpak (ADR-035): no autostart file can be written from there, so the desktop
//! is asked for it through the Background portal.
use crate::i18n::tr;
use gtk::gio;
use gtk::glib::{self, ToVariant};

pub fn in_flatpak() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
}

/// Asks to start with the session. The desktop may ask the user; the answer isn't waited for.
pub fn request_autostart() {
    let options = glib::VariantDict::new(None);
    options.insert(
        "reason",
        tr("To save what you copy, CinnaClip has to be running."),
    );
    options.insert("autostart", true);
    options.insert_value("commandline", &[crate::BIN].as_slice().to_variant());
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return;
    };
    bus.call(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Background",
        "RequestBackground",
        Some(&("", options).to_variant()),
        None,
        gio::DBusCallFlags::NONE,
        -1,
        gio::Cancellable::NONE,
        |r| match r {
            Ok(_) => crate::debug!("sandbox: autostart requested"),
            Err(e) => crate::debug!("sandbox: autostart not available ({e})"),
        },
    );
}
