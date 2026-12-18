//! CinnaClip — clipboard, emoji and character map for Linux Mint / Cinnamon.
//!
//! A single binary: the first run stays resident (it watches the clipboard); later ones (`cinnaclip
//! --clipboard`, `--emoji`, …) are forwarded to that instance over D-Bus.
mod actions;
mod caret;
mod chars;
mod clip;
mod config;
mod db;
mod emoji;
mod fuzzy;
mod grab;
mod i18n;
mod migrate;
mod sandbox;
mod shortcuts;
mod ui;
mod x11;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use i18n::tr;
use std::cell::RefCell;
use std::rc::Rc;
use ui::{App, Mode};

/// Debug builds use a different ID and different folders so they don't clash with the installed
/// CinnaClip: if they shared the ID, `cargo run` would forward the command to the installed one
/// (ADR-010).
#[cfg(not(debug_assertions))]
pub const APP_ID: &str = "io.github.abelrgr.CinnaClip";
#[cfg(debug_assertions)]
pub const APP_ID: &str = "io.github.abelrgr.CinnaClip.Devel";
pub const APP_NAME: &str = "CinnaClip";
pub const BIN: &str = "cinnaclip";
/// First argument of the instance launched by `App::restart`: wait for the previous one to close.
pub const AFTER_RESTART: &str = "--after-restart";
/// Name of the data and configuration folders (`~/.local/share/<DIR_NAME>`,
/// `~/.config/<DIR_NAME>`).
#[cfg(not(debug_assertions))]
pub const DIR_NAME: &str = "cinnaclip";
#[cfg(debug_assertions)]
pub const DIR_NAME: &str = "cinnaclip-dev";

/// `debug!` messages are always printed in dev, and in release only with `CINNACLIP_DEBUG=1`.
pub fn debug_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| cfg!(debug_assertions) || std::env::var_os("CINNACLIP_DEBUG").is_some())
}

/// `crate::debug!("x = {x}")`: debug log to stderr (see `debug_enabled`).
#[macro_export]
macro_rules! debug {
    ($($arg:tt)*) => {
        if $crate::debug_enabled() {
            eprintln!("[cinnaclip] {}", format_args!($($arg)*));
        }
    };
}

const HELP_ES: &str = "CinnaClip — portapapeles, emoji y caracteres para Cinnamon

Uso: cinnaclip [OPCIÓN]

  (sin opciones)     Inicia en segundo plano (si ya corre, abre el portapapeles)
  -c, --clipboard    Abrir/cerrar el historial del portapapeles
  -e, --emoji        Abrir/cerrar el selector de emoji
  -u, --chars        Abrir/cerrar el mapa de caracteres
  -i, --incognito    Activar/desactivar el modo incógnito
      --clear        Limpiar historial (conserva fijados y etiquetados)
      --clear-all    Borrar todo el historial
  -p, --preferences [PÁGINA]
                     Abrir las preferencias (general, clipboard, emoji, pasting,
                     shortcuts, actions, advanced, about)
      --config       Abrir el archivo de configuración (config.toml)
      --restart      Reiniciar CinnaClip (p. ej. para aplicar el idioma)
  -q, --quit         Cerrar CinnaClip
      --setup-shortcuts [RUTA]
                     Registrar los atajos globales en Cinnamon (apuntan a RUTA o a este
                     binario). No pisa atajos que ya existen: avisa del conflicto.
      --remove-shortcuts
                     Quitar los atajos globales de CinnaClip (los demás no se tocan)
  -h, --help         Mostrar esta ayuda
  -v, --version      Mostrar la versión

D-Bus (acciones de GApplication en io.github.abelrgr.CinnaClip; en dev, ...CinnaClip.Devel):
  toggle(s: clipboard|emoji|chars), hide, incognito, clear-history(b), preferences, quit
";

const HELP_EN: &str = "CinnaClip — clipboard, emoji and characters for Cinnamon

