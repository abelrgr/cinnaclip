# CinnaClip — guide for agents (Claude Code)

Native app for **Linux Mint / Cinnamon (X11)**: clipboard history, emoji picker and character map. Equivalent to Glyphous (a GNOME Shell extension, which doesn't work on Cinnamon). Rust + GTK3 + SQLite. A single resident binary; `cinnaclip --x` invocations are forwarded to that instance over D-Bus (GApplication).

Project language: **English** (code, comments, docs, commits). The UI is bilingual (English and Spanish) and English is the source language. The user, Abel, may still write in Spanish.

## Before starting any task

1. Read `docs/PROGRESS.md` (current state and the last thing done) and the active phase in `docs/PHASES.md`.
2. If the task touches something non-obvious, check `docs/DECISIONS.md` (don't reopen decisions without a new reason) and `docs/ARCHITECTURE.md`.
3. For specific recipes (new item type, new config option, new tab, new shortcut, DB migration) follow `docs/EXTENDING.md`.

## When finishing any task

1. `make check` must pass (fmt + clippy `-D warnings` + tests). If you touched the UI, clipboard, keyboard or pasting: `make e2e` too.
2. If you added pure logic, add unit tests next to the module (`#[cfg(test)] mod tests`).
3. If you added a user flow, add a step with `check` in `scripts/e2e.sh`.
4. Update `docs/PROGRESS.md` (what was done, what is missing, problems). Tick the task in `docs/PHASES.md`. If you made a design decision, add it to `docs/DECISIONS.md`.
5. If something visible to the user changed (shortcut, option, command), update `README.md`.

## Commands

```bash
make setup        # apt dependencies + clippy/rustfmt (once)
make check        # fmt --check + clippy -D warnings + cargo test   ← mandatory
make e2e          # real test in Xvfb: copies, searches, pins, pastes, emoji, characters, incognito
make dev          # runs the DEV instance in the foreground with logs
make open-clip    # (another terminal) opens the dev instance's window; also open-emoji / open-chars
make install      # installs the release version for the user (ASK FIRST: touches shortcuts and autostart)
make deb          # .deb package (cargo-deb); make deb-test installs it in a clean Ubuntu 24.04 (Docker)
                  # release: CHANGELOG.md section + version in Cargo.toml, then tag vX.Y.Z (ASK FIRST: it publishes)
make emoji-data   # regenerates data/emoji.tsv from emojibase
```

**Dev vs installed instance:** debug builds use `APP_ID = io.github.abelrgr.CinnaClip.Devel` and the folders `~/.config/cinnaclip-dev`, `~/.local/share/cinnaclip-dev`. That way `cargo run` does NOT clash with the installed CinnaClip (if they used the same ID, the command would be forwarded to the installed one). The global shortcuts point to the installed one; to test the dev one use `make open-*`.

**Logs:** `crate::debug!(...)` prints always in dev, and in release with `CINNACLIP_DEBUG=1`.

## Code map

| File | What it does |
|---|---|
| `src/main.rs` | IDs/constants, `debug!`, CLI (`handle`), D-Bus actions (`add_actions`), startup |
| `src/ui/mod.rs` | struct `App` (all the state + widgets), window construction, signals, `show/hide/toggle`, position next to the pointer, `finish` (close + paste) |
| `src/ui/clipboard.rs` | Clipboard tab: rows, context menu, copy/default action, pin/tag/delete |
| `src/ui/emoji_page.rs` | Emoji tab; `fill_flow` (grid shared with characters) |
| `src/ui/chars_page.rs` | Characters tab |
| `src/ui/keys.rs` | ALL the shortcuts inside the window (`on_key_press`) |
| `src/clip.rs` | watches the clipboard's `owner-change`, decides the type (file/image/text) and classifies text (`detect_kind`) |
| `src/db.rs` | SQLite: `Kind`, `Item`, `Filter`, versioned migrations, CRUD, recent items |
| `src/config.rs` | `Config` (TOML with `#[serde(default)]`), `try_load`/`sanitized`; also `excluded_apps` and `[shortcuts]` |
| `src/emoji.rs` | embedded data `data/emoji.tsv`, es/en accent-insensitive search, skin tones |
| `src/chars.rs` | Unicode blocks, name index (lazy), search by name/code |
| `src/x11.rs` | XTest (simulated Ctrl+V), class of the active window, `_NET_ACTIVE_WINDOW` |
| `src/actions.rs` | custom actions (pure): `[[actions]]`, variables, whether they apply; they run without a shell in `ui/clipboard.rs::run_action` |
| `src/fuzzy.rs` | history search: by letters (`nucleo-matcher`) or by words (`search_mode`) |
| `src/i18n.rs` | interface language: `tr("text in English")`, `trf!`, table `ES`; a test requires a translation for every marked text |
| `src/migrate.rs` | adopts the data of Canela, the app's old name (ADR-031) |
| `src/caret.rs` | position of the active app's text cursor through AT-SPI (`open_at = "caret"`) |
| `src/shortcuts.rs` | Cinnamon global shortcuts with `gio::Settings` (`--setup-shortcuts`, `--remove-shortcuts`, first run), conflict detection |
| `src/ui/prefs.rs` | preferences window (`--preferences [PAGE]`), editable shortcuts, live reload of `config.toml` (`gio::FileMonitor`) |
| `src/ui/prefs/actions_page.rs` | Actions page: list and form (command on one line ↔ arguments with `actions::parse_command`/`format_command`) |
| `src/ui/tray.rs` | panel icon (StatusNotifierItem with `ksni`, own thread → `async_channel` → GTK thread), option `show_tray_icon` |
| `src/ui/theme.rs` | WCAG contrast, light/dark tag palette depending on the theme, window CSS |
| `src/ui/icons.rs` | own icon or, if it isn't installed, the theme's generic one |
| `site/` | web page, published with the apt repository by `apt.yml` (no build step; screenshots are real ones) |
| `packaging/` | `.desktop.in` templates (`@BIN@`) and SVG icons (`icons/hicolor`) |
| `scripts/e2e.sh` | end-to-end test with asserts (own D-Bus bus without activation: `scripts/e2e/session-bus.conf`, ADR-013) |

## Rules and known pitfalls

- **Flathub: never write, review or suggest the Flatpak manifest, the submission or its texts**, nor save drafts of them: Flathub forbids AI in them and Abel does that part (`docs/FLATHUB.md`).
- **GTK3, not GTK4.** GTK4 doesn't allow moving windows on X11 nor `keep_above`/`skip_taskbar`, and Cinnamon/Mint themes are GTK3. Crate `gtk 0.18` (gtk3-rs): unmaintained upstream but stable; don't migrate without an explicit decision (see DECISIONS).
- **gtk-rs 0.18 API:** event handlers return `glib::Propagation` (not `Inhibit`). `Clipboard::connect_owner_change` doesn't exist: `connect_local("owner-change", …)` is used.
- **Signals:** use the `weak!(self, app, |args| body)` macro (in `ui/mod.rs`) to avoid creating `Rc` cycles. If the signal must return a value (`Propagation`), connect by hand with `Rc::downgrade`.
- **Methods in `ui` submodules**: if another submodule calls them, mark them `pub(super)`.
- **Right click on a FlowBox** (emoji, characters): it has no window of its own and gets no button events; a `gtk::GestureMultiPress`, kept alive in `App::gestures`.
- **Never open modal dialogs or a `gtk::Menu`** in the window: they steal the focus and the window hides (`hide_on_focus_out`). Use `gtk::Popover`.
- **Closing the window:** use `leave()` (it returns the focus to the source window, ADR-029) and not `hide()`, unless the user went to another window.
- **Pasting with XTest:** the events have pauses of ~8 ms and a flush between each one; in a burst GTK ignores them (verified). Don't remove them.
- **What the app itself copies from emoji/characters** is marked in `app.ignore_next` so that it doesn't enter the history.
- **DB:** never edit a published migration in `MIGRATIONS`; add a new one at the end.
- **Config:** every new key needs a value in `impl Default`; with `#[serde(default)]` old files keep working.
- **Visible text:** always in English inside `tr("…")`/`trf!`, with its Spanish translation in the `ES` table of `src/i18n.rs` (recipe 12). `debug!` messages are in English and are not translated.
- **Style:** no hard-coded colors; use the theme's (`@theme_…`) in `CSS` (`ui/mod.rs`) and check with `make themes` (ADR-026). Preferences pages: `card()` + `row`/`block`.
- **Emoji data:** `data/emoji.tsv` is generated; don't edit it by hand (use `make emoji-data` / `tools/gen_emoji.py`).
- Don't run `./install.sh`, `make install`, `./uninstall.sh`, `cinnaclip --setup-shortcuts` or `cinnaclip --remove-shortcuts` without asking for confirmation: they modify the user's real session. To test shortcuts use `GSETTINGS_BACKEND=keyfile` with a temporary HOME (like `scripts/e2e.sh`).
- Wayland: out of scope except in its own phase. Everything assumes X11 (`gdk::set_allowed_backends("x11")`).
