# How to extend CinnaClip (recipes)

Each recipe lists **all** the places to touch. At the end of any of them: `make check`, `make e2e` if there is UI, and update `docs/PROGRESS.md` + `README.md`.

---

## 1. New configuration option

1. `src/config.rs`: add the field to `Config` with a `///` comment (seen in the code, not in the TOML) and its value in `impl Default`.
2. Read it where it is used: `app.cfg.borrow().my_option`. Don't hold a `borrow()` while calling another function that may ask for `borrow_mut()`.
3. Add it to the preferences window (`src/ui/prefs.rs`, on the page it belongs to) with `row(...)` and `app.update_cfg(|c| c.my_option = v)`: it saves, sanitizes and applies. If it needs a range, clamp it in `Config::sanitized`. If changing it needs more than reading it when used (like the tone of the button), add it to `apply_config`.
4. Test in `config.rs` if it has validation or special values.
5. README → Configuration section.

> `#[serde(default)]` keeps old `config.toml` files working. To **rename** a key use `#[serde(alias = "old_name")]`.

## 2. New clipboard item type (`Kind`)

Example: `Email`, `Path`, `Number`, `Json`.

1. `src/db.rs`: variant in `enum Kind` + `as_str` / `parse` / `label` / `icon` (name of a symbolic icon that exists in Mint-Y or Adwaita) + add it to `KIND_CYCLE` (and change its length).
2. `src/clip.rs`: function `is_xxx(t)` and its place in `detect_kind` (order matters: most specific first). Tests in `clip::tests`.
3. `src/ui/clipboard.rs`:
   - `make_row`: special rendering if needed (like the circle for `Color`).
   - `preview`: preview text if it isn't the content as is.
   - `activate_clip` (`default_action` branch): what Ctrl+Enter does.
   - `show_row_menu`: label of the action button (`action_label`).
4. No migration needed: `kind` is TEXT.
5. `scripts/e2e.sh`: copy an example and adjust the `check "detected kinds"`.

## 3. New shortcut inside the window

1. `src/ui/keys.rs` → `on_key_press`. Respect the order: Escape › tab switching › Enter › per-mode shortcuts › redirection of printable keys to the search box. Return `Stop` if you consumed it.
2. Keep Latin American/Spanish keyboards in mind (dead keys such as `dead_grave`, `º`, `ç`): offer an alternative if the key doesn't exist in LatAm.
3. Update the `CLIP_HINT` hint (in `ui/mod.rs`) if it belongs to the clipboard, and the README table.
4. Add a step in `scripts/e2e.sh` (`xdotool key …` + `check`).

## 4. New command-line command / D-Bus action

1. `src/main.rs` → `handle()`: new branch `Some("--my-option") => …`.
2. If it must exist over D-Bus: `add_actions()` with `gio::SimpleAction::new("name", param_type)`.
3. Update `HELP_EN`, `HELP_ES` and the README.
4. If it is purely informative and doesn't need the instance (like `--help`), handle it in `main()` before creating the `gtk::Application`.

## 5. New global shortcut (Cinnamon)

1. `src/shortcuts.rs` → `SHORTCUTS` (`title, flag, binding`). Binding format: `<Super><Primary><Shift>key`. If it conflicts with a Cinnamon shortcut or someone else's custom one, `--setup-shortcuts` doesn't register it and says so.
2. Check that it doesn't conflict with Cinnamon shortcuts: `gsettings list-recursively org.cinnamon.desktop.keybindings | grep -i <key>`.
3. README → global shortcuts table. The user has to run `./install.sh` again (or `cinnaclip --setup-shortcuts`).

## 6. New tab (`Mode`)

Example: "Snippets" or "Favorite symbols".

1. `src/ui/mod.rs`:
   - variant in `enum Mode`, `from_index` (change the `% 3`), `page()`;
   - entry (theme icon, name) in `TABS`: the tab buttons are built from it;
   - page in the `Stack` (`stack.add_named(&page, Mode::X.page())`) and its widgets as fields of `App`;
   - `set_mode`: search box placeholder; `refresh`: new branch; `cycle_mode`: change the `rem_euclid(3)`.
