# Requirements

Goal: feature parity with [Glyphous](https://github.com/supSugam/glyphous) (clipboard + emoji + character map for GNOME Shell) as a **native app for Linux Mint / Cinnamon**, fast and light.

States: ✅ done · 🟡 partial · ⬜ pending. The "Phase" column refers to `PHASES.md`.

## Clipboard

| ID | Requirement | State | Phase |
|---|---|---|---|
| CB-01 | Save text, code, links, colors, images and files | ✅ | 0 |
| CB-02 | Open next to the mouse pointer | ✅ | 0 |
| CB-03 | Open next to the text cursor (caret) | ✅ (`open_at = "caret"`, AT-SPI) | 6 |
| CB-04 | Pin items | ✅ | 0 |
| CB-05 | 9 color tags + filter by tag | ✅ | 0 |
| CB-06 | User-configurable clipboard actions | ✅ (`[[actions]]`, menu and Ctrl+Enter) | 5 |
| CB-07 | Default action per type (open link/file, convert color) | ✅ | 0 |
| CB-08 | Incognito mode (don't save) with a notice | ✅ | 0 |
| CB-09 | Search in the history | ✅ | 0 |
| CB-10 | Filter by type (Ctrl+Tab) and pinned only (Alt) | ✅ | 0 |
| CB-11 | Delete item; pinned/tagged ones require Shift | ✅ | 0 |
| CB-12 | Paste automatically into the previous app (in terminals, Ctrl+Shift+V, Shift+Insert or Ctrl+V, configurable) | ✅ | 0 |
| CB-13 | Ignore content marked as secret by password managers | ✅ | 0 |
| CB-14 | Configurable history limit (pinned/tagged items don't count) | ✅ | 0 |
| CB-15 | Clear history (everything / keep pinned and tagged) | ✅ | 0 |
| CB-16 | Keep the content when the source app closes | ✅ (`keep_clipboard`) | 6 |
| CB-17 | Paste as plain text | ✅ (Shift+Enter) | 6 |
| CB-18 | Copy sounds (optional) | ✅ (`sounds`) | 6 |
| CB-19 | Don't save what is copied from certain apps (exclusion list by WM_CLASS) | ✅ | 3 |

## Emoji

| ID | Requirement | State | Phase |
|---|---|---|---|
| EM-01 | The whole Unicode set by category | ✅ | 0 |
| EM-02 | Search (Spanish and English, accent-insensitive, shortcodes) | ✅ | 0 |
| EM-03 | Persistent skin tone | ✅ | 0 |
| EM-04 | Recent | ✅ | 0 |
| EM-05 | Copy or insert directly | ✅ | 0 |
| EM-06 | Hide emoji that the installed font doesn't draw | ✅ | 0 (by version) |
| EM-07 | Pinned favorites | ✅ (Ctrl+S, ★) | 6 |

## Character map

| ID | Requirement | State | Phase |
|---|---|---|---|
| CH-01 | Browse by category (Unicode blocks) | ✅ | 0 |
| CH-02 | Search by name or code | ✅ | 0 |
| CH-03 | Recent | ✅ | 0 |
| CH-04 | Copy the character or its code | ✅ | 0 |

## Integration and control

| ID | Requirement | State | Phase |
|---|---|---|---|
| IN-01 | Global shortcuts Super+V, Super+Ctrl+V, Super+Ctrl+C, Super+Ctrl+Shift+V | ✅ | 0 |
| IN-02 | Editable shortcuts | ✅ (in Cinnamon's System Settings) | 0 |
| IN-03 | Global shortcuts editable from the app | ✅ (Preferences → Shortcuts) | 3 |
| IN-04 | D-Bus interface: Toggle, Show, Hide, ClearHistory(b) | ✅ (`org.gtk.Actions`) | 0 |
| IN-05 | Panel indicator | ✅ (StatusNotifierItem; `show_tray_icon`) | 4 |
| IN-06 | Preferences window | ✅ (`cinnaclip --preferences`) | 3 |
| IN-07 | Autostart | ✅ | 0 |
| IN-08 | Per-user installation without root | ✅ | 0 |
| IN-09 | .deb package | ✅ | 0 |
| IN-10 | Shortcut registration without Python (native) | ✅ | 2 |
| IN-11 | Configuration reload without restarting | ✅ | 3 |

## Non-functional

| ID | Requirement | State |
|---|---|---|
| NF-01 | Open the window in < 100 ms | ✅ ~35 ms |
| NF-02 | RAM < 80 MB (PSS: real cost, without counting shared libraries in full) | ✅ ~20 MB PSS in a real session; 35 MB of own RAM with the history full (`make soak`) |
| NF-03 | Uses the system theme (Mint-Y/X, light/dark) | ✅ GTK3 |
| NF-04 | Interface in Spanish | ✅ |
| NF-05 | Interface in Spanish and English, configurable (own table, ADR-021) | ✅ |
| NF-06 | Wayland | ⬜ Phase 8 |
| NF-07 | Works with Latin American/Spanish keyboard layouts | ✅ (alternatives to `` ` ``) |
