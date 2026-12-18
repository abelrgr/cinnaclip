//! Canela — portapapeles, emoji y mapa de caracteres para Linux Mint / Cinnamon.
//!
//! Un solo binario: la primera ejecución queda residente (vigila el portapapeles);
//! las siguientes (`canela --clipboard`, `--emoji`, …) se reenvían a esa instancia por D-Bus.
mod actions;
mod caret;
mod chars;
mod clip;
mod config;
mod db;
mod emoji;
mod fuzzy;
mod i18n;
mod shortcuts;
mod ui;
mod x11;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use i18n::tr;
use std::cell::RefCell;
use std::rc::Rc;
use ui::{App, Mode};

/// Las compilaciones debug usan otro ID y otras carpetas para no chocar con la Canela
/// instalada: si compartieran ID, `cargo run` reenviaría la orden a la instalada (ADR-010).
#[cfg(not(debug_assertions))]
pub const APP_ID: &str = "io.github.canela.Canela";
#[cfg(debug_assertions)]
pub const APP_ID: &str = "io.github.canela.Canela.Devel";
pub const APP_NAME: &str = "Canela";
pub const BIN: &str = "canela";
/// Primer argumento de la instancia que lanza `App::restart`: espera a que la anterior se cierre.
pub const AFTER_RESTART: &str = "--after-restart";
/// Nombre de las carpetas de datos y configuración (`~/.local/share/<DIR_NAME>`, `~/.config/<DIR_NAME>`).
#[cfg(not(debug_assertions))]
pub const DIR_NAME: &str = "canela";
#[cfg(debug_assertions)]
pub const DIR_NAME: &str = "canela-dev";

/// Los mensajes de `debug!` salen siempre en dev y en release solo con `CANELA_DEBUG=1`.
pub fn debug_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| cfg!(debug_assertions) || std::env::var_os("CANELA_DEBUG").is_some())
}

/// `crate::debug!("x = {x}")`: log de depuración a stderr (ver `debug_enabled`).
#[macro_export]
macro_rules! debug {
    ($($arg:tt)*) => {
        if $crate::debug_enabled() {
            eprintln!("[canela] {}", format_args!($($arg)*));
        }
    };
}

const HELP_ES: &str = "Canela — portapapeles, emoji y caracteres para Cinnamon

Uso: canela [OPCIÓN]

  (sin opciones)     Inicia en segundo plano (si ya corre, abre el portapapeles)
  -c, --clipboard    Abrir/cerrar el historial del portapapeles
  -e, --emoji        Abrir/cerrar el selector de emoji
  -u, --chars        Abrir/cerrar el mapa de caracteres
  -i, --incognito    Activar/desactivar el modo incógnito
      --clear        Limpiar historial (conserva fijados y etiquetados)
      --clear-all    Borrar todo el historial
  -p, --preferences [PÁGINA]
                     Abrir las preferencias (general, portapapeles, emoji, pegado,
                     atajos, acciones, avanzado,
                     acerca)
      --config       Abrir el archivo de configuración (config.toml)
      --restart      Reiniciar Canela (p. ej. para aplicar el idioma)
  -q, --quit         Cerrar Canela
      --setup-shortcuts [RUTA]
                     Registrar los atajos globales en Cinnamon (apuntan a RUTA o a este
                     binario). No pisa atajos que ya existen: avisa del conflicto.
      --remove-shortcuts
                     Quitar los atajos globales de Canela (los demás no se tocan)
  -h, --help         Mostrar esta ayuda
  -v, --version      Mostrar la versión

D-Bus (acciones de GApplication en io.github.canela.Canela; en dev, ...Canela.Devel):
  toggle(s: clipboard|emoji|chars), hide, incognito, clear-history(b), preferences, quit
";

const HELP_EN: &str = "Canela — clipboard, emoji and characters for Cinnamon

Usage: canela [OPTION]

  (no options)       Start in the background (if already running, open the clipboard)
  -c, --clipboard    Open/close the clipboard history
  -e, --emoji        Open/close the emoji picker
  -u, --chars        Open/close the character map
  -i, --incognito    Turn incognito mode on/off
      --clear        Clear the history (keeps pinned and tagged items)
      --clear-all    Delete the whole history
  -p, --preferences [PAGE]
                     Open the preferences (page names are in Spanish: general,
                     portapapeles, emoji, pegado, atajos, acciones, avanzado,
                     acerca)
      --config       Open the configuration file (config.toml)
      --restart      Restart Canela (e.g. to apply the language)
  -q, --quit         Quit Canela
      --setup-shortcuts [PATH]
                     Register the global shortcuts in Cinnamon (they run PATH or this
                     binary). Existing shortcuts are never overwritten: conflicts are reported.
      --remove-shortcuts
                     Remove Canela's global shortcuts (others are left alone)
  -h, --help         Show this help
  -v, --version      Show the version

D-Bus (GApplication actions on io.github.canela.Canela; in dev, ...Canela.Devel):
  toggle(s: clipboard|emoji|chars), hide, incognito, clear-history(b), preferences, quit