2. New file `src/ui/my_tab.rs` with `use super::*; impl App { … }` and `mod my_tab;` in `ui/mod.rs`.
3. `src/ui/keys.rs`: Enter, navigation and `Alt+N`.
4. `src/main.rs`: CLI flag and value in the `toggle` action.
5. Optional global shortcut (recipe 5).

## 7. Database change

1. Add a string **at the end** of `MIGRATIONS` in `src/db.rs` (`ALTER TABLE …`, `CREATE TABLE …`, indexes). Never edit or reorder the existing ones.
2. Adjust `Item`, the `SELECT` in `list()` and the affected methods.
3. Test in `db::tests` (the test `idempotent_migrations` already checks that all of them are applied).

## 8. Emoji and character data

- Update emoji: `make emoji-data` (or `scripts/update-emoji-data.sh 18.0.0`). If the system font is updated, raise the default `emoji_max_version` in `config.rs`.
- Change group names or categories: `emoji::GROUPS`.
- Add blocks to the character map: `chars::BLOCKS` (`name`, `start`, `end`). The test `valid_blocks` verifies that none is empty.
- Search emoji in another language: in `tools/gen_emoji.py` add the terms from `pkg/<language>/data.json`.

## 9. Installation and packaging

If you add a file that gets installed (icon, `.desktop`, service, etc.):
1. Template in `packaging/` (use `@BIN@` if it needs the path of the binary).
2. `install.sh` (copy it), `uninstall.sh` (delete it).
3. `Cargo.toml` → `[package.metadata.deb] assets` and, if it is a template, the `sed` in the `deb` target of the `Makefile`.

Icons: `packaging/icons/hicolor` has the color one (`scalable`), one redrawn for 16 px and the symbolic one for the panel. In the symbolic one everything is shapes with `fill`: GTK recolors it by filling, and a `stroke` wouldn't look right.

## 10. Renaming the app

`src/main.rs` (`APP_ID`, `APP_NAME`, `BIN`, `HELP_EN`, `HELP_ES`), `Cargo.toml` (`name`, deb assets), `install.sh` / `uninstall.sh` (`APP_ID`, paths), `packaging/*.desktop.in` (file name and `Name=`), `src/shortcuts.rs` (titles of `SHORTCUTS`, `is_ours`), `Makefile` (`BIN_*`), `scripts/e2e.sh` (DB paths), README and these docs. Then `grep -ri cinnaclip .` for whatever is left. Existing users' data stays in the old folders: decide whether to migrate it.

## 11. New example action (Phase 5)

1. `src/actions.rs` → `defaults()`: add its name to `DEFAULT_NAMES` (and its translation in `i18n.rs`) and an `act(name(i), kinds, expression, command, stdin, output)`. If the program may not be installed, that's fine: the action isn't shown while it is missing.
2. If the content can start with `-`, send it through `stdin` (or inside a URL with `{text_url}`), never as a bare argument with `{text}`.
3. A new variable goes in `VARIABLES` and in `variable()`, with its test in `actions::tests`. The test `sample_actions_are_valid` counts the example ones.
4. README → Custom actions section.

## 12. New visible text (language)

1. Write it in English inside `tr("…")` (`crate::i18n::tr`), or `trf!("… {} …", value)` if it carries values. No `format!` with the text inside: the whole template has to be the literal.
2. Add the pair (english, spanish) to the `ES` table in `src/i18n.rs`, in the section for the file.
3. If the text lives in a constant (like `chars::BLOCKS`), translate it where it is shown (`tr(name)`) and list the constant in `from_constants()` in the tests of `i18n.rs`.
4. `cargo test all_translated` fails if a translation is missing, if there is an extra one or if the `{}` don't match.
5. `debug!` logs and comments are in English and are not translated.
