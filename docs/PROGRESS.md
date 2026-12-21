# Progress

> State file to resume work after losing the context. Update at the end of each session: what was done, what is pending and the problems. Newest first.

## Current state

- **Active phase:** 7 — Distribution (Phase 1 with manual tests pending; Phases 2 to 6 done)
- **Next task:** none active: use it, collect problems, and 7.7 (Abel) when there is some history. Pending by hand: 1.1, 1.2, 1.5 (live theme change), 1.6 (`make memlog`) and the welcome of 2.3; see the log
- **Version:** 0.1.2
- `make check`: ✅ (97 tests) · `make e2e`: ✅ (84 checks + 2 at 2× scale, Linux Mint 22 with Cinnamon, in Xvfb) · `make deb-test`: ✅ (12 checks in a clean Ubuntu 24.04)

## Log

### 2026-12-21 — Right-click menu on emoji and characters
**Done**
- Menu on emoji and characters (`show_emoji_menu`, `show_char_menu`; shared helpers `item_menu`, `menu_entry`, `open_menu` in `ui/mod.rs`), favorite characters (row 1 of the block list: `CHARS_FAVORITES`), `Db::remove_recent`, and "Preview" in the history menu.
- The FlowBox has no window of its own: the right click goes through a `GestureMultiPress` kept in `App::gestures`.

- `make check` 97 tests; `make e2e` 144 checks, 13 of them new; `make themes` AA.

**Problems**
- Abel's system is now Linux Mint 27 (Ubuntu 26.04 base). The upgrade removed `libgtk-3-dev` (nothing links until `make setup`), and PyGObject now loads GTK 4 unless told: the test helpers must call `gi.require_version` for Gtk and Gdk (`scripts/e2e/rich.py` didn't for Gdk).

### 2026-12-18 — Release 0.1.2
**Done**
- `scripts/third-party.py` (run by `make deb`) writes the license notices of every crate in the binary, from `Cargo.lock`; those of emojibase, Unicode and the Rust standard library are in `packaging/licenses`. `deb-test.sh` checks that the package has them.
- Comparison with Windows updated in the page and the README: both keep the formatting.

**Order when publishing**
- If the commit of the release also changes `site/`, push the tag first and `main` when the release ends: the push to `main` would deploy that commit without the new package, and GitHub Pages ignores the second deployment (ADR-034).

### 2026-12-18 — Fix: Cinnamon kept the old shortcuts ✅
**Done**
- Reported by Abel: after reinstalling, Super+V still tried to run `~/.local/bin/canela`. Cinnamon only reads the shortcuts again when `custom-list` changes, and it was written with the same names. Now the `__dummy__` entry is added or removed, like Cinnamon's own settings do (`ensure_changes` in `src/shortcuts.rs`). Reproduced and verified with the real dconf in an isolated session.

### 2026-12-18 — Text formatting in the history (ADR-037) ✅
**Done**
- The HTML of copied text is saved and pasted with Enter; Shift+Enter pastes without it. Option `keep_formatting` in Preferences, "with formatting" in the list, and its entry in the item menu.
- `make e2e`: 8 new checks with `scripts/e2e/rich.py`. Also checked with real Firefox and Chrome in Xvfb: bold, links, tables and accents arrive, even after closing the app they were copied from.

- Pasting with formatting into OnlyOffice: checked by Abel. LibreOffice not tried.

### 2026-12-18 — Web page
**Done**
- `site/index.html`: presentation page at https://abelrgr.github.io/cinnaclip/, chosen by Abel among three designs. `scripts/apt-repo.sh` copies it next to the apt repository, whose addresses don't change; `apt.yml` publishes it when `site/` changes. Screenshots taken from the app at 2×.
- Comparison with the clipboard history of Windows 11 in the page and the README, including what Windows does better. If a limit changes (`max_history`, formats…), update both.

### 2026-12-18 — 7.6 Other desktops and Flatpak ✅
**Done**
- Own global shortcuts outside Cinnamon (`src/grab.rs`, ADR-035), editable in Preferences. `scripts/desktops-test.sh` (in `make e2e`): 11 checks with each window manager installed; here, Openbox, Metacity and Muffin.
- Inside Flatpak (throwaway installation, GNOME 50 runtime): history, pasting, emoji, actions, panel icon and autostart work. What is left is in `docs/FLATHUB.md`.

**Manual checks pending**
- A real Xfce or MATE session.

### 2026-12-18 — 7.4 evaluated and 7.5: apt repository, released with 0.1.1 ✅
**Done**
- 7.4: ways to reach Mint's Software Manager compared, Flatpak included (ADR-033).
- 7.5: `scripts/apt-repo.sh`, `scripts/apt-key.sh`, `apt.yml`, and the source and key inside the .deb (ADR-034). `scripts/apt-repo-test.sh` (10 checks, in `make deb-test`): install, update through apt, reject a swapped package and a tampered index, purge.

- Published with Abel's key. The first deployment of 0.1.1 didn't go online: GitHub Pages ignores a second deployment of the same commit (ADR-034). The workflow now checks it.

### 2026-12-18 — 7.1 First release: v0.1.0 ✅
**Done**
- `make deb` verified for the first time: complete metadata, dependencies and contents. `make deb-test` installs it in a clean Ubuntu 24.04 with Docker, starts it, checks the shortcuts and purges it.
- `.github/workflows/release.yml` and `CHANGELOG.md` (ADR-032).
- CI green on GitHub for the first time (Muffin needed the schemas of `cinnamon-settings-daemon`).