";

fn handle(app: &Rc<App>, args: &[String], remote: bool) {
    match args.first().map(String::as_str) {
        None if remote => app.toggle(Mode::Clipboard),
        None => {} // arranque en segundo plano
        Some("-c" | "--clipboard") => app.toggle(Mode::Clipboard),
        Some("-e" | "--emoji") => app.toggle(Mode::Emoji),
        Some("-u" | "--chars") => app.toggle(Mode::Chars),
        Some("-i" | "--incognito") => app.set_incognito(!app.incognito.get()),
        Some("--clear") => {
            app.db.clear(false);
            app.refresh_clipboard();
        }
        Some("--clear-all") => {
            app.db.clear(true);
            app.refresh_clipboard();
        }
        Some("--config") => app.open_config(),
        Some("-p" | "--preferences") => app.show_preferences(args.get(1).map(String::as_str)),
        Some("-q" | "--quit") => app.gtk_app.quit(),
        Some("--restart") => app.restart(false),
        Some(other) => eprintln!("{}", trf!("Opción desconocida: {} (usa --help)", other)),
    }
}

fn add_actions(app: &Rc<App>) {
    let gapp = &app.gtk_app;
    let toggle = gio::SimpleAction::new("toggle", Some(glib::VariantTy::STRING));
    let w = Rc::downgrade(app);
    toggle.connect_activate(move |_, p| {
        let Some(app) = w.upgrade() else { return };
        let mode = match p.and_then(|v| v.str()) {
            Some("emoji") => Mode::Emoji,
            Some("chars") => Mode::Chars,
            _ => Mode::Clipboard,
        };
        app.toggle(mode);
    });
    gapp.add_action(&toggle);

    let hide = gio::SimpleAction::new("hide", None);
    let w = Rc::downgrade(app);
    hide.connect_activate(move |_, _| {
        if let Some(app) = w.upgrade() {
            app.hide();
        }
    });
    gapp.add_action(&hide);

    let incog = gio::SimpleAction::new("incognito", None);
    let w = Rc::downgrade(app);
    incog.connect_activate(move |_, _| {
        if let Some(app) = w.upgrade() {
            app.set_incognito(!app.incognito.get());
        }
    });
    gapp.add_action(&incog);

    let clear = gio::SimpleAction::new("clear-history", Some(glib::VariantTy::BOOLEAN));
    let w = Rc::downgrade(app);
    clear.connect_activate(move |_, p| {
        if let Some(app) = w.upgrade() {
            app.db
                .clear(p.and_then(|v| v.get::<bool>()).unwrap_or(false));
            app.refresh_clipboard();
        }
    });
    gapp.add_action(&clear);

    let prefs = gio::SimpleAction::new("preferences", None);
    let w = Rc::downgrade(app);
    prefs.connect_activate(move |_, _| {
        if let Some(app) = w.upgrade() {
            app.show_preferences(None);
        }
    });
    gapp.add_action(&prefs);

    let quit = gio::SimpleAction::new("quit", None);
    let g = gapp.clone();
    quit.connect_activate(move |_, _| g.quit());
    gapp.add_action(&quit);
}

/// Primer arranque: registrar los atajos (si es Cinnamon) y dar la bienvenida con el atajo
/// principal. Así el .deb funciona sin pasos manuales. Nunca en dev: los atajos apuntarían a
/// target/debug y reemplazarían a los de la Canela instalada.
fn welcome(app: &Rc<App>) {
    if cfg!(debug_assertions) {
        debug!("primer arranque (dev): no se registran atajos");
        return;
    }
    let overrides = app.cfg.borrow().shortcuts.clone();
    let body = match shortcuts::current_exe()
        .ok_or_else(|| "sin ruta".to_string())
        .and_then(|e| shortcuts::install(&e, &overrides))
    {
        Ok(p) if p.conflicts.is_empty() => tr(
            "Super+V abre el historial del portapapeles, Super+Ctrl+V los emoji y Super+Ctrl+C \
                los caracteres.",
        )
        .to_string(),
        Ok(p) => {
            let names: Vec<String> = p
                .conflicts
                .iter()
                .map(|(t, b, _)| format!("{t} ({b})"))
                .collect();
            trf!(
                "Algunos atajos ya estaban ocupados y no se tocaron: {}. Asígnalos en \
                 Configuración del sistema → Teclado → Atajos → Personalizados.",
                names.join(", ")
            )
        }
        Err(e) => {
            debug!("primer arranque: atajos no registrados ({e})");
            tr("Crea un atajo de teclado que ejecute «canela --clipboard» para abrir el historial.")
                .to_string()
        }
    };
    debug!("primer arranque: {body}");
    let n = gio::Notification::new(tr("Canela está lista"));
    n.set_body(Some(&body));
    app.gtk_app.send_notification(Some("bienvenida"), &n);
}

