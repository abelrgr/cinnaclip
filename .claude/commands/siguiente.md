---
description: Takes the next task of the active phase (or the given one), implements it, verifies it and updates the docs
argument-hint: "[task number, e.g. 2.1]"
---
1. Read `docs/PROGRESS.md` and the active phase in `docs/PHASES.md`. Task: $ARGUMENTS if given; otherwise, the first `[ ]` of the active phase.
2. Check `docs/DECISIONS.md` and `docs/EXTENDING.md` for whatever applies. If the task contradicts a decision, stop and ask.
3. Implement it. Add unit tests for pure logic and a `check` in `scripts/e2e.sh` if it is a user flow.
4. Run `make check` (and `make e2e` if you touched UI, clipboard, keyboard or pasting) until they pass.
5. Update `docs/PROGRESS.md`, mark the task in `docs/PHASES.md`, and update `docs/DECISIONS.md` / `README.md` if applicable.
6. Summarize what you did, what you verified and what is left to test by hand.
