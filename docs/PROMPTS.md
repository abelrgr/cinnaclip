# Prompts for Claude Code

The commands in `.claude/commands/` cover day-to-day work:

| Command | What for |
|---|---|
| `/siguiente` | Takes the next task of the active phase, implements it, verifies it and updates the docs. `/siguiente 2.1` forces a task. |
| `/retomar` | Recovers the context after closing the session or losing context. |
| `/verificar` | `make check` + `make e2e`, fixes whatever fails. |
| `/nueva-funcion <description>` | Specifies a new idea and adds it to the plan with criteria. |
| `/probar` | Builds and leaves the dev instance running for manual testing. |

## Starting prompt (first session on your machine)

```
Read CLAUDE.md and all the files in docs/. Then:
1. Run `make setup` if dependencies are missing (ask me before using sudo) and `make check`.
2. Run `make e2e` and tell me whether it passes on this machine.
3. Summarise the state of the project in 5 lines and propose how to approach Phase 1
   (validation on real Cinnamon), which part you can test and what I need to test by hand.
Don't change any code yet.
```

## Prompt for an autonomous session (several tasks in a row)

```
Work on Phase <N> of docs/PHASES.md autonomously, task by task, with the /siguiente flow.
After each task: make check (and make e2e if applicable), update PROGRESS.md and PHASES.md, and go on.
Stop and ask me only if: a task contradicts DECISIONS.md, you need sudo/to install something,
my real session has to be touched (install.sh, shortcuts, gsettings), or a test fails 3 times in a row.
```

## Prompt to report a bug found in real use

```
Bug in CinnaClip: <what I did> → <what I expected> → <what happened>. App involved: <Firefox/terminal/...>.
Reproduce it in scripts/e2e.sh if possible (add a check that fails), fix it, verify with
make check and make e2e, and record the case in docs/PROGRESS.md.
```
