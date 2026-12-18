---
description: Runs make check and make e2e and fixes whatever fails
---
Run `make check` and then `make e2e`. If something fails, find the cause (read `target/e2e/daemon.log` and the screenshots in `target/e2e/`), fix it and run both again. If a test fails 3 times in a row, stop and explain. Record what you fixed in `docs/PROGRESS.md`.
