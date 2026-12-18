# Flathub: what is ready and what is left for Abel

Flathub's [Generative AI policy](https://docs.flathub.org/docs/for-app-authors/requirements#generative-ai-policy) (read on 2026-12-18; check it again before submitting) says that the manifest can't contain AI-generated or AI-assisted content, that AI tools can't open the submission or write its commits, description or replies, and that AI-generated code in the app must be disclosed, saying which parts and how much.

**So agents don't write, review or suggest the manifest, the submission or its texts, nor save a draft of them in this repository.** They can work on the app itself.

## Ready: the app runs inside Flatpak

Tried on 2026-12-18 with a throwaway installation on the GNOME 50 runtime, in an isolated session:

- Clipboard history, emoji, characters, pasting into the previous window, preferences and actions that only use what the runtime has.
- Global shortcuts, which the app requests by itself (ADR-035), the panel icon, and starting with the session through the Background portal.
- It needs the X11 socket and talking to the panel's icon service. No network, no access to the user's files, no access to other programs.

Different from the .deb: actions can't use programs installed in the system (`qrencode`, for example), there is no copy sound, and `open_at = "caret"` falls back to the pointer. Its history is separate from the .deb's, and both at once would compete for the same shortcuts.

## Left for Abel

1. Let the app have some history: releases, users, issues. Apps that "have only existed for a very short period of time" are usually rejected.
2. Decide whether to say that it isn't only for Cinnamon: apps tied to one desktop are usually rejected too. `scripts/desktops-test.sh` covers Openbox, Metacity and Muffin; it would be good to try a real Xfce and MATE session.
3. The [MetaInfo file](https://docs.flathub.org/docs/for-app-authors/metainfo-guidelines), with screenshots. It isn't the manifest, but writing it yourself avoids having to disclose it.
4. The manifest and the submission, following the [submission guide](https://docs.flathub.org/docs/for-app-authors/submission).
5. The disclosure: most of this project's code, tests and docs were written with Claude under your direction.
6. Once accepted, verify the app with your GitHub account: Mint hides the unverified ones by default.
