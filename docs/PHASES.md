# Development phases

Rule: work on **one phase at a time**, in order, unless the user says otherwise. Each task is ticked `[x]` only when it meets its criteria and `make check` passes (and `make e2e` if it touches the UI). Active phase: see `PROGRESS.md`.

---

## Phase 0 — MVP ✅

- [x] History with 6 types, search, pinning, tags, filters, delete, clear
- [x] Emoji (es/en, tones, recent) and character map (blocks, name/code, recent)
- [x] Automatic pasting with XTest; terminals with Ctrl+Shift+V
- [x] Incognito, ignore secrets, D-Bus, CLI
- [x] User installer, Cinnamon shortcuts, autostart, .deb
- [x] Step 0 (2026-12-17): rebuild the kit that was missing from the commit — it compiles, `Makefile`, dev instance, `debug!`, migrations, 26 tests, stable e2e (10/10), CI (not run yet)

---

## Phase 1 — Validation on real Cinnamon

Goal: confirm on the real desktop what can't be tested in Xvfb, and fix what fails.

- [ ] **1.1 Focus with Muffin.** Open with each shortcut from Firefox, Nemo, a terminal and LibreOffice: the window must get the focus and the keyboard immediately (without an "is ready" notification).
  *Criterion:* 20 openings in a row, 0 focus failures. If it fails, document it in DECISIONS and try alternatives (`set_type_hint(Utility)`, `set_urgency_hint`, `gdk_window_focus`).
  *State (2026-12-17):* `make focus` → 60/60 with focus (Nemo, gnome-terminal, xed) opening from the command line. **Missing (by hand):** with the real shortcuts and from Firefox and LibreOffice.
- [ ] **1.2 Real pasting.** Paste into: Firefox, Chrome, LibreOffice Writer, gedit/xed, gnome-terminal, Tilix, VS Code, Nemo (files).
  *Criterion:* table in PROGRESS with ✓/✗ per app; `paste_delay_ms` adjusted if needed; missing terminal classes added to `terminal_classes`.
  *State (2026-12-17):* `make paste` → 10/10 (xed, gnome-terminal, VS Code, Firefox text+image, Chrome text+image, OnlyOffice text+image, Nemo files), without changing `paste_delay_ms`. **Missing:** LibreOffice and Tilix (not installed; no test in the script) and a manual pass on real Cinnamon (that the app gets the focus back in time under Muffin).
- [x] **1.3 Real capture.** Images from Firefox and screenshots (gnome-screenshot / Flameshot), files from Nemo, rich text from LibreOffice, KeePassXC (must not be saved).
  *State (2026-12-17):* `make capture` → 4/4 stable (gnome-screenshot, Firefox "Copy Image", Nemo with 2 files, OnlyOffice with formatting instead of LibreOffice). Secrets: `make e2e` simulates KeePassXC's hint (with a control). Flameshot and KeePassXC ✓ by hand on real Cinnamon. LibreOffice is not installed: formatted text was tested with OnlyOffice.
- [x] **1.4 Multi-monitor and HiDPI.** The window appears on the pointer's monitor and isn't cut off; with 2× scaling the thumbnails and the grid look right.
  *State (2026-12-17):* `make screens` in the real session (3 misaligned monitors) → 18/18 whole on the pointer's monitor, corners included. 2× scale in Xvfb (`make e2e`): window at double size and sharp thumbnails after the fix; grids fine. There is no real HiDPI monitor to test with.
- [x] **1.5 Dark theme.** Mint-Y-Dark and Mint-X: correct contrast of rows, tags and status bar (adjust `CSS` in `ui/mod.rs`).
  *State (2026-12-17):* `make themes` → WCAG AA contrast in 7 themes (Mint-Y, Mint-Y-Dark, Mint-Y-Dark-Aqua, Mint-X, Mint-L-Dark, Mint-L-Darker, Adwaita-dark) and screenshots reviewed. Tags with a light/dark palette depending on the theme (ADR-015). Missing by hand: switching themes with CinnaClip open.
- [ ] **1.6 Prolonged use.** 1 day of use: stable RAM (< 80 MB), no growth of `images/` beyond what is expected.
  *State (2026-12-17):* `make soak` (600 texts + 60 images, 30 rounds in Xvfb) → own RAM stable at 35 MB once the history is full, 0 orphan PNGs. **Missing:** a real day with `make memlog` (now PSS ≈ 20 MB).

---

## Phase 2 — First run and native shortcuts ✅ (2026-12-17; still to see the welcome notification on real Cinnamon)

