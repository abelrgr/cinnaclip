# CinnaClip

Clipboard manager, emoji picker and character map for **Linux Mint / Cinnamon**. It also runs on other X11 desktops, though it is less tested there.
**[abelrgr.github.io/cinnaclip](https://abelrgr.github.io/cinnaclip/)**

It does the same as [Glyphous](https://github.com/supSugam/glyphous) (which is a GNOME Shell extension and doesn't work on Cinnamon), but as a native app in **Rust + GTK3**: a single ~6 MB binary, ~20 MB of real RAM (PSS) and about 35 ms to open.

> CinnaClip = Cinnamon + clipboard. It was called Canela until December 2026; the installer keeps the history and settings from that version.

![screenshots](screenshots.png)

## Coming from Windows?

CinnaClip is the Win+V of Linux Mint: the same keys open the clipboard history, the emoji and the symbols. Where each one wins:

| | CinnaClip | Windows 11 (Win+V) |
|---|---|---|
| Items it keeps | ✓ **300, or up to 5,000** | 25 |
| After a restart | ✓ **Everything is still there** | Only what you pinned |
| Finding an old copy | ✓ **Search it, or filter by type** | Scroll: there is no search |
| Copied files | ✓ **Stay in the history** | Not kept: only text, HTML and images |
| Keeping things tidy | ✓ **Pins and nine color tags** | Pins |
| Beyond pasting | ✓ **Open it, convert it, or run your own programs** | Paste it as plain text |
| Special characters | ✓ **44 Unicode blocks, by name or code** | A panel of symbols |
| Passwords | ✓ **Skips what password managers mark as secret** | ✓ **Skips it too** |
| Text formatting | ✓ **Keeps it, or pastes plain text** | ✓ **Keeps it, or pastes plain text** |
| Your other devices | No: it stays on this computer | ✓ **Syncs text with your account** |
| GIFs and kaomoji | No | ✓ **Yes** |
| Getting it | Install a package | ✓ **Already there, turn it on once** |

Limits and formats of Windows 11 from [Microsoft's support pages](https://support.microsoft.com/en-us/windows/using-the-clipboard-30375039-ce71-9fe4-5b30-21b7aab6b13f), December 2026. CinnaClip is not related to Microsoft.

## Installation

**Package (Linux Mint 22 or newer):** download the `.deb` from [Releases](https://github.com/abelrgr/cinnaclip/releases/latest), open it, and start CinnaClip from the menu. Or, in a terminal:

```bash
sudo apt install ./cinnaclip_*_amd64.deb
```

The package adds its signed [apt repository](https://abelrgr.github.io/cinnaclip/) (`/etc/apt/sources.list.d/cinnaclip.list`), so new versions arrive through the Update Manager.

To remove it: `sudo apt purge cinnaclip` (the shortcuts first, with `cinnaclip --remove-shortcuts`).

**From source:**

```bash
git clone https://github.com/abelrgr/cinnaclip.git
cd cinnaclip
./install.sh            # builds the release version and installs it for your user
```

The installer (no root, everything in your user account):
- installs `build-essential pkg-config libgtk-3-dev` if missing (asks for sudo) and builds with `cargo build --profile dist`
- copies the binary to `~/.local/bin/cinnaclip`
- creates the menu entry and the autostart at login
- registers the shortcuts in Cinnamon (System Settings → Keyboard → Shortcuts → Custom Shortcuts). If another shortcut already uses a combination, it doesn't overwrite it: it tells you so you can choose another one. In other desktops, CinnaClip listens for them by itself while it is running
- leaves it running in the background

To build by hand: `sudo apt install build-essential pkg-config libgtk-3-dev` + [Rust](https://rustup.rs), then `cargo build --release`.

Uninstall: `./uninstall.sh` (or `./uninstall.sh --purge` to delete the history too).

## Features

**Clipboard**
- Saves text, code, links, colors, images and files (the ones copied from Nemo).
- Opens next to the mouse pointer, centered or **next to the text cursor** of the app you are typing in (`open_at = "caret"`, in apps that expose accessibility).
- Search by letters ("glphus" finds "glyphous") or by words, chosen in Preferences → Clipboard; case and accents don't matter. Large preview while holding Space.
- If you close the app you copied from, what you copied can still be pasted.
- Optional sound when copying.
- Pin items (they stay at the top; Enter on opening still pastes the last thing copied), 9 color tags, filter by type and pinned only with one click (or Ctrl+Tab and Alt), and by tag (Ctrl+T).
- Default action: open link, open file or convert color hex ↔ rgb.
- Incognito mode: what you copy isn't saved.
- Pastes automatically into the previous window (Ctrl+V; in terminals, the combination you choose: Ctrl+Shift+V, Shift+Insert or Ctrl+V).
- Ignores what password managers mark as secret.

**Emoji**: the whole Unicode set with names and search **in Spanish and English** (also without accents: "corazon" → ❤️; the ones you use most move up), skin tone, recent ones and **favorites** (Ctrl+S). Right click on an emoji: paste it in another skin tone just this once, copy it without pasting, remove it from the recent ones, or paste its name or code.

**Characters**: Unicode blocks, search by name (`arrow`, `euro`) or code (`U+2192`, `0x20AC`), copy the character or its code, and **favorites** (Ctrl+S or right click). The **last 5 used** are always at hand in a row at the top (click or Ctrl+1…5); the full list of recent ones is under "Recent".

**Language**: English or Spanish (`language = "auto"` follows the system language). Change it in Preferences → General; it applies when CinnaClip restarts ("Restart CinnaClip" button or `cinnaclip --restart`).

## Panel icon

CinnaClip puts its icon in the Cinnamon panel: a **click** opens the history; the **menu** has Emoji, Characters, Incognito mode (the icon changes while it is on), Clear history, Preferences and Quit. Turn it off in Preferences → General → Panel icon.

## Shortcuts

| Global (Cinnamon) | |
|---|---|
| Super+V | Clipboard |
| Super+Ctrl+V | Emoji |
| Super+Ctrl+C | Character map |
| Super+Ctrl+Shift+V | Incognito mode |

| Inside the window | |
|---|---|
| Enter | Copy (and paste) |
| Shift+Enter | Paste as plain text, without formatting (files and images: their path) |
| Space (hold) | Large preview (image or full text) |
| Ctrl+Enter | Default action · in characters: copy the U+XXXX code |
| ↑ ↓ PgUp PgDn | Move |
| Ctrl+1 … Ctrl+0 | Jump to item 1–10 |
| Ctrl+S | Pin / unpin · in emoji and characters: favorite (★) |
| Ctrl+` (or Ctrl+º / Ctrl+\\) | Change tag (with Shift, backwards) |
| Ctrl+T | Filter by tag |
| Ctrl+Tab / Ctrl+Shift+Tab | Filter by type |
| Alt (alone) | Show pinned only |
| Del | Delete (Shift+Del for pinned/tagged items) |
| Alt+1/2/3 · Ctrl+PgUp/PgDn | Switch tab |
| Esc | Clear search / close |
| Right click · Menu · Shift+F10 | Item menu: your actions and preview; in emoji and characters, favorites, skin tone, remove from recent, paste the name or code |

## Custom actions

Each item's menu (right click) shows actions that you can create, change, reorder and delete in **Preferences → Actions**. The ones you mark for Ctrl+Enter replace the default action. They can also be edited by hand in `config.toml`. Included as examples: search the web, open in the text editor, format JSON and QR code (the last one needs `sudo apt install qrencode`).

```toml
[[actions]]
name = "Search the web"
kinds = ["text", "code"]       # empty = all (text, code, link, color, image, file)
matches = ""                   # optional regular expression
command = ["xdg-open", "https://www.google.com/search?q={text_url}"]
default = false
stdin = false                  # true: the content goes through standard input
output = ""                    # "copy", "paste" or "image" to use what the program prints
```

Variables: `{text}`, `{text_url}` (encoded for URLs), `{path}` and `{uri}` (files and images; `{uri}` also links) and `{file}` (a temporary file with the text). The command runs **without a shell**: each element of `command` is one argument, so copied content is never interpreted as code. In Preferences the command is written on one line, with quotes around arguments that contain spaces, and you are told if the program is missing.

## Command line and D-Bus

```
cinnaclip                 starts in the background
cinnaclip --clipboard     opens/closes the clipboard   (-c)
cinnaclip --emoji         opens/closes emoji           (-e)
cinnaclip --chars         opens/closes characters      (-u)
cinnaclip --incognito     toggles incognito            (-i)
cinnaclip --clear         clears (keeps pinned/tagged items)
cinnaclip --clear-all     deletes everything
cinnaclip --preferences   opens the preferences (optional: general, clipboard, emoji, pasting, shortcuts, actions, advanced, about)
cinnaclip --config        opens the configuration
cinnaclip --restart       restarts CinnaClip (e.g. to apply the language)
cinnaclip --quit
cinnaclip --setup-shortcuts     registers the global shortcuts in Cinnamon (doesn't overwrite existing ones)
cinnaclip --remove-shortcuts    removes CinnaClip's shortcuts
```

The first time it starts (without `~/.config/cinnaclip/config.toml`), CinnaClip registers the shortcuts by itself and shows a welcome notification: with the `.deb` no manual step is needed.

The same actions are on D-Bus (`io.github.abelrgr.CinnaClip`, interface `org.gtk.Actions`): `toggle(s)`, `hide`, `incognito`, `clear-history(b)`, `preferences`, `quit`. Example:

```bash
gdbus call --session --dest io.github.abelrgr.CinnaClip --object-path /io/github/abelrgr/CinnaClip \
  --method org.gtk.Actions.Activate 'toggle' '[<"emoji">]' '{}'
```

## Configuration

☰ menu → **Preferences…** (or `cinnaclip --preferences`): General (includes the **language** and whether the tabs show their name or just the icon), Clipboard, Emoji, Pasting, **Shortcuts** (change the global shortcuts: click the shortcut and press the new combination), Actions (create, change, reorder and delete them), Advanced and **About** (version, license and author; also in the ☰ menu). Everything applies right away, except the language (on restart).

Everything lives in `~/.config/cinnaclip/config.toml` (created automatically): history size, automatic pasting and its delay, position (`pointer`/`center`/`caret`), window size, hiding when focus is lost, skin tone, highest emoji version (depending on the installed font), saving images, `language` (`auto`, `es`, `en`), `show_tab_labels` (tab names), `search_mode` (`fuzzy` by letters or `words` by words), the list of terminals and how to paste in them (`terminal_paste`: `ctrl+shift+v`, `shift+insert` or `ctrl+v`; with Shift+Insert the primary selection is filled too), the **excluded apps** (`excluded_apps`: what you copy from them isn't saved, by window class; look them up with `xprop WM_CLASS`) and the chosen shortcuts (`[shortcuts]`). If you edit it by hand, CinnaClip reloads it by itself; if it ends up with an error, the previous configuration is kept.

Data: `~/.local/share/cinnaclip/` (`history.db` in SQLite and `images/`).

## Development

```bash
make setup    # dependencies (once)
make check    # fmt + clippy + tests
make e2e      # end-to-end test in Xvfb (doesn't touch your session)
make focus    # checks in your session that the window gets the focus (dev instance, doesn't type)
make paste    # pastes into the real installed apps (Firefox, Chrome, VS Code…) inside a virtual X
make screens  # in your session: the window opens whole on the pointer's monitor (dev instance)
make themes   # contrast and screenshots with every installed Mint theme (light and dark)
make soak     # accelerated heavy use: RAM doesn't grow and no orphan images are left
make memlog   # logs the RAM of your CinnaClip during the day (summary: scripts/mem-log.sh --report)
make capture  # checks what CinnaClip saves when copying from real apps, inside a virtual X
make dev      # development instance with logs; in another terminal: make open-clip
```

Debug builds use another ID (`io.github.abelrgr.CinnaClip.Devel`) and other folders (`~/.config/cinnaclip-dev`, `~/.local/share/cinnaclip-dev`), so they don't clash with the installed CinnaClip. `CINNACLIP_DEBUG=1` turns on the logs in the release version. Guide for agents: `CLAUDE.md` and `docs/`.

## Code structure

```
src/main.rs     startup, single instance (GApplication), CLI and D-Bus actions
src/ui/         popup window: mod.rs (App, window), clipboard.rs, emoji_page.rs, chars_page.rs, keys.rs
src/clip.rs     watches the clipboard and classifies the content
src/db.rs       SQLite: history and recent items
src/emoji.rs    emoji data and search (data/emoji.tsv, generated with tools/gen_emoji.py)
src/chars.rs    Unicode blocks and search by name/code
src/x11.rs      pasting with XTest, class of the active window, focus
src/i18n.rs     interface language (English/Spanish): tr("…") and the Spanish table
packaging/      .desktop templates and icons (icons/hicolor)
```

Decisions: GTK3 because it is Cinnamon's toolkit (it picks up the Mint-Y/Mint-X theme and allows positioning the window on X11, which GTK4 no longer does); a resident process so that opening is instant; `cinnaclip --x` calls are forwarded to that process over D-Bus.

## Still missing compared to Glyphous

- Native Wayland (Cinnamon on Wayland is still experimental; today it works through XWayland with limitations).

## Renaming the app

Change `APP_ID`, `APP_NAME` and `BIN` in `src/main.rs`, `name` in `Cargo.toml`, `APP_ID`/paths in `install.sh` and `uninstall.sh`, and the titles of `SHORTCUTS` in `src/shortcuts.rs`.

## Author

Abel Gallo Ruiz · [abelgalloruiz.me](https://abelgalloruiz.me/) · [GitHub](https://github.com/abelrgr) · [LinkedIn](https://www.linkedin.com/in/abel-gallo-ruiz/)

## License

[MIT](LICENSE). Versions 0.1.0 and 0.1.1 were published under the GPL 3.0 or later.

## Data license

The emoji names come from [emojibase](https://emojibase.dev) (CLDR, MIT/Unicode license).

The `.deb` includes the notices of everything it contains in `/usr/share/doc/cinnaclip/THIRD-PARTY-LICENSES`.
