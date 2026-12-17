# Prompts para Claude Code

Los comandos de `.claude/commands/` cubren el día a día:

| Comando | Para qué |
|---|---|
| `/siguiente` | Toma la siguiente tarea de la fase activa, la implementa, verifica y actualiza docs. `/siguiente 2.1` fuerza una tarea. |
| `/retomar` | Recupera el contexto tras cerrar la sesión o perder contexto. |
| `/verificar` | `make check` + `make e2e`, corrige lo que falle. |
| `/nueva-funcion <descripción>` | Especifica una idea nueva y la agrega al plan con criterios. |
| `/probar` | Compila y deja la instancia dev corriendo para probar a mano. |

## Prompt de arranque (primera sesión en tu máquina)

```
Lee CLAUDE.md y todos los archivos de docs/. Luego:
1. Corre `make setup` si faltan dependencias (pídeme permiso para sudo) y `make check`.
2. Corre `make e2e` y dime si pasa en esta máquina.
3. Resume el estado del proyecto en 5 líneas y propón cómo encarar la Fase 1
   (validación en Cinnamon real), qué parte puedes probar tú y qué necesito probar yo a mano.
No cambies código todavía.
```

## Prompt de sesión autónoma (varias tareas seguidas)

```
Trabaja en la Fase <N> de docs/PHASES.md de forma autónoma, tarea por tarea, con el flujo de /siguiente.
Después de cada tarea: make check (y make e2e si aplica), actualiza PROGRESS.md y PHASES.md, y sigue.
Detente y pregúntame solo si: una tarea contradice DECISIONS.md, necesitas sudo/instalar algo,
hay que tocar mi sesión real (install.sh, atajos, gsettings), o una prueba falla 3 veces seguidas.
```

## Prompt para reportar un bug encontrado en uso real

```
Bug en Canela: <qué hice> → <qué esperaba> → <qué pasó>. App involucrada: <Firefox/terminal/...>.
Reprodúcelo si se puede en scripts/e2e.sh (agrega un check que falle), arréglalo, verifica con
make check y make e2e, y registra el caso en docs/PROGRESS.md.
```