- [x] **2.1 `cinnaclip --setup-shortcuts` in Rust** with `gio::Settings` (first check with `SettingsSchemaSource::default().lookup("org.cinnamon.desktop.keybindings", true)`, because `Settings::new` aborts if the schema doesn't exist). Replaces `shortcuts.py` in install.sh and in the .deb.
  *Criterion:* same result as `shortcuts.py` (idempotent, no duplicates, `--remove-shortcuts` cleans up); e2e test with `GSETTINGS_BACKEND=keyfile`.
- [x] **2.2 Conflict detection.** Before registering, look for the binding in `org.cinnamon.desktop.keybindings.*` and in the existing custom ones; warn and don't overwrite.
- [x] **2.3 First run.** If there is no config, register shortcuts (if it is Cinnamon) and show a welcome notification with the main shortcut. That way the .deb works without manual steps.

---

## Phase 3 — Preferences ✅ (2026-12-17; shortcut capture still to be tested by hand on real Cinnamon)

- [x] **3.1 Preferences window** (a normal window, not a popover; opened from the ☰ menu and with `cinnaclip --preferences`): all the `Config` keys grouped (General, Clipboard, Emoji, Pasting, Advanced).
- [x] **3.2 Live reload:** `gio::FileMonitor` on `config.toml`; apply size, position, tone, etc. without restarting.
- [x] **3.3 Global shortcuts editable** from the preferences (key capture → rewrite the custom keybinding).
- [x] **3.4 Exclusion list:** don't save what is copied from certain apps (by `WM_CLASS` of the active window when copying).

---

## Phase 4 — Panel indicator ✅ (2026-12-17; 4.3 optional, wasn't needed)

- [x] **4.1 Tray icon** with StatusNotifierItem (crate `ksni`; Cinnamon shows it through `xapp-sn-watcher`). Menu: Clipboard, Emoji, Characters, Incognito (checkbox), Clear, Preferences, Quit. Different icon in incognito.
  *Note:* `ksni` runs in its own thread → communicate with GTK through `async_channel` + `glib::MainContext::spawn_local`.
- [x] **4.2 `show_tray_icon` option** in the config.
- [ ] **4.3 (Optional)** Native Cinnamon applet (JS, "spice") that talks over D-Bus, if the tray icon isn't convincing.

---

## Phase 5 — Custom actions ✅ (2026-12-17)

- [x] **5.1 Model in the config:**
  ```toml
  [[actions]]
  name = "Search on Google"
  kinds = ["text"]            # empty = all
  matches = ""                # optional regex
  command = ["xdg-open", "https://www.google.com/search?q={text_url}"]
  default = false
  ```
  Variables: `{text}`, `{text_url}`, `{path}`, `{uri}`. Run with `std::process::Command` passing arguments (never through a shell) to avoid injection.
- [x] **5.2 UI:** actions in the context menu; the one marked `default` replaces the default action of Ctrl+Enter.
- [x] **5.3 Example actions** included: search the web, open in editor, QR of the text, format JSON.

---

## Phase 6 — Polish ✅ (2026-12-17)

- [x] 6.1 Keep the content when the source app closes. *Done differently (ADR-019):* ownership isn't retaken on capture (it would lose rich formats); the last item is restored only when the owner disappears and nobody else recovers it.
- [x] 6.2 Paste as plain text (Shift+Enter).
- [x] 6.3 Open next to the text cursor (AT-SPI caret) with fallback to the pointer.
- [x] 6.4 Large preview (image / long text) while the space bar is held.
- [x] 6.5 Fuzzy search in the history (crate `nucleo` or similar).
- [x] 6.6 Optional sounds (`canberra-gtk-play`).
- [x] 6.7 Pinned favorite emoji.
- [x] 6.8 Improve emoji ranking (exact label/tag match before prefix: "corazon" → ❤️).

---

## Phase 7 — Distribution

- [x] 7.1 GitHub release with the .deb when a `v*` tag is created (extend CI).
  *Done (2026-12-18):* https://github.com/abelrgr/cinnaclip/releases/tag/v0.1.0
- [x] 7.2 Interface in Spanish and English, configurable (`language`). Without gettext: own table (ADR-021). English emoji names from emojibase 18.0.0.
- [x] 7.3 Own icon (SVG) in `packaging/icons/`, installed into hicolor.
- [x] 7.4 Evaluate how to reach Mint's Software Manager: "spice", Mint/Debian repositories and Flatpak. Result in ADR-033.
- [x] 7.5 Own apt repository, signed, so that updates arrive through Mint's Update Manager (ADR-034). *Done (2026-12-18):* https://abelrgr.github.io/cinnaclip/, with 0.1.1.
- [x] 7.6 Prepare the app for Flathub: works on other X11 desktops and inside Flatpak (ADR-035).
- [ ] 7.7 **Abel, without AI:** MetaInfo, manifest and submission to Flathub, when the app has some history (`docs/FLATHUB.md`).

---

## Phase 8 — Wayland (research)

- [ ] 8.1 Evaluate the state of Cinnamon Wayland (clipboard protocols `ext-data-control`, global shortcuts through the portal, positioning) and decide the scope.
