# Progreso

> Archivo de estado para retomar el trabajo tras perder el contexto. Actualizar al final de cada sesión: lo hecho, lo pendiente y los problemas. Lo más nuevo, arriba.

## Estado actual

- **Fase activa:** 1 — Validación en Cinnamon real (ver `PHASES.md`)
- **Siguiente tarea:** 1.1 Foco con Muffin
- **Versión:** 0.1.0
- `make check`: ✅ (20 tests) · `make e2e`: ✅ (10 comprobaciones) · `make deb`: ✅

## Registro

### 2026-12-17 — Sesión inicial (MVP + kit de desarrollo)
**Hecho**
- MVP completo (Fase 0): portapapeles, emoji, caracteres, pegado automático, incógnito, D-Bus, CLI.
- Instalador de usuario, atajos de Cinnamon (`packaging/shortcuts.py`), autostart, `.deb` con cargo-deb.
- Instancia dev separada, `debug!`, migraciones versionadas, `Db::open_at`.
- `ui.rs` dividido en `ui/{mod,clipboard,emoji_page,chars_page,keys}.rs`.
- Tests unitarios (clip, db, emoji, chars, config), `scripts/e2e.sh`, Makefile, CI de GitHub.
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
