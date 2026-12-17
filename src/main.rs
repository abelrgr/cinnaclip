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
mod shortcuts;
mod ui;
mod x11;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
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

const HELP: &str = "Canela — portapapeles, emoji y caracteres para Cinnamon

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
                     atajos, avanzado)
      --config       Abrir el archivo de configuración (config.toml)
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
        Some(other) => eprintln!("Opción desconocida: {other} (usa --help)"),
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
        Ok(p) if p.conflicts.is_empty() => {
            "Super+V abre el historial del portapapeles, Super+Ctrl+V los emoji y Super+Ctrl+C \
             los caracteres."
                .to_string()
        }
        Ok(p) => {
            let names: Vec<String> = p
                .conflicts
                .iter()
                .map(|(t, b, _)| format!("{t} ({b})"))
                .collect();
            format!(
                "Algunos atajos ya estaban ocupados y no se tocaron: {}. Asígnalos en \
                 Configuración del sistema → Teclado → Atajos → Personalizados.",
                names.join(", ")
            )
        }
        Err(e) => {
            debug!("primer arranque: atajos no registrados ({e})");
            "Crea un atajo de teclado que ejecute «canela --clipboard» para abrir el historial."
                .to_string()
        }
    };
    debug!("primer arranque: {body}");
    let n = gio::Notification::new("Canela está lista");
    n.set_body(Some(&body));
    app.gtk_app.send_notification(Some("bienvenida"), &n);
}

/// Imprime el resultado de registrar o quitar los atajos (mismo formato que el viejo shortcuts.py).
fn report(r: Result<shortcuts::Plan, String>) -> glib::ExitCode {
    match r {
        Err(e) => {
            eprintln!("{e}. Crea los atajos a mano con los comandos del README.");
            glib::ExitCode::FAILURE
        }
        Ok(p) => {
            if p.add.is_empty() && p.conflicts.is_empty() {
                println!("  Atajos de Canela quitados: {}", p.reset.len());
            }
            for (_, title, _, binding) in &p.add {
                println!("  {binding:<28} {title}");
            }
            for (title, binding, who) in &p.conflicts {
                println!("  {binding:<28} {title}: NO registrado, ya lo usa {who}");
            }
            if !p.conflicts.is_empty() {
                println!("  Cambia esos atajos en Configuración del sistema → Teclado → Atajos.");
            }
            glib::ExitCode::SUCCESS
        }
    }
}

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("-h" | "--help") => {
            print!("{HELP}");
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
                eprintln!("No se pudo saber la ruta de canela; pásala: --setup-shortcuts RUTA");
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
    gapp.run()
}