/// Imprime el resultado de registrar o quitar los atajos (mismo formato que el viejo shortcuts.py).
fn report(r: Result<shortcuts::Plan, String>) -> glib::ExitCode {
    match r {
        Err(e) => {
            eprintln!(
                "{e}. {}",
                tr("Crea los atajos a mano con los comandos del README.")
            );
            glib::ExitCode::FAILURE
        }
        Ok(p) => {
            if p.add.is_empty() && p.conflicts.is_empty() {
                println!("  {}", trf!("Atajos de Canela quitados: {}", p.reset.len()));
            }
            for (_, title, _, binding) in &p.add {
                println!("  {binding:<28} {title}");
            }
            for (title, binding, who) in &p.conflicts {
                println!(
                    "  {binding:<28} {}",
                    trf!("{}: NO registrado, ya lo usa {}", title, who)
                );
            }
            if !p.conflicts.is_empty() {
                println!(
                    "  {}",
                    tr("Cambia esos atajos en Configuración del sistema → Teclado → Atajos.")
                );
            }
            glib::ExitCode::SUCCESS
        }
    }
}

/// Tras `App::restart`: esperar (hasta 10 s) a que la instancia anterior suelte el nombre en
/// D-Bus. Si no, esta se creería secundaria y le reenviaría la orden a una que se está cerrando.
fn wait_for_old_instance() {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return;
    };
    for _ in 0..100 {
        let owned = bus
            .call_sync(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "NameHasOwner",
                Some(&(APP_ID,).to_variant()),
                Some(glib::VariantTy::new("(b)").expect("tipo válido")),
                gio::DBusCallFlags::NONE,
                1000,
                gio::Cancellable::NONE,
            )
            .ok()
            .and_then(|v| v.get::<(bool,)>())
            .is_some_and(|(b,)| b);
        if !owned {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    debug!("reinicio: la instancia anterior no se cerró en 10 s");
}

fn main() -> glib::ExitCode {
    let mut argv: Vec<String> = std::env::args().collect();
    if argv.get(1).map(String::as_str) == Some(AFTER_RESTART) {
        argv.remove(1);
        wait_for_old_instance();
    }
    let args: Vec<String> = argv.iter().skip(1).cloned().collect();
    // El idioma, antes que cualquier texto (también el de la ayuda y los avisos de la terminal).
    let language = config::Config::try_load()
        .map(|c| c.language)
        .unwrap_or_default();
    i18n::set(i18n::resolve(&language));
    match args.first().map(String::as_str) {
        Some("-h" | "--help") => {
            print!(
                "{}",
                if i18n::current() == i18n::Lang::Es {
                    HELP_ES
                } else {
                    HELP_EN
                }
            );
            return glib::ExitCode::SUCCESS;
        }
        Some("-v" | "--version") => {
            println!("{APP_NAME} {}", env!("CARGO_PKG_VERSION"));
            return glib::ExitCode::SUCCESS;
        }
        // Atajos: no necesitan la instancia ni la pantalla, solo GSettings.
        Some("--setup-shortcuts") => {
            let exe = args.get(1).cloned().or_else(shortcuts::current_exe);
            let Some(exe) = exe else {
                eprintln!(
                    "{}",
                    tr("No se pudo saber la ruta de canela; pásala: --setup-shortcuts RUTA")
                );
                return glib::ExitCode::FAILURE;
            };
            // Los atajos elegidos en preferencias (si hay config.toml; sin crearlo, para no
            // saltarse el primer arranque).
            let overrides = config::Config::try_load()
                .map(|c| c.shortcuts)
                .unwrap_or_default();
            return report(shortcuts::install(&exe, &overrides));
        }
        Some("--remove-shortcuts") => return report(shortcuts::remove()),
        _ => {}
    }
    // Cinnamon usa X11; en sesiones Wayland experimentales se usa XWayland.
    gdk::set_allowed_backends("x11");

    let gapp = gtk::Application::new(Some(APP_ID), gio::ApplicationFlags::HANDLES_COMMAND_LINE);
    let state: Rc<RefCell<Option<Rc<App>>>> = Rc::new(RefCell::new(None));

    let s = state.clone();
    gapp.connect_startup(move |gapp| {
        debug!("arranque: {APP_ID}, datos en {}", db::data_dir().display());
        // Primer arranque = todavía no hay config.toml (Config::load lo crea dentro de App::new).
        let first_run = !config::path().exists();
        let app = App::new(gapp);
        if first_run {
            welcome(&app);
        }
        clip::start(&app);
        add_actions(&app);
        chars::warm_up();
        std::mem::forget(gapp.hold()); // seguir vivo sin ventanas visibles
        *s.borrow_mut() = Some(app);
    });
    let s = state.clone();
    gapp.connect_command_line(move |_, cl| {
        let args: Vec<String> = cl
            .arguments()
            .iter()
            .skip(1)
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        if let Some(app) = s.borrow().as_ref() {
            debug!("orden {:?} (remota: {})", args, cl.is_remote());
            handle(app, &args, cl.is_remote());
        }
        0
    });
    gapp.connect_activate(|_| {});
    gapp.run_with_args(&argv)
}
