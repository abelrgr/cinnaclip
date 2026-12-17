# Progreso

> Archivo de estado para retomar el trabajo tras perder el contexto. Actualizar al final de cada sesión: lo hecho, lo pendiente y los problemas. Lo más nuevo, arriba.

## Estado actual

- **Fase activa:** 1 — Validación en Cinnamon real (ver `PHASES.md`)
- **Siguiente tarea:** 1.1 Foco con Muffin
- **Versión:** 0.1.0
- `make check`: ✅ (26 tests) · `make e2e`: ✅ (10 comprobaciones, Linux Mint 22 con Cinnamon, en Xvfb) · `make deb`: ⬜ sin verificar (falta `cargo-deb`)

## Registro

### 2026-12-17 — Paso 0: reconstruir el kit de desarrollo
El commit inicial (`0864da9`) mezclaba código de **antes** del kit con docs de **después**: no compilaba
(`src/ui.rs` y `src/ui/mod.rs` a la vez), no tenía `Makefile`, CI, tests, instancia dev, `debug!` ni migraciones,
y traía un binario en `bin/`. Todo lo que este archivo decía de la sesión inicial sobre esas piezas era falso.

**Hecho**
- Borrado `src/ui.rs` (copia vieja de antes de dividir `ui/`). `bin/` fuera del repo y en `.gitignore`; `install.sh` ahora siempre compila.
- 2 errores de clippy (`collapsible_if`) en `chars.rs` y `db.rs`.
- Instancia dev (ADR-010): en debug `APP_ID = io.github.canela.Canela.Devel` y carpetas `canela-dev` (`DIR_NAME` en `main.rs`).
- Macro `crate::debug!` + `debug_enabled()`; logs en arranque, órdenes, captura y pegado.
- Migraciones versionadas (`MIGRATIONS` + `PRAGMA user_version`) y `Db::open_at`. La migración 1 es el esquema 0.1.0 con `IF NOT EXISTS`, así que las BD existentes se migran sin pérdida (test `migra_bd_de_la_0_1_0`).
- 26 tests unitarios: clip (6), db (10), emoji (5), chars (3), config (3).
- `convert_color` no convertía `#rgba` / `#rrggbbaa` (GTK3 no los entiende) aunque `is_color` los acepta: ahora sí.
- `Makefile` (setup, check, e2e, dev, open-*, install, deb, emoji-data), `[package.metadata.deb]` en `Cargo.toml`, CI en `.github/workflows/ci.yml`, comandos en `.claude/commands/`.
- **e2e:** fallaba 5/10 porque el historial quedaba vacío. No era la captura: en el bus de prueba
  (`dbus-run-session`) GTK activa `xdg-desktop-portal`, que espera 25 s a `org.freedesktop.secrets`, y el script copiaba
  a los 1,5 s, antes de que la instancia arrancara. Ahora el e2e usa un bus sin activación de servicios
  (`scripts/e2e/session-bus.conf`, ADR-013) y espera a que exista la BD: arranque en ~100 ms, 10/10 estable.

**Sin verificar**
- La CI de GitHub no se ha ejecutado (no hay remoto configurado).
- `make deb` (falta `cargo-deb`) e `install.sh` (toca la sesión real; no se ejecutó).
- Las cifras de rendimiento de ARCHITECTURE/README (~35 ms, ~45 MB) vienen de la sesión anterior; no se volvieron a medir.

**Problemas conocidos nuevos**
- En una sesión real el portal ya está corriendo, así que no debería haber demora; si al iniciar sesión Canela tarda
  en responder, sospechar de la misma activación de portales (revisar en 1.1).
- La Canela instalada en esta máquina (`~/.local/bin/canela`) es la 0.1.0 vieja y usa el mismo ID que la release nueva.

### 2026-12-17 — Sesión inicial (MVP + kit de desarrollo)
**Hecho**
- MVP completo (Fase 0): portapapeles, emoji, caracteres, pegado automático, incógnito, D-Bus, CLI.
- Instalador de usuario, atajos de Cinnamon (`packaging/shortcuts.py`), autostart, `.deb` con cargo-deb.
- Instancia dev separada, `debug!`, migraciones versionadas, `Db::open_at`.
- `ui.rs` dividido en `ui/{mod,clipboard,emoji_page,chars_page,keys}.rs`.
- ~~Tests unitarios, Makefile, CI de GitHub~~ — no estaban en el commit; se hicieron en el Paso 0 (arriba).
- Docs: CLAUDE.md, ARCHITECTURE, EXTENDING, REQUIREMENTS, PHASES, DECISIONS, PROMPTS.

**Verificado solo en Xvfb + Openbox (Ubuntu 24.04)**, no en Cinnamon real: foco, pegado, multimonitor y tema oscuro quedan para la Fase 1.

**Problemas conocidos**
- Buscar "corazon" pone 💔 antes que ❤️ (ranking; tarea 6.8).
- Los cambios en `config.toml` requieren reiniciar (`canela --quit && canela &`) hasta la tarea 3.2.
- Si la app de origen se cierra, lo copiado allí deja de estar en el portapapeles (sigue en el historial; elegirlo lo restaura). ADR-009.
- En el entorno de pruebas los iconos simbólicos caen a iconos de color; con Mint-Y deberían verse simbólicos (verificar en 1.5).

## Tabla de pegado por app (Fase 1.2)

| App | Texto | Imagen | Archivos | Notas |
|---|---|---|---|---|
| Firefox | | | — | |
| Chrome | | | — | |
| LibreOffice Writer | | | — | |
| xed | | — | — | |
| gnome-terminal | | — | — | Ctrl+Shift+V |
| VS Code | | — | — | |
| Nemo | — | | | |
