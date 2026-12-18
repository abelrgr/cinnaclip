# Architecture

## Overview

```
 Cinnamon shortcut (Super+V)
        │  runs
        ▼
 cinnaclip --clipboard  ──D-Bus (GApplication, ~35 ms)──►  cinnaclip (resident process)
                                                          │
          ┌───────────────────────────────────────────────┼───────────────────────────┐
          ▼                                               ▼                           ▼
   clip.rs: listens to owner-change          ui/: popup window               main.rs: D-Bus actions
   of the X11 clipboard                       (3 tabs in a Stack)             toggle/hide/incognito/...
          │                                               │
          ▼                                               ▼
   db.rs (SQLite ~/.local/share/cinnaclip)        x11.rs: simulated Ctrl+V (XTest)
```

A single binary, two roles:
- **Primary instance** (`cinnaclip` without arguments, launched by autostart): creates the hidden window at startup (so that opening it is instant), watches the clipboard and maintains the DB.
- **Remote instance** (`cinnaclip --emoji`, etc.): GApplication detects that there is already a primary with the same `APP_ID`, forwards the command line to it over D-Bus and exits. The primary processes it in `handle()`.

## Flows

### Clipboard capture (`clip.rs`)
1. GTK emits `owner-change` on `CLIPBOARD` when another app copies something (XFixes).
2. If in incognito → nothing.
3. The `TARGETS` are requested (async). If they include `x-kde-passwordManagerHint` and `ignore_secrets` → nothing.
4. Priority: `text/uri-list` or `x-special/gnome-copied-files` → **File** (only `file://` URIs); `image/*` without text → **Image** (PNG in `images/`, hash of the pixels); text → `detect_kind` (Color › Link › Code › Text). If the source also offers `text/html` and `keep_formatting` is on, that HTML is requested next and saved in `items.html`, converted to UTF-8 (`decode_html`).
5. If the text matches `ignore_next` (the app itself copied it from emoji/characters) → it is discarded.
6. `db.add` upserts by hash: if it already existed, its date is bumped (the item goes back to the top) and its formatting is the one of the latest copy. Then `prune(max_history)`.
7. If the window is visible, it is refreshed on `idle`.

### Opening the window (`ui/mod.rs`)
`toggle(mode)` → if it is already visible in that mode, it hides; otherwise, `show(mode)`: clears the search, `set_mode` (tab + refresh) and `present()`:
- computes the position (pointer or center) and fits it to the monitor's work area;
- `move_` before and after showing (Muffin respects the requested position);
- `present_with_time(server_time)` + `_NET_ACTIVE_WINDOW` with source = pager, so that Muffin doesn't block the focus.

### Choosing an item
`activate_clip / activate_emoji / activate_char` → put the content on the clipboard (the app becomes the owner; the content stays available while it runs) → `finish(paste)`: hides the window and, if `auto_paste`, after `paste_delay_ms` calls `x11::send_paste`, which looks at the `WM_CLASS` of the active window and sends Ctrl+V or, in terminals, the `terminal_paste` combination (with Shift+Insert it first copies the text to the primary selection).

Files: they are published with `x-special/gnome-copied-files` + `text/uri-list` + text, so that Nemo pastes them as files.

Text with formatting: `text/html` + text, and the target app chooses. Shift+Enter (`activate_plain`) publishes only the text.

## Data model

```sql
items(id, kind TEXT, content TEXT, hash TEXT UNIQUE, pinned INT, tag INT NULL, created INT /*ms*/)
recents(kind TEXT /*'emoji'|'char'*/, value TEXT, used INT, PRIMARY KEY(kind, value))
favorites(kind TEXT /*'emoji'*/, value TEXT, added INT, PRIMARY KEY(kind, value))
```
- `content`: text; for `file`, URIs separated by `\n`; for `image`, path to the PNG.
- `hash`: FNV-1a 64 of the content (`img-…` for images). Deduplicates.
- `tag`: 0–8 (index in `TAG_COLORS`), NULL = no tag.
- Schema versioned with `PRAGMA user_version` and the `MIGRATIONS` list in `db.rs`.
- Pinned and tagged items don't count towards `max_history` and are not deleted with `--clear`.

## State and concurrency

- Everything runs on the GTK main thread. The state lives in `Rc<App>` with `Cell/RefCell`.
- Extra threads: `chars::warm_up()` builds the Unicode name index (`OnceLock`) at startup, and the panel icon service (`ksni`), which sends commands to the GTK thread through `async_channel` (ADR-017).
- Signals connected with weak references (`weak!`) to avoid cycles.
- If a future task needs heavy work (e.g. OCR of images), do it in a thread and come back to the GTK thread with `glib::MainContext::default().spawn_local` + `async_channel`, never touching widgets from another thread.

## Embedded data

- `data/emoji.tsv` (≈270 KB, `include_str!`): `group · version · emoji · tones · es label · es+en terms+shortcodes · en label` (the last one is optional: without it, the English name falls back to Spanish). Generated from emojibase by `tools/gen_emoji.py`. `emoji_max_version` filters out the ones the system font doesn't draw yet (Mint 22 → 15.1).
- Unicode names: crate `unicode_names2` (in English).

## Measured performance (Xvfb, Ubuntu 24.04; not measured again since Step 0)

| | |
|---|---|
| Installed binary (`dist`: full LTO, no symbols) | ~6 MB |
| Resident RAM | ~45 MB (12 MB anonymous) |
| `cinnaclip --clipboard` until the window shows | ~35 ms |
| Unit tests | 26, < 0.2 s |

## Dependencies

`gtk 0.18` (GTK3), `gdkx11 0.18` (XID and X server time), `rusqlite` (embedded SQLite, `bundled`), `x11rb` (XTest, X properties), `unicode_names2`, `serde` + `toml`, `ksni` (panel icon, on zbus with async-io) + `async-channel`.
