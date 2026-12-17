---
description: Corre make check y make e2e y corrige lo que falle
---
Corre `make check` y luego `make e2e`. Si algo falla, encuentra la causa (lee `target/e2e/daemon.log` y las capturas de `target/e2e/`), corrígela y vuelve a correr ambos. Si una prueba falla 3 veces seguidas, detente y explica. Registra en `docs/PROGRESS.md` lo que hayas corregido.