- Published https://github.com/abelrgr/cinnaclip/releases/tag/v0.1.0. The .deb downloaded from there passes `scripts/deb-test.sh` and its checksum.

### 2026-12-18 — Renamed to CinnaClip ✅
**Done**
- New name everywhere (ADR-031): binary, app ID, folders, icons, `.desktop` files, scripts, docs and the repository, now https://github.com/abelrgr/cinnaclip.
- `src/migrate.rs` adopts Canela's history and configuration, with tests, and `install.sh` removes the old installation.
- First CI run on GitHub: only the sound check failed, because `canberra-gtk-play` wasn't installed. Fixed in the workflow; the check is now skipped if the program is missing.
- Second CI run: the pasting checks failed because zenity 4 (GTK4, Ubuntu's) takes longer to open than the fixed wait. The tests now use their own GTK3 window (`scripts/e2e/entry.py`) and wait until it has the focus. The log also showed that, with no other window open, CinnaClip noted itself as the origin window; fixed.

**Manual checks pending**
- None: Abel installed it over Canela, and the history, images, settings and shortcuts carried over.

### 2026-12-18 — Project language: English ✅
**Done**
- Code, comments, tests, scripts, docs and slash commands translated (ADR-030).
- English is the source language of the UI strings and Spanish the translation (`ES` table in `src/i18n.rs`).
- The old `--preferences` page names still work.

### 2026-12-18 — It didn't paste with an "always on top" window ✅
**Done**
- Reported by Abel in xed. The log in his session showed that the key was going to Brave, which had a floating window always on top. Two causes: Muffin focuses the topmost one when CinnaClip closes, and `activate_window` was losing the request. Fixed (ADR-029).
- `scripts/return-test.sh` (Muffin in Xvfb): 5 checks, inside `make e2e`. The log now says which window receives the key.

### 2026-12-18 — "Mint native" redesign (ADR-026) ✅
**Done**
- Window: search box at the top, underlined tabs with theme icons, filters by type and "pinned only" with one click, rows with a tile, main keys in the footer and rounded corners.
- Preferences: side list with icons, a title per page and options in grouped cards (Window, System, History, When copying, Privacy).
- AA contrast in 7 themes (`make themes`), now also for the selected row. Corners tested with Muffin in Xvfb. e2e: click on a filter.

- Pinned items at the top of the list; when unpinned, the item returns to its place (ADR-027).
- Character block list in a popover: before, it took up the whole screen with a gap at the top (ADR-028).

**Manual checks pending**
- Reinstall and see it in your session.

### 2026-12-18 — Actions editable in Preferences ✅
**Done**
- Preferences → Actions (`src/ui/prefs/actions_page.rs`, ADR-025): add, edit, move up, move down and delete (two clicks), and restore the example ones. The form has name, command with buttons to insert the data, types, regular expression, result, standard input and Ctrl+Enter. It validates before saving and says what is missing.
- `actions.rs`: `parse_command`, `format_command` and `validate`, with tests (round trip with quotes, backslashes and newlines).
- e2e: create an action with the keyboard, rejection without a name, edit without changes and delete.

### 2026-12-18 — 7.3 Own icon and "About" ✅
**Done**
- **Icon** (ADR-024): a cinnamon-colored clipboard with a stick rolled up in the paper. Three SVGs in `packaging/icons/hicolor`: color, 16 px and symbolic for the panel. Used by the windows, the panel, the `.desktop` files, `install.sh`, `uninstall.sh` and the `.deb`. If it isn't installed, the generic one is used (`ui/icons.rs`).
- Reviewed at 16–128 px on light and dark backgrounds. The copy done by `install.sh` was tested in a temporary folder and the generic fallback with the binary on its own. The e2e installs the icons in its test HOME.
- **About**: new page in Preferences (`--preferences about`) and entry in the ☰ menu. Shows version, license, and the author's name and links (https://abelgalloruiz.me/). Check in e2e.

**Manual checks pending**
- Reinstall with `./install.sh` and see the icon in the panel, the Cinnamon menu and the notifications. The `.deb` `assets` are untested (`cargo-deb` missing).
- Open the "About" links.

### 2026-12-17 — Fixes requested after Phase 6 and language (7.2) ✅
**Done**
- **Clicking the Characters block list closed the window**: the drop-down list takes the keyboard and that arrived as a focus loss. Now it is decided 120 ms later and the window doesn't hide if the list is open or the window got the focus back (ADR-022). Reproduced and verified in Xvfb; check in e2e.
- **Tab names**: option `show_tab_labels` (Preferences → General). When off, the tabs show only the icon and the name stays as a tooltip. Live.
- **Actions page** rewritten: it explains what they are (with examples), how they are used (right click or Shift+F10, Ctrl+Enter), lists each action with where it appears and whether it is available or its program is missing, and leaves the technical format at the end.
- **Spanish/English language** (`src/i18n.rs`, ADR-021): `language = "auto" | "es" | "en"` in Preferences → General, with a "Restart CinnaClip" button (also `cinnaclip --restart`). ~200 texts translated: window, menus, preferences, panel, notifications, terminal help, Unicode blocks, categories and shortcut names. A test fails if a marked text has no translation.
- English emoji names: new column in `data/emoji.tsv` (at the end, optional), written by `tools/gen_emoji.py`. Regenerated with emojibase-data 18.0.0: same 1923 emoji and same columns as before, only the English name is added. Test `english_names`.
- e2e: 61 → 69 (last character with Ctrl+1, block list opened and closed, tabs without a name, `--restart` with `language = en` and back to `es`, help in English). The e2e sets `LANGUAGE=es` because the checks look for text in Spanish.

- **Last used characters**: fixed row below the block list with the last 5 (in any block and while searching). Click or Ctrl+1…5 copies and pastes them; the tooltip gives the code and the name. Check in e2e.

- **Combination to paste in terminals**: `terminal_paste` (`ctrl+shift+v` by default, `shift+insert`, `ctrl+v`), drop-down in Preferences → Pasting. With Shift+Insert the text is also put in the primary selection, because xterm, urxvt or kitty paste that one with Shift+Insert. e2e: zenity as a "terminal" with Shift+Insert.

- **Search by letters or by words**: `search_mode` (`fuzzy` by default, `words`), drop-down in Preferences → Clipboard. By words, each word has to be in the text (ignoring case and accents) and the history order is kept. It doesn't use nucleo: its substring search (0.3.1) didn't find words after an accent ("leche" in "Un Café con Leche"). e2e: "glphus" finds nothing by words and "glyph" does.

**Manual checks pending**
- Try Shift+Insert in your real terminal.
- With the system in English (`LANG=en_US`), `language = "auto"` puts CinnaClip in English: choose "Español" in Preferences → General if preferred.


### 2026-12-17 — Phase 6: polish ✅
**Done**
- **6.8 Emoji ranking** (`emoji::search`). Order: exact name › all the words are complete tags › the name starts with the search › contains it › the rest. Within each group: your recent ones, then the most used (`POPULAR`, from Unicode's 2021 frequency list), then the shortest name. "corazon", "heart" → ❤️; "pulgar" → 👍; "fuego" → 🔥.
- **6.7 Favorite emoji**: ★ button between Recent and the categories. Ctrl+S on an emoji adds or removes it, and the status bar says whether it is a favorite. Table `favorites` with migration 2 (1 isn't touched). If there are no recent ones, it opens on Favorites (if there are any).
- **6.2 Shift+Enter = as plain text**: what is saved is already text, except files (their paths are pasted) and images (the path of the PNG). It doesn't enter the history again (`ignore_next`). It is also in the item menu.
- **6.1 Keep when the app closes** (ADR-019): `owner-change` with reason DESTROY or CLOSE → 300 ms → if the clipboard is still empty (csd-clipboard didn't recover it), the last history item is restored. Not in incognito. Option `keep_clipboard` (on by default), in Preferences → Clipboard.
- **6.5 Fuzzy search** (`src/fuzzy.rs`, `nucleo-matcher`): "glphus" → glyphous, "cafe" → café, words in any order, with equal scores the most recent; it looks at the first 4000 characters of each item. Files are compared by their readable path.
- **6.4 Large preview**: holding Space (with the search box empty or the focus on the list) shows a layer over the list with the image at full width (sharp on HiDPI) or the full text. It hides on release. In the clipboard, Space no longer copies: Enter copies.
- **6.6 Sounds**: option `sounds` (off by default). Plays `message` from the system theme with `canberra-gtk-play` only when something **new** is saved, with 150 ms between sounds. It carries `--property=canberra.enable=1` so that it plays even if the system's event sounds are off (on Abel's machine they are): the user turns the option on deliberately.
- **6.3 Next to the text cursor** (`src/caret.rs`, ADR-020): `open_at = "caret"`.
  - It takes the PID of the active window (`_NET_WM_PID`) and looks for the AT-SPI app with that PID; only that one is asked, because Cinnamon takes more than 1 s to answer.
  - It requests `Cache.GetItems` (the whole tree in one call) and looks for the focused control with Text; then `CaretOffset` and `GetCharacterExtents`. The window opens below the line, or above it if it doesn't fit.
  - If the app has no Cache, it walks only its visible nodes. If something is missing or 150 ms go by, it uses the pointer.
  - Measured in the real session with xed: **10–13 ms**. The first attempt, walking node by node, took 106 ms. `Collection.GetMatches` returns empty in GTK3, so it was discarded.
- e2e: 47 → 61 checks (14 new): ranking and favorites, Shift+Enter, image and text preview, fuzzy search, restoring when the app closes (and not restoring with the option off), sound only once, and next to the text cursor (with its own AT-SPI bus and zenity with accessibility) with its fallback to the pointer. `CANBERRA_DRIVER=null` keeps the test sounds from being heard.

**Manual checks pending**
- Try each thing in real use: Space for the preview, Shift+Enter with files from Nemo, `open_at = "caret"` in xed or in the terminal, and turn on the sounds to see if you like them.

### 2026-12-17 — Phase 5: custom actions ✅
**Done**
- **5.1** `src/actions.rs` (pure, with tests): `[[actions]]` in config.toml with `name`, `kinds`, `matches` (regular expression, `regex-lite`), `command`, `default` and two more keys that the example actions need:
  - **`stdin`:** the content goes through standard input. There is no size limit, and content starting with `-` can't pass for an option of the program (argument injection).
  - **`output`:** `""` (launch and forget), `"copy"`, `"paste"` or `"image"` (PNG that is copied and pasted).
  - **Variables:** `{text}`, `{text_url}` (percent-encoding RFC 3986), `{path}`, `{uri}` and `{file}` (private temporary file with the text, in `$XDG_RUNTIME_DIR/cinnaclip/`; those older than one day are deleted).
  - An action doesn't apply if the type or the expression don't match, if the expression is invalid or if it uses a variable that makes no sense for that type (e.g. `{path}` in a text). If its program is missing, it isn't shown.
- Execution (`ui/clipboard.rs::run_action`): `gio::Subprocess` with argv, **never a shell** (ADR-018). When there is output, it is awaited in the GTK loop without blocking; if it fails, a notification appears with the reason.
- **5.2** Item menu: below the type's own action appear the actions that apply. The one marked `default` replaces the type's action on Ctrl+Enter, and the type's one stays in the menu. Preferences → **Actions**: read-only list (types, Ctrl+Enter or menu, missing program) and an "Edit actions in config.toml" button.
- **5.3** Example actions (`actions::defaults()`, the default value of `actions`): Search the web, Open in the text editor (`{file}`), Format JSON (`python3`, stdin, pastes) and QR code (`qrencode`, stdin, pastes the image; it doesn't appear while it isn't installed).
- **Earlier bugs found and fixed:**
  - **The right-click menu never opened (since 0.1.0):** it was connected on the `ListBoxRow`, which has no window of its own and doesn't receive button events. Now it is on the `ListBox` with `row_at_y`. Checked with the 0.1.0 binary: it didn't open either.
  - **Inside a menu, Enter activated the row instead of the button:** the window's `on_key_press` ran first. Now it lets the keys through if the focus is inside a `Popover`.
  - New: **Menu key or Shift+F10** opens the item menu.
  - **Item menu leak:** with the menu actually opening, `make soak` went up 1.9 MB of own RAM in 15 rounds (~120 KB per opening). Each `Popover` stayed in a cycle with its buttons, which hold a reference to close it. Now it is destroyed on closing (`connect_closed` → `destroy` on idle), and the test gives +0.3 MB in 15 rounds, stable at ~36 MB.
- Tests: `actions::tests` (8) and `config::actions_in_toml`. Total 65.
- e2e, "Custom actions" section (8 checks):
  - Ctrl+Enter with stdin and copied output;
  - `matches` that doesn't match → the type's action;
  - `{file}`;
  - **no shell**: `$(touch …)` and `;` arrive as is and nothing is executed;
  - Format JSON;
  - that the default config includes the example actions;
  - menu with the keyboard (Shift+F10 → "Format JSON").
  - The e2e now uses its own `XDG_RUNTIME_DIR`: in an intermediate run the `{file}` file ended up in your `/run/user/1000/cinnaclip/`. It was deleted (it was the only one).

**Manual checks pending**
- Right-click an item in your Cinnamon and use an action; install `qrencode` to see the QR one.

### 2026-12-17 — Phase 4: panel icon ✅
**Done**
- **4.1** `src/ui/tray.rs`: StatusNotifierItem with `ksni` 0.3.9 (`default-features = false`, `async-io` + `blocking`: zbus without tokio). Cinnamon shows it with `xapp-sn-watcher`.
  - Left click: open/close the clipboard.
  - Menu: Clipboard, Emoji, Characters, Incognito mode (checkbox), Clear history, Preferences… and Quit.
  - Symbolic icon `edit-paste-symbolic`; in incognito, `view-conceal-symbolic`. The title and the tooltip change with the state.
  - `ksni` runs in its thread: each click sends a `Cmd` through `async_channel`, and a `spawn_local` on the GTK thread handles it (ARCHITECTURE: widgets are never touched from another thread). `set_incognito` updates the icon with `Handle::update`, so the shortcut, the window and the panel always agree.
  - Without a StatusNotifierWatcher (other desktops), `spawn` fails and there is simply no icon, without an error.
- **4.2** `show_tray_icon` (`true` by default), in Preferences → General. Applied live: `shutdown` of the handle or a new `spawn`.
- **4.3** (native Cinnamon applet): not needed, the SNI icon looks fine with `xapp-sn-watcher`.
- Tests: `ui::tray::tests` (different icon in incognito; complete menu; a click on "Emoji" sends the command through the channel).
- e2e: `scripts/e2e/sni.py` acts as the panel on the test bus: a fake StatusNotifierWatcher, plus calls to the icon's properties, `Activate` and `com.canonical.dbusmenu` (`GetLayout` and `Event clicked` by label). "Panel icon" section, 10 checks:
  - the icon registers, with its normal icon and the complete menu;
  - the click opens the clipboard;
  - incognito from the menu changes the icon, ticks the checkbox and doesn't save, and can be turned off;
  - `show_tray_icon = false/true` live.
- **In your real session** (dev instance, a few seconds): `xapp-sn-watcher` registered `io.github.abelrgr.CinnaClip.Devel` with `edit-paste-symbolic`; an `Activate` over D-Bus opened the window, and when the instance closed the icon left the list.

- Size and memory: `ksni` + zbus add 54 crates. The binary without symbols goes from 4.1 to 7.4 MB, and the icon adds ~0.1 MB of own RAM and 2 threads (measured in Xvfb with and without a panel). To compensate: `[profile.release]` with `strip` and "thin" LTO (7.2 MB, rebuilds in ~10 s; used by `make e2e`) and a new `[profile.dist]` with full LTO (6.0 MB) for `install.sh` and `make deb` (`target/dist/cinnaclip`).

**Manual checks pending**
- See the icon in your panel and use its menu with the mouse (and try incognito: the icon changes). It needs a reinstall (`./install.sh`): the installed CinnaClip doesn't have an icon yet.

### 2026-12-17 — Phase 3: preferences ✅
**Done**
- **Config** (`config.rs`): new keys `excluded_apps` and `shortcuts` (shortcut chosen per option, e.g. `--clipboard = "<Alt><Super>v"`).
  - `Config::try_load`: if the file has an error, it doesn't fall back to the default values.
  - `Config::sanitized`: clamps absurd values written by hand (history ≥ 10, width ≥ 320, tone ≤ 5…).
  - `parse_list`: reads lists one per line, without duplicates.
- **3.2 Live reload** (`ui/prefs.rs`): a `gio::FileMonitor` watches `config.toml` and groups the changes over 300 ms. If the file has an error, the current configuration is kept and it is noted in the log. Almost everything is read with `cfg.borrow()` at the time of use, so replacing `cfg` is enough; in addition, the button tone, the trimming of the history if the limit went down, and the size and refresh of the visible window are applied instantly.
- **3.4 Exclusion list** (`clip::is_excluded`): when the clipboard changes, if the `WM_CLASS` of the active window contains any entry of `excluded_apps` (case-insensitive), it isn't saved.
- **3.1 Preferences window**: a normal window with a sidebar and 6 pages: General, Clipboard, Emoji, Pasting, Shortcuts and Advanced.
  - Each control saves right away to `config.toml` and applies without restarting. The lists (terminals, excluded apps) are edited one per line.
  - "Reset" asks for two clicks, without modal dialogs, and keeps the shortcuts.
  - It opens from ☰ → Preferences…, with `cinnaclip --preferences [PAGE]` or with the D-Bus action `preferences`. With PAGE it opens on that page with the focus on its first control, remembered when building the window: `child_focus` on a page never shown picked any of them, as seen in the e2e.
- **3.3 Editable shortcuts**: on the Shortcuts page, each button waits for the new combination (Esc cancels).
  - It requires Ctrl, Alt or Super (`accel_from`) and is rejected if another Cinnamon shortcut, someone else's custom one or another of CinnaClip's uses it (`check_binding`).
  - The choice is saved in `config.toml` and all of them are registered again (`install` is idempotent); `--setup-shortcuts` and the first run respect it.
  - In dev it can't be edited, except with the test GSettings (`shortcuts::editable`).
- Tests: config (7), clip (`excluded_apps`), shortcuts (`shortcuts_chosen_by_the_user`, `pressed_key_to_shortcut`, `readable_shortcut`, `checks_conflicts_on_change`). Total 54.
- e2e: "Live configuration" and "Preferences" sections.
  - Reload with `sed -i` (replaces the file): `max_history = 10` trims the history.
  - In-place rewrite with `excluded_apps = ["zenity"]`: it doesn't save with zenity active, it does without it.
  - Broken config: the previous one is kept.
  - `--preferences` opens the window.
  - Shortcut changed to Super+Alt+V with the keyboard only: checked in the test GSettings and in `config.toml`.
  - Rejection of Ctrl+Super+V (already emoji's) and closing the window.

**Known limit**
- With a combination that Cinnamon already has assigned as a global shortcut, Cinnamon intercepts it before it reaches the preferences window: it can't be captured. It has to be freed first in System Settings → Keyboard. The same happens in any app.

**Manual checks pending**
- On real Cinnamon: change a shortcut from Preferences → Shortcuts and check that it works right away and that it appears in System Settings → Keyboard → Shortcuts → Custom Shortcuts.

### 2026-12-17 — Phase 2: native shortcuts, conflicts and first run ✅
**Done**
- **2.1** `src/shortcuts.rs`: registers and removes the Cinnamon custom shortcuts with `gio::Settings`, without Python. Before opening anything it checks that the schemas exist (`SettingsSchemaSource::lookup`), because `Settings::new` aborts the process if one is missing. The pure part is separate, with tests (`plan`, `normalize`, `is_ours`, `valid_id`): which old entries to delete, which free `customN` to use, the final `custom-list` and the uninstall.
  - CLI: `cinnaclip --setup-shortcuts [PATH]` and `cinnaclip --remove-shortcuts`. They run before creating the `gtk::Application`, so they need neither the instance nor the display.
  - `install.sh` and `uninstall.sh` use the binary. `packaging/shortcuts.py` was deleted. `is_ours` also recognizes the entries created by the old script.
  - Robustness: an invalid id in `custom-list` (empty or with `/`) made GLib abort when opening the path. Now it is kept in the list without opening it. Found with the e2e.
- **2.2** Conflicts: before registering, all the shortcuts of type `as` in `org.cinnamon.desktop.keybindings`, `.wm`, `.media-keys` and `org.cinnamon.muffin.keybindings` are read, plus other people's custom ones. They are compared normalized (`<Primary><Super>V` = `<Super><Control>v`). If there is a conflict, that shortcut isn't registered and it says what it conflicts with; the others are registered.
- **2.3** First run (no `config.toml`): a **release** build registers the shortcuts with the path of the binary itself and shows the "CinnaClip is ready" notification, with the shortcuts or with the ones that were in conflict. In dev, shortcuts are never registered, because they would point to `target/debug` and replace the installed one's.
- e2e: "Shortcuts" section (8 checks in release, 7 in dev) on **test GSettings**: `GSETTINGS_BACKEND=keyfile` in the temporary HOME, never the real dconf. It covers the first run, Super+V, the conflict with someone else's custom shortcut and with a Cinnamon one (`show-desktop`), idempotence, that the foreign one isn't touched and `--remove-shortcuts`. All the Xvfb scripts now set `GSETTINGS_BACKEND=keyfile`. The CI installs `cinnamon-desktop-data` (the schemas) to run this part.

**Manual checks pending**
- See the welcome notification on real Cinnamon: with the `.deb`, or by temporarily moving `~/.config/cinnaclip/config.toml`.

### 2026-12-17 — 1.6 Prolonged use (partial)
**Done**
- `scripts/soak-test.sh` / `make soak` (Xvfb): 30 rounds of 20 texts + 2 new images, with open, search and close, right-click menu, emoji and characters. It measures the RAM and checks `images/` against the DB.
  - **Own RAM (anonymous):** 28 → 35 MB while the history fills up (rows and thumbnails). From round 14 (300 items, the limit) it stays stable: +0.4 MB between rounds 15 and 30. ~~The right-click menu doesn't leak memory~~: **false**, the menu never actually opened (see Phase 5). With the menu fixed there was a leak of ~120 KB per opening, now corrected.
  - **`images/`:** deleting the oldest items also removes their PNGs, which stay at 28. 0 orphan PNGs and 0 rows without a PNG in the 30 rounds.
  - The RSS in Xvfb reaches 124 MB because it counts shared libraries and fonts in full, since there are hardly any other processes. It isn't used as a criterion.
- Memory measure clarified: in the real session the installed CinnaClip has an RSS of 57 MB, but its real cost (PSS) is ≈ 20 MB and its own memory 13 MB. The rest is GTK, librsvg and fonts, shared with the desktop. The "< 80 MB" criterion of NF-02 is measured as PSS.
- `scripts/mem-log.sh` / `make memlog`: logs every 5 min the RSS, PSS and own RAM of the installed CinnaClip, plus the number of items and images and the size of `images/`, in `target/mem/real.csv`. Summary with `scripts/mem-log.sh --report`. It only reads `/proc` and counts rows (DB read-only).
- No changes in the app code.

**Missing to close 1.6 (Abel)**
- Leave `make memlog` running for a day of normal use and then `scripts/mem-log.sh --report`: PSS < 80 MB and no sustained growth.

**Note**
- The size of `images/` is bounded by `max_history` (300), except for pinned or tagged images, which are never deleted. With large screenshots (1–3 MB each) it can take up several hundred MB: that is expected.

### 2026-12-17 — 1.5 Dark theme ✅
**Done**
- `scripts/themes/contrast.py`: measures the WCAG contrast with the real colors of each theme (`theme_base_color`, `theme_selected_bg_color`…). It applies the CSS opacities and the tag palette, read from `src/ui/mod.rs`.
- `scripts/themes-test.sh` / `make themes` (Xvfb, `settings.ini` with the theme and the Mint-Y-Sand icons): measures the contrast and leaves screenshots of the 3 tabs per theme, plus `target/themes/summary.png`. Tested Mint-Y, Mint-Y-Dark, **Mint-Y-Dark-Aqua (Abel's)**, Mint-X, Mint-L-Dark, Mint-L-Darker and Adwaita-dark: **7/7 AA**.
- Problems found and fixed:
  - **Tags:** with a single color per tag, red, purple and brown failed in dark themes (≈2.3–2.9:1), and orange, yellow, green and gray in light ones (down to 1.37:1). Now `TAG_COLORS` has one variant for light backgrounds and another for dark backgrounds, both ≥ 3:1. `ui/theme.rs` chooses by the luminance of `theme_base_color` and generates the `.tag-N` CSS. The tag menu uses the same color. If `gtk-theme-name` or `gtk-application-prefer-dark-theme` changes, it is applied again (ADR-015).
  - **Selected row:** the subtitle (opacity 0.75) and the number (0.55) dropped to 1.6–2.4:1 on the accent color. Now they have opacity 1, like the theme's text.
  - **Code icon:** `text-x-script-symbolic` exists neither in Mint-Y nor in Adwaita, and GTK fell back to a color icon. Now it uses `utilities-terminal-symbolic`, with `text-x-generic-symbolic` as fallback.
- Tests: `theme::tests` checks the 9 tags against the real backgrounds of the light and dark themes, dark theme detection and the generated CSS.

**Limit (of the theme, not of CinnaClip)**
- The text of the selected row (white on the accent) gives 2.2–3.05:1 in the Mint themes. The theme defines it and it is the same in all Mint apps; CinnaClip doesn't change it (ADR-015).

**Manual checks pending**
- Switch themes in System Settings → Themes with CinnaClip open: the tag strips must move to the light or dark palette without restarting. In Xvfb there is no `xsettings` to test it.

### 2026-12-17 — 1.4 Multi-monitor and HiDPI ✅
**Done**
- The window position moves to a pure function, `ui::place`, with tests that use Abel's real layout: 1366×768+0+259, 1920×1080+1366+81 and 1920×1080+3286+0. It is tested that the window never leaves the monitor, not even from the 4 corners of each one.
- `ui::nearest_rect`: if the pointer falls in a gap between monitors, the nearest monitor is chosen. Before, `gdk::Display::monitor_at_point` returned any of them; with xdotool it was seen opening on the monitor at the opposite end. With a physical mouse it doesn't happen, because Muffin doesn't leave the pointer in the gaps.
- `scripts/screens-test.sh` / `make screens`: in the real session, with the dev instance, it takes the pointer to the center and the 4 corners of each monitor, plus the gaps. At each point it opens CinnaClip and checks that the window is whole on the pointer's monitor. At the end it returns the pointer to its place, without clicks or keys. Result: **18/18**, always above the panel (it respects the work area).
- HiDPI: the image thumbnails came out blurry at scale 2, because they were 96×48 px stretched. Now they are loaded at 96N×48N px and drawn as a cairo surface with scale N (`GdkPixbufExt::create_surface`); the cache is keyed by (id, scale).
- `scripts/hidpi-test.sh` (inside `make e2e` and the CI): Xvfb with `GDK_SCALE=2`. It checks the physical size of the window and leaves screenshots in `target/hidpi/`. The window asks for 447 logical px of width (the header doesn't fit in 440), so GTK widens it a little; nothing is cut off.

**Limitations**
- Xvfb can't simulate several monitors: it ignores `xrandr --setmonitor` and with Xinerama only one appears. That is why the multi-monitor test runs in the real session.
- There is no real HiDPI monitor; the 2× scale was only tested in Xvfb.
- The installed CinnaClip doesn't have these fixes until it is reinstalled (`./install.sh`).

### 2026-12-17 — Clipboard shortcut: Super+V
- Requested by Abel: the clipboard moves from Super+Shift+V to **Super+V** (like Win+V on Windows). Beforehand it was checked that Super+V wasn't assigned in Cinnamon (`gsettings list-recursively`) nor in the custom shortcuts.
- Changed in `packaging/shortcuts.py`, `install.sh`, README, ARCHITECTURE and REQUIREMENTS. Emoji, characters and incognito stay the same.
- Anyone who already has CinnaClip installed must register the shortcuts again: `cinnaclip --setup-shortcuts` (or `./install.sh`).

### 2026-12-17 — 1.3 Real capture ✅
**Done**
- `scripts/capture-test.sh` / `make capture` (isolated Xvfb, temporary profiles, no network): copies from real apps and looks at what CinnaClip saved in the test DB. Result 4/4, stable in 2 runs:
  - gnome-screenshot `-c` → 1280×800 image. gnome-screenshot exits as soon as it copies and leaves the image to the clipboard manager (`SAVE_TARGETS`); without one the image is lost before CinnaClip reads it. In Cinnamon that manager is `csd-clipboard` (in your session it owns `CLIPBOARD_MANAGER`), so the test starts it too.
  - Firefox, right click → Copy Image → 200×120 image. Firefox offers `text/html` + `image/*` without `text/plain`, so it is saved as an image (correct).
  - Nemo, 2 files (one with a space and ñ) + Ctrl+C → one item of type file with the 2 URIs.
  - OnlyOffice (instead of LibreOffice), bold text → text.
- Password managers in `make e2e` (now 12 checks): `scripts/e2e/copy-secret.py` copies like KeePassXC (with `x-kde-passwordManagerHint`) and it isn't saved; the control without the hint is saved. Needs `python3-gi` (added to `make setup` and to the CI).
- No changes in the app code.

**Manual tests (Abel, real Cinnamon)**
- ~~**Flameshot**~~ ✓ by hand (2026-12-17, real Cinnamon, Flameshot 12.1): the copied screenshot (Qt targets: `application/x-qt-image`, `image/png`…) was saved as an image, and when chosen in CinnaClip it pasted fine. It wasn't automated: Flameshot is single-instance per user and the test's command could reach the session's Flameshot.
- ~~**Real KeePassXC**~~ ✓ by hand (KeePassXC 2.8.0, Flatpak): the copy carries `x-kde-passwordManagerHint` and CinnaClip didn't save it; when the time runs out, KeePassXC empties the clipboard (`targets = []`) and nothing happens.
- LibreOffice isn't installed; formatted text was covered with OnlyOffice.

**New known problems**
- Without a clipboard manager (other desktops), what is copied by apps that exit right away (gnome-screenshot) doesn't reach the history. It doesn't happen in Cinnamon. Related to ADR-009 / task 6.1: CinnaClip could act as `CLIPBOARD_MANAGER` if needed outside Cinnamon.

### 2026-12-17 — 1.2 Real pasting (partial)
**Done**
- `scripts/paste-test.sh` / `make paste`: in Xvfb + Openbox with its own bus, it opens the real installed apps with temporary HOME and profiles and no network (proxy to 127.0.0.1:9), copies a text with ñ, accents and emoji (or an image, or a file), chooses it in CinnaClip with Enter and reads the real result: saved file (xed, VS Code), page title (Firefox, Chrome), bytes received (gnome-terminal) or copied file (Nemo).
- Result: **8/8**, stable in 2 runs in a row. Then OnlyOffice was added (Flatpak, `--unshare=network`; read with Ctrl+A/Ctrl+C inside the virtual X): text and image ✓. The script only closes the OnlyOffice instance it opened, never yours. There was no need to change `paste_delay_ms` (120 ms) or `terminal_classes`. Table below.
- It doesn't run in CI (it needs those apps installed).

**Missing to close 1.2**
- LibreOffice Writer and Tilix: they aren't installed on this machine (OnlyOffice covers the word processor case). `paste-test.sh` has no test for them yet.
- By hand on real Cinnamon (Abel): paste with Super+V → Enter in Firefox, LibreOffice, a terminal and VS Code (editor and integrated terminal). It is the only thing the virtual X doesn't cover: that Muffin returns the focus to the app before the 120 ms.

### 2026-12-17 — 1.1 Focus with Muffin (partial)
**Done**
- `scripts/focus-test.sh` / `make focus`: in the real session, with the dev instance, it activates each open app, opens CinnaClip and checks the active window (`_NET_ACTIVE_WINDOW`), the keyboard focus and that it doesn't have `_NET_WM_STATE_DEMANDS_ATTENTION` (the "is ready" notification). It doesn't send keys.
- Result: **60/60 with focus** (20 × Nemo, gnome-terminal, xed). Negative control: when another window is activated, CinnaClip hides and the detector sees it (it also confirms `hide_on_focus_out` in Muffin).
- No code change was needed: ADR-007 (`present_with_time` + `_NET_ACTIVE_WINDOW` with pager source) works in Muffin.

**Missing to close 1.1 (by hand, Abel)**
- Try with the **real shortcuts** (Super+V, Super+Ctrl+V, Super+Ctrl+C) from Firefox, LibreOffice, Nemo and a terminal: ~20 times, that you can type in the search box immediately and "CinnaClip is ready" doesn't appear. The installed CinnaClip (0.1.0) has the same focus code, so it works without reinstalling.
- `make focus` with Firefox and LibreOffice open (here they weren't).

### 2026-12-17 — Step 0: rebuild the development kit
The initial commit (`0864da9`) mixed code from **before** the kit with docs from **after** it: it didn't compile
(`src/ui.rs` and `src/ui/mod.rs` at the same time), it had no `Makefile`, CI, tests, dev instance, `debug!` or migrations,
and it included a binary in `bin/`. Everything this file said about the initial session regarding those pieces was false.

**Done**
- Deleted `src/ui.rs` (old copy from before splitting `ui/`). `bin/` out of the repo and in `.gitignore`; `install.sh` now always builds.
- 2 clippy errors (`collapsible_if`) in `chars.rs` and `db.rs`.
- Dev instance (ADR-010): in debug `APP_ID = io.github.abelrgr.CinnaClip.Devel` and `cinnaclip-dev` folders (`DIR_NAME` in `main.rs`).
- Macro `crate::debug!` + `debug_enabled()`; logs at startup, commands, capture and pasting.
- Versioned migrations (`MIGRATIONS` + `PRAGMA user_version`) and `Db::open_at`. Migration 1 is the 0.1.0 schema with `IF NOT EXISTS`, so existing DBs are migrated without loss (test `migrates_db_from_0_1_0`).
- 26 unit tests: clip (6), db (10), emoji (5), chars (3), config (3).
- `convert_color` didn't convert `#rgba` / `#rrggbbaa` (GTK3 doesn't understand them) even though `is_color` accepts them: now it does.
- `Makefile` (setup, check, e2e, dev, open-*, install, deb, emoji-data), `[package.metadata.deb]` in `Cargo.toml`, CI in `.github/workflows/ci.yml`, commands in `.claude/commands/`.
- **e2e:** it failed 5/10 because the history ended up empty. It wasn't the capture: on the test bus
  (`dbus-run-session`) GTK activates `xdg-desktop-portal`, which waits 25 s for `org.freedesktop.secrets`, and the script copied
  after 1.5 s, before the instance had started. Now the e2e uses a bus without service activation
  (`scripts/e2e/session-bus.conf`, ADR-013) and waits for the DB to exist: startup in ~100 ms, 10/10 stable.

**Not verified**
- The GitHub CI hasn't been run (there is no remote configured).
- `make deb` (`cargo-deb` missing) and `install.sh` (touches the real session; it wasn't run).
- The performance figures in ARCHITECTURE/README (~35 ms, ~45 MB) come from the previous session; they weren't measured again.

**New known problems**
- In a real session the portal is already running, so there should be no delay; if CinnaClip takes long to respond
  at login, suspect the same portal activation (review in 1.1).
- The CinnaClip installed on this machine (`~/.local/bin/cinnaclip`) is the old 0.1.0 and uses the same ID as the new release.

### 2026-12-17 — Initial session (MVP + development kit)
**Done**
- Complete MVP (Phase 0): clipboard, emoji, characters, automatic pasting, incognito, D-Bus, CLI.
- User installer, Cinnamon shortcuts (`packaging/shortcuts.py`), autostart, `.deb` with cargo-deb.
- Separate dev instance, `debug!`, versioned migrations, `Db::open_at`.
- `ui.rs` split into `ui/{mod,clipboard,emoji_page,chars_page,keys}.rs`.
- ~~Unit tests, Makefile, GitHub CI~~ — they weren't in the commit; they were done in Step 0 (above).
- Docs: CLAUDE.md, ARCHITECTURE, EXTENDING, REQUIREMENTS, PHASES, DECISIONS, PROMPTS.

**Verified only in Xvfb + Openbox (Ubuntu 24.04)**, not on real Cinnamon: focus, pasting, multi-monitor and dark theme are left for Phase 1.

**Known problems**
- ~~Searching "corazon" puts 💔 before ❤️~~: solved in 6.8.
- ~~Changes in `config.toml` require a restart~~: live reload since 3.2.
- ~~If the source app closes, what was copied is no longer on the clipboard~~: solved in 6.1 (ADR-019).
- ~~Symbolic icons that fall back to color~~: verified in 1.5 with Mint-Y-Sand; only the code one failed (`text-x-script-symbolic` doesn't exist in any theme), changed.

## Pasting table by app (Phase 1.2)

Automatic = `make paste` (Xvfb + Openbox, real apps with a temporary profile). By hand = on real Cinnamon (pending).

| App | Text | Image | Files | Notes |
|---|---|---|---|---|
| Firefox | ✓ auto | ✓ auto | — | textarea / contenteditable |
| Chrome | ✓ auto | ✓ auto | — | |
| LibreOffice Writer | untested | untested | — | not installed here; OnlyOffice was tested instead |
| OnlyOffice (Flatpak) | ✓ auto | ✓ auto | — | text document; the 🌮 pastes fine but the Flatpak's font draws it as a box |
| xed | ✓ auto | — | — | |
| gnome-terminal | ✓ auto | — | — | Ctrl+Shift+V (class `gnome-terminal-server`) |
| Tilix | untested | — | — | not installed; the class `tilix` is already in `terminal_classes` |
| VS Code | ✓ auto | — | — | editor; the integrated terminal (class `code`) gets Ctrl+V: try by hand |
| Nemo | — | untested | ✓ auto | pastes the file as a copy |
