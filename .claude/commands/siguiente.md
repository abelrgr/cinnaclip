---
description: Toma la siguiente tarea de la fase activa (o la indicada), la implementa, verifica y actualiza docs
argument-hint: "[número de tarea, ej. 2.1]"
---
1. Lee `docs/PROGRESS.md` y la fase activa en `docs/PHASES.md`. Tarea: $ARGUMENTS si se indicó; si no, la primera `[ ]` de la fase activa.
2. Revisa `docs/DECISIONS.md` y `docs/EXTENDING.md` para lo que toque. Si la tarea contradice una decisión, detente y pregunta.
3. Implementa. Agrega tests unitarios para la lógica pura y un `check` en `scripts/e2e.sh` si es un flujo de usuario.
4. `make check` (y `make e2e` si tocaste UI, portapapeles, teclado o pegado) hasta que pasen.
5. Actualiza `docs/PROGRESS.md`, marca la tarea en `docs/PHASES.md`, y `docs/DECISIONS.md` / `README.md` si aplica.
6. Resume qué hiciste, qué verificaste y qué queda para probar a mano.
