# Changelog

## Unreleased

- **Right click on emoji and characters:** a menu to paste or copy without pasting, add to or remove from favorites, remove from the recent ones and paste the name or the code (U+…). On emoji with skin tones, it pastes one in another tone without changing the general one. Also with the Menu key or Shift+F10.
- **Favorite characters:** Ctrl+S or the menu, and the new "Favorites" entry of the block list.
- **Preview in the history menu:** the large preview, until now only with Space held, is also in the item's menu; any key closes it.

## 0.1.2

- **Text formatting:** the history now keeps bold, links, tables and the rest of the formatting, and Enter pastes with it. Shift+Enter pastes only the text. It can be turned off in Preferences → “Keep text formatting”. What was copied before updating stays as plain text.
- **Fixed:** after changing a shortcut in Preferences, or reinstalling CinnaClip in another place, Cinnamon kept using the old one until the next login.
- **License:** CinnaClip is now under the MIT license (before, GPL 3.0 or later).
- **Other desktops:** outside Cinnamon (on X11), the global shortcuts now work by themselves while CinnaClip is running, and can be changed in Preferences. If another program already uses one, it says so.
- **Third-party licenses:** the package includes the notices of the libraries and data it uses, in `/usr/share/doc/cinnaclip/THIRD-PARTY-LICENSES`.

If you have 0.1.1, it arrives through the Update Manager. Your history and settings are kept.

## 0.1.1

- **Updates:** the package now adds CinnaClip's signed apt repository, so new versions arrive through Mint's Update Manager with the rest of your updates. To turn it off, comment out the line in `/etc/apt/sources.list.d/cinnaclip.list`.

If you have 0.1.0, install this `.deb` over it once: your history and settings are kept.

## 0.1.0

First release: clipboard history, emoji picker and character map for Linux Mint / Cinnamon (X11).

- **Clipboard** (Super+V): text, code, links, colors, images and files; search by letters or by words; filters by type; pinned items, color tags, large preview and incognito mode. It pastes into the window you were using, terminals included, and skips what password managers mark as secret.
- **Emoji** (Ctrl+Super+V): search in English and Spanish, skin tones, recents and favorites.
- **Characters** (Ctrl+Super+C): Unicode blocks, search by name or code, and the last ones used at hand.
- **Actions** on any item with your own programs: search the web, format JSON, QR code…
- Panel icon, preferences window, editable shortcuts and interface in English and Spanish. It follows your Mint theme, light or dark.

**Install:** download the `.deb` and open it, or run `sudo apt install ./cinnaclip_0.1.0-1_amd64.deb`. Then start CinnaClip from the menu: the first time, it registers its shortcuts without overwriting yours.

Requires Linux Mint 22 or newer, with Cinnamon on X11 (the default session), on a 64-bit PC.
