# Decisions (ADR)

Format: context → decision → consequences. To change a decision, add a new one that replaces it (don't rewrite the old one; at most, add a dated note pointing to the new one).

---

### ADR-001 · Rust
**Context:** something fast was requested, "in Rust or similar". **Decision:** Rust 2024. **Consequences:** single binary without a runtime, ~35 ms to open, ~45 MB RAM.

### ADR-002 · GTK3 (gtk-rs 0.18) instead of GTK4, egui or iced
**Context:** the window must open next to the pointer, stay on top, stay out of the taskbar, use the Mint theme and draw color emoji.
**Decision:** GTK3. GTK4 removed `move`/`keep_above`/`skip_taskbar` on X11; egui/iced don't draw color emoji well (COLR/CBDT) nor use the system theme. Cinnamon and its apps are GTK3.
**Consequences:** `gtk 0.18` is unmaintained upstream ("unmaintained" advisory), but GTK3 will stay in Mint for years. Reassess if Mint moves to GTK4/libadwaita.

### ADR-003 · Resident process + GApplication
**Context:** opening must be instant and the clipboard has to be watched at all times.
**Decision:** a resident process (autostart) with the window already built; the shortcut invocations are remote instances that forward the command line over D-Bus.
**Consequences:** D-Bus for free (`org.gtk.Actions`). Requires separating the dev instance (ADR-010).

### ADR-004 · Global shortcuts as Cinnamon "custom shortcuts"
**Context:** alternatives: grab keys with XGrabKey (keybinder) or delegate to the desktop.
**Decision:** register Cinnamon custom shortcuts via gsettings that run `cinnaclip --x`.
**Consequences:** the user sees and edits them in System Settings → Keyboard; no grab conflicts; depends on Cinnamon (on other desktops they are created by hand).

### ADR-005 · Embedded SQLite (rusqlite `bundled`)
No system dependency; WAL; schema versioned with `user_version` (`MIGRATIONS`).

### ADR-006 · Pasting with XTest and pauses between events
**Context:** in tests, a burst of XTest events without pauses didn't paste in GTK; with 8 ms + flush between events it did.
**Decision:** pauses of 8 ms; Ctrl+Shift+V if the active `WM_CLASS` matches `terminal_classes`.
**Consequences:** ~50 ms extra; X11 only.

### ADR-007 · Focus with `_NET_ACTIVE_WINDOW` (source = pager)
**Context:** Muffin may block the focus of windows that appear without direct interaction.
**Decision:** `present_with_time(X server time)` + `_NET_ACTIVE_WINDOW` message with source 2.
**State:** verified in Openbox; in Muffin (Mint 22, 2026-12-17) 60/60 openings with focus and without "demanding attention" from Nemo, gnome-terminal and xed, invoking `cinnaclip --clipboard` without prior interaction (the hardest case for focus stealing prevention). Pending: with the real shortcuts (Phase 1.1).

### ADR-008 · Embedded emoji data from emojibase, filtered by version
**Decision:** `data/emoji.tsv` generated from emojibase (CLDR es + en + GitHub shortcodes), embedded with `include_str!`; `emoji_max_version` (15.1 on Mint 22) hides the ones the font doesn't draw.

### ADR-009 · Don't retake clipboard ownership on capture — **replaced by ADR-019**
**Context:** some managers copy the content and become the owner so that it survives the source app closing.
**Decision (for now):** don't do it, so as not to lose rich formats (HTML, LibreOffice). The content does persist when chosen from the history (there CinnaClip is the owner).
**Review in:** Phase 6.1 (as an option).

### ADR-010 · Separate development instance
**State:** implemented in Step 0 (it wasn't in the initial commit). Debug builds use `io.github.abelrgr.CinnaClip.Devel` and `cinnaclip-dev` folders, to develop with the installed version active.

### ADR-011 · GPL-3.0-or-later license — replaced by ADR-036
Same family as Glyphous/Copyous/Pano (their code was not copied). Change it in `Cargo.toml` and `LICENSE` if MIT/Apache is preferred.

### ADR-012 · Name "CinnaClip" — **provisional**
See recipe 10 of `EXTENDING.md` to rename it.

### ADR-013 · The e2e uses a session bus without service activation
**Context:** with a normal `dbus-run-session`, GTK activates `xdg-desktop-portal`, which waits 25 s (D-Bus timeout) for `org.freedesktop.secrets`; the instance took 25 s to start and the e2e failed because it copied too early. `GTK_USE_PORTAL=0` doesn't avoid it.
**Decision:** `scripts/e2e/session-bus.conf` (without `servicedir`) + wait for the DB to exist before copying.
**Consequences:** startup in ~100 ms and a result independent of what is installed on the machine. The e2e doesn't test portals, gvfs or notifications (they were already not shown in Xvfb).

### ADR-014 · `install.sh` always builds; no binaries in the repo
**Context:** the initial commit included `bin/cinnaclip` and the installer preferred it over the code, so it could install a binary older than the code.
**Decision:** `bin/` in `.gitignore`; `install.sh` runs `cargo build --release`. Binaries will be distributed as a `.deb` in releases (Phase 7.1).

### ADR-015 · Tag colors depend on the theme; the selection belongs to the theme
**Context:** with a single color per tag, no set of 9 recognizable colors passes 3:1 (WCAG, non-text elements) both on white backgrounds and on the dark grays of Mint-Y-Dark and Mint-L-Dark.
**Decision:** two variants per tag in `TAG_COLORS` (light and dark). Which one is used depends on the luminance of `theme_base_color` (< 0.18 = dark), and the CSS is regenerated if the theme changes. The selection and text colors belong to the theme: CinnaClip doesn't change them, it only avoids making them worse (no opacity in the selected row).
**Consequences:** the same tag changes hue slightly between light and dark themes. The contrast is verified in tests (`theme::tests`) and with `make themes`.

### ADR-016 · Preferences = editor of config.toml; the chosen shortcuts live in the config
**Context:** the preferences window, editing `config.toml` by hand and `--setup-shortcuts` (which `install.sh` runs) have to agree.
**Decision:** `config.toml` is the only source. The preferences window only writes the file and applies the change; a `gio::FileMonitor` reloads any external change, and an invalid one doesn't overwrite the configuration in use. The chosen shortcuts are saved in `[shortcuts]` (per option) and every shortcut registration (preferences, `--setup-shortcuts`, first run) uses them, so reinstalling doesn't put back the factory ones. The preferences are a normal window (not a popover): it opens by hiding the popup, so it doesn't clash with `hide_on_focus_out`.
**Consequences:** changing the format of a key requires `#[serde(alias)]` (see EXTENDING). In dev, shortcuts are not edited against the real session.

### ADR-017 · Panel icon with ksni (zbus on async-io) and commands through a channel
**Context:** Cinnamon shows StatusNotifierItem icons with `xapp-sn-watcher`. `ksni` 0.3 implements SNI and dbusmenu on zbus, but brings tokio by default.
**Decision:** `ksni` with `default-features = false` and `async-io` + `blocking` (no tokio). The service runs in its own thread and sends the commands (`Cmd`) through `async_channel`; a `spawn_local` on the GTK thread handles them. The state shown by the icon (incognito) is pushed with `Handle::update`.
**Consequences:** 54 more crates (zbus and async-io), but without a second runtime. The binary without symbols goes from 4.1 to 7.4 MB; with the `dist` profile (full LTO, the one `install.sh` and the `.deb` use) it is 6.0 MB. The icon adds about 0.1 MB of own RAM and 2 threads. If another desktop has no watcher, there is no icon and nothing else happens. The native Cinnamon applet (4.3) is ruled out as long as SNI works.

### ADR-018 · Actions: gio::Subprocess with argv, never a shell; `stdin` and `output`
**Context:** Phase 5 asked to run with `std::process::Command` passing arguments, to avoid injection. The example actions (format JSON, QR) also need to send the text and collect the output.
**Decision:** `gio::Subprocess::newv` (also direct argv, no shell) to wait for the output in the GTK loop without threads (`communicate_future`). Each variable is replaced inside its argument and never creates new arguments. Two extra keys: `stdin` (the content through standard input, also so that a text starting with `-` isn't read as an option) and `output` (`copy`, `paste`, `image`).
**Consequences:** whoever writes an action with `{text}` as a bare argument has to know that the program could read it as an option; the example ones use stdin or encoded URLs. The help in Preferences → Actions explains it.

### ADR-019 · Keep what was copied when the app closes: restore only if the owner disappears (replaces ADR-009)
**Context:** on X11 what is copied lives in the source app; if it closes, it is lost. Retaking ownership of everything copied would keep it, but would wipe the rich formats (HTML, LibreOffice) while the app is still open.
**Decision:** act only when the owner disappears (`owner-change` with reason DESTROY or CLOSE). Wait 300 ms: if the clipboard is still empty, the last history item is put on it. If Cinnamon's manager (csd-clipboard) recovered it with all its formats, it isn't touched. Never in incognito. Option `keep_clipboard`, on by default.
**Consequences:** rich formats are lost only when they were already lost anyway (the app closed without handing them over). If an app empties the clipboard on purpose without closing (KeePassXC when the time runs out), the reason is NEW_OWNER and nothing is restored.

### ADR-020 · Text cursor through AT-SPI: only the active app and Cache.GetItems
**Context:** opening next to the text cursor (6.3) requires accessibility (AT-SPI). Walking the tree node by node cost ~100 ms in xed, asking every app is slow (Cinnamon takes >1 s) and `Collection.GetMatches` returns empty in GTK3/at-spi2-atk.
**Decision:** the PID of the active window (`_NET_WM_PID`) tells which app to ask. The AT-SPI bus says which connection has that PID, without asking the apps. With `Cache.GetItems` (the whole tree in one call) the FOCUSED control with Text is found. If there is no Cache, only that app is walked. There is a budget of 150 ms and, if something fails, the pointer is used.
**Consequences:** 10–13 ms in xed. In Firefox and Chrome it only works with system accessibility turned on (`toolkit-accessibility`); otherwise the pointer is used. With HiDPI scaling the AT-SPI coordinates may come in physical pixels: untested.

### ADR-021 · Language: own Spanish→English table instead of gettext; applied on restart
**Context:** the interface was requested in English and Spanish, selectable in the preferences. The plan (7.2) said gettext, which needs .mo files installed in different paths for dev, `install.sh` and the `.deb`, and which chooses the language from the environment, not from the configuration.
**Decision:** the strings stay in Spanish in the code, inside `tr("…")` or `trf!("… {} …")`; `src/i18n.rs` has the table to English compiled into the binary. `language = "auto" | "es" | "en"` (auto: LANGUAGE, LC_ALL, LC_MESSAGES, LANG; Spanish if it starts with "es", otherwise English). The test `all_translated` reads the code and fails if a marked string isn't in the table or if there is an extra one. Changing the language asks for a restart: `App::restart` launches a new instance with `--after-restart`, which waits for the previous one to release its D-Bus name, and closes the current one.
**Consequences:** with two languages nothing more is needed; a third one would require moving to gettext or to one table per language. The widgets are built once, hence the restart instead of translating live. The names of the example actions stay in `config.toml` in the language they were created in. The English emoji names come from a new column in `data/emoji.tsv` (optional).
**Update (2026-12-18):** the source language is now English and the table is `ES` (English → Spanish); see ADR-030.

### ADR-022 · Focus loss: decide an instant later
**Context:** the block drop-down list (GtkComboBox) opens its own window and takes the keyboard; for the popup window that is a focus loss, and it hid when the list was clicked.
**Decision:** on losing the focus, wait 120 ms and hide only if the window still has no focus, no menu is open and the block list isn't dropped down (`popup-shown`).
**Consequences:** hiding when another window is clicked takes 120 ms longer. Any other control with its own window that gets added must be included in that check.
**Note (2026-12-18):** the block list is now a popover (ADR-028); the wait stays.

### ADR-023 · Pasting in terminals: configurable combination; with Shift+Insert, the primary selection too
**Context:** not all terminals paste with Ctrl+Shift+V; some use Shift+Insert, and in xterm, urxvt or kitty Shift+Insert pastes the primary selection, not the clipboard.
**Decision:** option `terminal_paste` (`ctrl+shift+v`, `shift+insert`, `ctrl+v`) for the windows in `terminal_classes`. With `shift+insert`, right before pasting, the clipboard text is copied to the primary selection.
**Consequences:** a single combination for all the terminals in the list. With Shift+Insert the previous primary selection (the last thing selected with the mouse) is lost, and it doesn't work for images or files, which aren't text.

### ADR-024 · Own icon in hicolor, with a generic fallback
**Context:** CinnaClip used `edit-paste`, the same as any app's paste button. The panel loads icons by name in its own process, so a name that isn't installed leaves a gap.
**Decision:** own SVGs in `packaging/icons/hicolor` (color, 16 px and symbolic), installed by `install.sh` and the `.deb`. At startup it checks whether the theme has them (`ui/icons.rs`); if not, `edit-paste` and `edit-paste-symbolic` are used. In dev they are taken from the repository. In incognito the panel still uses `view-conceal-symbolic`, which is easier to tell apart than a variant of our own.
**Consequences:** the check is done once: if the icons are installed with CinnaClip open, it has to be restarted (`install.sh` already does it).

### ADR-025 · Actions editable in Preferences, with the command on one line
**Context:** actions could only be changed in `config.toml`, where the command is a list of arguments.
**Decision:** list and form inside the Actions page. The command is written on one line and `actions::parse_command` splits it into arguments (spaces, quotes and `\`). `glib::shell_parse_argv` isn't used, because it treats `#` as a comment and would silently drop part of the command. There is still no shell involved (ADR-018). `actions::validate` rejects what could never work: no name, no command, invalid expression or variables that don't exist in the checked types.
**Consequences:** `config.toml` is still the only source (ADR-016) and, if it changes with the page open, the list is updated. Comments written by hand in the file are lost on saving, as with any other option.

### ADR-026 · "Mint native" design: the colors, always from the theme
**Context:** three proposals were compared (native, with the icon's identity, and dark with two panes) and Abel chose the native one.
**Decision:** the window and the preferences use only the theme's named colors (`@theme_…`), so they follow the light or dark theme and its accent color. The search box goes at the top; below it, the tabs and the filters by type and pinned in plain sight (same state as Ctrl+Tab and Alt). The selected row is a mix of the background and the accent, not the pure accent: the subtitle and the tags read better. Tags go from a side strip to a dot with their name. The footer shows four keys; the rest are in its tooltip. In the preferences, each group is a card (`card`, `row`, `block` in `prefs.rs`) and the side list has icons.
**Consequences:** rounded corners need compositing; without it, the window is rectangular. Image thumbnails are still wide (96×48), not square as in the proposal, because they are easier to recognize. `contrast.py` reads the selection mix from the CSS: if its form changes, it has to be adjusted.

### ADR-027 · Pinned items first, but opening leaves the last copied one selected
**Context:** pinned items must go at the top and return to their place when unpinned. If opening left the first row selected, Super+V and Enter would always paste the first pinned item.
**Decision:** the order is applied when showing (`db::pinned_first`, stable), not in the query: the date isn't touched and `restore_latest` still gets the last thing copied. Without a search, opening leaves the first unpinned row selected. Pinning or unpinning keeps that item selected. When searching by letters, the match rules; with equal scores, pinned items first.
**Consequences:** Ctrl+1…0 counts positions, so it includes the pinned items.

### ADR-028 · Character blocks in a popover, not in a GtkComboBox
**Context:** with 45 rows, the GtkComboBox menu took up the full height of the screen and left a gap at the top, because it aligns the selected row with the button.
**Decision:** a button with a `gtk::Popover` and a scrolling list, inside the window. It opens at the current block and is operated with the arrows and Enter.
**Consequences:** it no longer opens its own window; the wait from ADR-022 is kept for the two popovers.

### ADR-029 · On closing, return to the source window; and never paste into another one
**Context:** when CinnaClip hides, Muffin gives the focus to the topmost window, not to the previous one. With an "always on top" one (Brave's floating video), the Ctrl+V landed there.
**Decision:** on opening, the active window is saved (`origin`). When choosing an item, with Esc or with the shortcut, `leave` gives it back the focus **before** hiding CinnaClip: asking for it afterwards is a race. Before pasting, it checks that the window is active; if it isn't within half a second and it is still open, nothing is pasted (the chosen item is already copied). `x11::activate_window` waits for the server's reply: if the connection closes earlier, the request is lost.
**Consequences:** when another window is clicked nothing is forced, the focus stays where the user put it. Openbox doesn't reproduce the problem, so `scripts/return-test.sh` uses Muffin (part of `make e2e`).

### ADR-030 · English as the project language
**Context:** the code, comments, docs and commits were in Spanish. Abel asked for all the code and documentation to be in English.
**Decision:** English is the language of the code, comments, tests, scripts, docs and commits from now on. The strings in the code are in English and `src/i18n.rs` holds the Spanish (table `ES`); the interface stays bilingual. The page names for `--preferences` are now in English (`general`, `clipboard`, `emoji`, `pasting`, `shortcuts`, `actions`, `advanced`, `about`) and the old Spanish ones still work.
**Consequences:** earlier commit messages stay in Spanish: the history is not rewritten. Replaces the source language of ADR-021; the rest of that decision still stands.

### ADR-031 · New name: CinnaClip (it was Canela)
**Context:** "Canela" was provisional. With the repository public, the name had to be settled before the first release.
**Decision:** CinnaClip (Cinnamon + clipboard): it says what it does and for which desktop, and it is almost unused on GitHub. Binary, folders and CSS classes are `cinnaclip`; the ID is `io.github.abelrgr.CinnaClip`, which matches the GitHub account. The name was also replaced in the older docs. On the first start, `src/migrate.rs` moves Canela's folders and fixes the absolute image paths in the history; `is_ours` still recognises the old shortcuts, so they are replaced; `install.sh` removes the old files.
**Consequences:** only the commits before this one and the migration mention Canela. The icon stays: a cinnamon stick suits the new name too.

### ADR-032 · Releases: a .deb built on Ubuntu 24.04, published by a tag
**Context:** Phase 7.1: people without Rust need a package.
**Decision:** pushing a tag `vX.Y.Z` runs `.github/workflows/release.yml`: it checks that the tag matches `Cargo.toml`, runs `make check`, builds the .deb, tests it in a clean container (`scripts/deb-test.sh`: install, first start, shortcuts, purge) and publishes it with its checksum. The notes come from that version's section in `CHANGELOG.md`; without one, it fails. Started by hand, it does everything except publishing.
**Consequences:** built on Ubuntu 24.04, it needs glibc 2.39: Linux Mint 22 or newer, not 21. Only amd64. There is no apt repository, so updates are downloaded by hand. A .deb can't remove each user's shortcuts when it is uninstalled: the README says how.

### ADR-033 · Reaching Mint's Software Manager: Flathub later, our own apt repository first
**Context:** Phase 7.4. The Software Manager shows the packages of the configured apt repositories and the **verified** apps from Flathub (unverified ones are hidden by default). Evaluated on 2026-12-18 with the published rules:

| Way | In the Software Manager | Obstacles |
|---|---|---|
| Flathub | Yes, once verified | Rules: no apps tied to one desktop, none that have "only existed for a very short period of time", AI-generated code must be disclosed, **the manifest can't have AI-generated or AI-assisted content, and AI tools can't open or write the submission**; acceptance is at the reviewers' discretion. Sandbox: Cinnamon's shortcut schemas aren't in the runtime (no automatic shortcuts), and actions only see the runtime's programs: access to the host's is granted only to Flatpak clients and development apps. |
| Debian → Ubuntu → Mint | Yes | Needs a sponsor and every Rust dependency packaged, and it only arrives with a later Ubuntu base. |
| Cinnamon "spices" | No, in System Settings | Only applets, desklets, extensions and themes: no compiled programs, and they can't send the user to install something from outside. |
| Own apt repository | Only for those who add it | Doesn't help new people find the app, but gives updates through Mint's Update Manager. |

**Decision:** first the apt repository, then Flathub when the app has some history and works well on other X11 desktops. CopyQ, a clipboard manager with X11 access, is on Flathub and verified, so that kind of app is accepted.
**Consequences:** for Flathub, Abel writes the manifest and opens the submission himself, without AI, and discloses that the code was written with it. The Flatpak would have fewer features than the .deb. Not verified: CinnaClip running inside Flatpak (the trial in an isolated session stopped before pasting, because the portals weren't available there).

### ADR-034 · Own apt repository on GitHub Pages, set up by the .deb
**Context:** with a loose .deb, nobody finds out about new versions (ADR-033 chose an own repository).
**Decision:** `scripts/apt-repo.sh` builds a static, signed repository with the packages of every release; `.github/workflows/apt.yml` publishes it at https://abelrgr.github.io/cinnaclip after each release. The .deb installs the source (`/etc/apt/sources.list.d/cinnaclip.list`, a conffile: if the user disables it, upgrades respect that) and the public key, valid only for this repository (`signed-by`). `scripts/apt-key.sh`, run once by Abel, creates the key: the secret part lives in the GitHub secret `APT_SIGNING_KEY` and in his backup, never in the repository.
**Consequences:** the key must not be lost or replaced: installed copies trust only that one. Whoever controls the GitHub account can publish updates to everybody, so it needs two-factor authentication. Those who installed 0.1.0 have to install 0.1.1 by hand once. Only for the .deb: those who use `install.sh` update with git. GitHub Pages ignores, without an error, a second deployment of the same commit: `apt.yml` checks that the new index is online, and rebuilding it by hand needs a new commit.

### ADR-035 · Outside Cinnamon, CinnaClip listens for its own shortcuts
**Context:** the shortcuts lived only in Cinnamon's settings: in other desktops they had to be created by hand, and inside Flatpak those settings can't be reached, not even in Cinnamon.
**Decision:** if there are no Cinnamon settings or `XDG_CURRENT_DESKTOP` is another desktop, `src/grab.rs` requests the combinations from the X server (`XGrabKey`) while the app runs. It uses the GTK main loop, without another thread. The same configuration and the same preferences page apply. In a Cinnamon session with the .deb nothing changes: they still go to its settings, where the user can see them. Inside Flatpak, also: starting with the session through the Background portal, and the panel icon without its usual D-Bus name, which the sandbox doesn't allow.
**Consequences:** these shortcuts stop working when CinnaClip is closed. If another program has a combination, X only says that it is taken, not by whom. When the keyboard changes, they are requested again only if some key moved: doing it on every notice lost key presses. Only X11, like the rest.

### ADR-036 · MIT license (replaces ADR-011)
**Context:** the GPL was a provisional choice, pending Abel's confirmation.
**Decision:** MIT, chosen by Abel, the only author. Checked before changing it: no code was copied from Glyphous, Copyous or Pano, and every dependency allows it (MIT, Apache-2.0, BSD, Unlicense, and `nucleo-matcher`, MPL-2.0, used unmodified).
**Consequences:** anyone can reuse the code, also in closed programs, if they keep the notice. Versions 0.1.0 and 0.1.1 stay under the GPL for those who received them. New dependencies can't be GPL.

### ADR-037 · Keep the formatting of copied text
**Context:** the history kept only the text: pasting from it lost bold, links and tables, something that the Windows history does keep.
**Decision:** next to the text, save the HTML that the source app offers (column `html`, migration 3) and offer both when pasting: each app takes the one it wants, as in a normal copy. Enter pastes with formatting and Shift+Enter without it. On by default (`keep_formatting`). Items are still identified by their text: copying the same text again replaces its formatting, or removes it if the new copy has none. Only HTML: it is what browsers and office suites share; RTF and each suite's own formats are left out.
**Consequences:** the database grows with the HTML; if it exceeds `max_text_bytes`, only the text is saved. What suites keep only in their own format (formulas, for example) is lost. Search and actions still work on the text.