Usage: cinnaclip [OPTION]

  (no options)       Start in the background (if already running, open the clipboard)
  -c, --clipboard    Open/close the clipboard history
  -e, --emoji        Open/close the emoji picker
  -u, --chars        Open/close the character map
  -i, --incognito    Turn incognito mode on/off
      --clear        Clear the history (keeps pinned and tagged items)
      --clear-all    Delete the whole history
  -p, --preferences [PAGE]
                     Open the preferences (general, clipboard, emoji, pasting,
                     shortcuts, actions, advanced, about)
      --config       Open the configuration file (config.toml)
      --restart      Restart CinnaClip (e.g. to apply the language)
  -q, --quit         Quit CinnaClip
      --setup-shortcuts [PATH]
                     Register the global shortcuts in Cinnamon (they run PATH or this
                     binary). Existing shortcuts are never overwritten: conflicts are reported.
      --remove-shortcuts
                     Remove CinnaClip's global shortcuts (others are left alone)
  -h, --help         Show this help
  -v, --version      Show the version

D-Bus (GApplication actions on io.github.abelrgr.CinnaClip; in dev, ...CinnaClip.Devel):
  toggle(s: clipboard|emoji|chars), hide, incognito, clear-history(b), preferences, quit
";

fn handle(app: &Rc<App>, args: &[String], remote: bool) {
    match args.first().map(String::as_str) {
        None if remote => app.toggle(Mode::Clipboard),
        None => {} // background start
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
        Some(other) => eprintln!("{}", trf!("Unknown option: {} (see --help)", other)),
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

/// First run: register the shortcuts (if this is Cinnamon) and show a welcome with the main
/// shortcut. This way the .deb works with no manual steps. Never in dev: the shortcuts would point
/// to target/debug and replace those of the installed CinnaClip.
fn welcome(app: &Rc<App>) {
    if cfg!(debug_assertions) {
        debug!("first run (dev): shortcuts are not registered");
        return;
    }
    let overrides = app.cfg.borrow().shortcuts.clone();
    if !shortcuts::available() {
        if sandbox::in_flatpak() {
            sandbox::request_autostart();
        }
        let body = match app.start_grabs().as_deref() {
            Ok([]) => welcome_shortcuts().to_string(),
            Ok(taken) => trf!(
                "Some shortcuts are used by another program: {}. Choose others in Preferences → \
                 Shortcuts.",
                taken
                    .iter()
                    .map(|(t, b)| format!("{t} ({})", shortcuts::pretty(b)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Err(_) => create_by_hand().to_string(),
        };
        notify_welcome(app, &body);
        return;
    }
    let body = match shortcuts::current_exe()
        .ok_or_else(|| "no path".to_string())
        .and_then(|e| shortcuts::install(&e, &overrides))
    {
        Ok(p) if p.conflicts.is_empty() => welcome_shortcuts().to_string(),
        Ok(p) => {
            let names: Vec<String> = p
                .conflicts
                .iter()
                .map(|(t, b, _)| format!("{t} ({b})"))
                .collect();
            trf!(
                "Some shortcuts were already taken and were left alone: {}. Assign them in System \
                 Settings → Keyboard → Shortcuts → Custom Shortcuts.",
                names.join(", ")
            )
        }
        Err(e) => {
            debug!("first run: shortcuts not registered ({e})");
            create_by_hand().to_string()
        }
    };
    notify_welcome(app, &body);
}

fn welcome_shortcuts() -> &'static str {
    tr(
        "Super+V opens the clipboard history, Super+Ctrl+V the emoji and Super+Ctrl+C the \
         characters.",
    )
}

fn create_by_hand() -> &'static str {
    tr("Create a keyboard shortcut that runs “cinnaclip --clipboard” to open the history.")
}

fn notify_welcome(app: &Rc<App>, body: &str) {
    debug!("first run: {body}");
    let n = gio::Notification::new(tr("CinnaClip is ready"));
    n.set_body(Some(body));
    app.gtk_app.send_notification(Some("welcome"), &n);
}

/// Prints the result of registering or removing the shortcuts (same format as the old
/// shortcuts.py).
fn report(r: Result<shortcuts::Plan, String>) -> glib::ExitCode {
    match r {
        Err(e) => {
            eprintln!(
                "{e}. {}",
                tr("Create the shortcuts by hand with the commands in the README.")
            );
            glib::ExitCode::FAILURE
        }
        Ok(p) => {
            if p.add.is_empty() && p.conflicts.is_empty() {
                println!(
                    "  {}",
                    trf!("CinnaClip shortcuts removed: {}", p.reset.len())
                );
            }
            for (_, title, _, binding) in &p.add {
                println!("  {binding:<28} {title}");
            }
            for (title, binding, who) in &p.conflicts {
                println!(
                    "  {binding:<28} {}",
                    trf!("{}: NOT registered, already used by {}", title, who)
                );
            }
            if !p.conflicts.is_empty() {
                println!(
                    "  {}",
                    tr("Change those shortcuts in System Settings → Keyboard → Shortcuts.")
                );
            }
            glib::ExitCode::SUCCESS
        }
    }
}

/// After `App::restart`: wait (up to 10 s) for the previous instance to release its D-Bus name.
/// Otherwise this one would consider itself secondary and forward the command to one that is
/// closing.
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
                Some(glib::VariantTy::new("(b)").expect("valid type")),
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
    debug!("restart: the previous instance did not close within 10 s");
}

fn main() -> glib::ExitCode {
    let mut argv: Vec<String> = std::env::args().collect();
    if argv.get(1).map(String::as_str) == Some(AFTER_RESTART) {
        argv.remove(1);
        wait_for_old_instance();
    }
    let args: Vec<String> = argv.iter().skip(1).cloned().collect();
    if !matches!(
        args.first().map(String::as_str),
        Some("-h" | "--help" | "-v" | "--version")
    ) {
        migrate::from_canela();
    }
    // The language comes before any text (including the help and the terminal messages).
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
        // Shortcuts: they need neither the instance nor the display, only GSettings.
        Some("--setup-shortcuts") if !shortcuts::available() => {
            println!(
                "  {}",
                tr(
                    "This isn't a Cinnamon session: CinnaClip listens for its shortcuts by itself while it is running."
                )
            );
            return glib::ExitCode::SUCCESS;
        }
        Some("--setup-shortcuts") => {
            let exe = args.get(1).cloned().or_else(shortcuts::current_exe);
            let Some(exe) = exe else {
                eprintln!(
                    "{}",
                    tr("Could not find cinnaclip's path; pass it: --setup-shortcuts PATH")
                );
                return glib::ExitCode::FAILURE;
            };
            // The shortcuts chosen in the preferences (if config.toml exists; without creating it,
            // so the first run is not skipped).
            let overrides = config::Config::try_load()
                .map(|c| c.shortcuts)
                .unwrap_or_default();
            return report(shortcuts::install(&exe, &overrides));
        }
        Some("--remove-shortcuts") => return report(shortcuts::remove()),
        _ => {}
    }
    // Cinnamon uses X11; experimental Wayland sessions go through XWayland.
    gdk::set_allowed_backends("x11");

    let gapp = gtk::Application::new(Some(APP_ID), gio::ApplicationFlags::HANDLES_COMMAND_LINE);
    let state: Rc<RefCell<Option<Rc<App>>>> = Rc::new(RefCell::new(None));

    let s = state.clone();
    gapp.connect_startup(move |gapp| {
        debug!("startup: {APP_ID}, data in {}", db::data_dir().display());
        // First run = there is no config.toml yet (Config::load creates it inside App::new).
        let first_run = !config::path().exists();
        let app = App::new(gapp);
        if first_run {
            welcome(&app);
        } else if !shortcuts::available()
            && shortcuts::editable()
            && let Err(e) = app.start_grabs()
        {
            debug!("grab: {e}");
        }
        clip::start(&app);
        add_actions(&app);
        chars::warm_up();
        std::mem::forget(gapp.hold()); // stay alive with no visible windows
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
            debug!("command {:?} (remote: {})", args, cl.is_remote());
            handle(app, &args, cl.is_remote());
        }
        0
    });
    gapp.connect_activate(|_| {});
    gapp.run_with_args(&argv)
}
