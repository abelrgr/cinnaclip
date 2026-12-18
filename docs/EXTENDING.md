# Cómo extender Canela (recetas)

Cada receta lista **todos** los lugares a tocar. Al final de cualquiera: `make check`, `make e2e` si hay UI, y actualizar `docs/PROGRESS.md` + `README.md`.

---

## 1. Nueva opción de configuración

1. `src/config.rs`: agrega el campo a `Config` con un comentario `///` (se ve en el código, no en el TOML) y su valor en `impl Default`.
2. Léela donde se use: `app.cfg.borrow().mi_opcion`. No guardes `borrow()` mientras llamas a otra función que pueda pedir `borrow_mut()`.
3. Agrégala a la ventana de preferencias (`src/ui/prefs.rs`, en la página que corresponda) con `row(...)` y `app.update_cfg(|c| c.mi_opcion = v)`: guarda, sanea y aplica. Si necesita un rango, acótalo en `Config::sanitized`. Si al cambiar hace falta algo más que leerla al usarla (como el tono del botón), agrégalo a `apply_config`.
4. Test en `config.rs` si tiene validación o valores especiales.
5. README → sección Configuración.

> `#[serde(default)]` hace que los `config.toml` antiguos sigan funcionando. Para **renombrar** una clave usa `#[serde(alias = "nombre_viejo")]`.

## 2. Nuevo tipo de elemento del portapapeles (`Kind`)

Ejemplo: `Email`, `Path`, `Number`, `Json`.

1. `src/db.rs`: variante en `enum Kind` + `as_str` / `parse` / `label` / `icon` (nombre de icono simbólico existente en Mint-Y o Adwaita) + agrégalo a `KIND_CYCLE` (y cambia su longitud).
2. `src/clip.rs`: función `is_xxx(t)` y su lugar en `detect_kind` (el orden importa: lo más específico primero). Tests en `clip::tests`.
3. `src/ui/clipboard.rs`:
   - `make_row`: render especial si hace falta (como el círculo de `Color`).
   - `preview`: texto de vista previa si no es el contenido tal cual.
   - `activate_clip` (rama `default_action`): qué hace Ctrl+Enter.
   - `show_row_menu`: etiqueta del botón de acción (`action_label`).
4. No requiere migración: `kind` es TEXT.
5. `scripts/e2e.sh`: copia un ejemplo y ajusta el `check "tipos detectados"`.

## 3. Nuevo atajo dentro de la ventana

1. `src/ui/keys.rs` → `on_key_press`. Respeta el orden: Escape › cambio de pestaña › Enter › atajos por modo › redirección de teclas imprimibles al buscador. Devuelve `Stop` si lo consumiste.
2. Ten en cuenta teclados latinoamericanos/españoles (teclas muertas como `dead_grave`, `º`, `ç`): ofrece alternativa si la tecla no existe en LatAm.
3. Actualiza la pista `CLIP_HINT` (en `ui/mod.rs`) si es del portapapeles, y la tabla del README.
4. Agrega un paso en `scripts/e2e.sh` (`xdotool key …` + `check`).

## 4. Nuevo comando de línea de comandos / acción D-Bus

1. `src/main.rs` → `handle()`: nueva rama `Some("--mi-opcion") => …`.
2. Si debe existir por D-Bus: `add_actions()` con `gio::SimpleAction::new("nombre", tipo_param)`.
3. Actualiza `HELP` y el README.
4. Si es solo informativo y no necesita la instancia (como `--help`), trátalo en `main()` antes de crear la `gtk::Application`.

## 5. Nuevo atajo global (Cinnamon)

1. `src/shortcuts.rs` → `SHORTCUTS` (`título, flag, binding`). Formato de binding: `<Super><Primary><Shift>tecla`. Si choca con un atajo de Cinnamon o con uno personalizado ajeno, `--setup-shortcuts` no lo registra y lo avisa.
2. Comprueba que no choque con atajos de Cinnamon: `gsettings list-recursively org.cinnamon.desktop.keybindings | grep -i <tecla>`.
3. README → tabla de atajos globales. El usuario tiene que volver a ejecutar `./install.sh` (o `canela --setup-shortcuts`).

## 6. Nueva pestaña (`Mode`)

Ejemplo: "Snippets" o "Símbolos favoritos".

1. `src/ui/mod.rs`:
   - variante en `enum Mode`, `from_index` (cambia el `% 3`), `page()`;
   - botón en `tabs` (usa `RadioButton::with_label_from_widget(&t0, …)` + `set_mode(false)`);
   - página en el `Stack` (`stack.add_named(&page, Mode::X.page())`) y sus widgets como campos de `App`;
   - `set_mode`: placeholder del buscador; `refresh`: nueva rama; `cycle_mode`: cambia el `rem_euclid(3)`.
2. Nuevo archivo `src/ui/mi_pestana.rs` con `use super::*; impl App { … }` y `mod mi_pestana;` en `ui/mod.rs`.
3. `src/ui/keys.rs`: Enter, navegación y `Alt+N`.
4. `src/main.rs`: flag CLI y valor en la acción `toggle`.
5. Atajo global opcional (receta 5).

## 7. Cambio en la base de datos

1. Agrega un string **al final** de `MIGRATIONS` en `src/db.rs` (`ALTER TABLE …`, `CREATE TABLE …`, índices). Nunca edites ni reordenes las existentes.
2. Ajusta `Item`, el `SELECT` de `list()` y los métodos afectados.
3. Test en `db::tests` (el test `migraciones_idempotentes` ya comprueba que todas se apliquen).

## 8. Datos de emoji y caracteres

- Actualizar emoji: `make emoji-data` (o `scripts/update-emoji-data.sh 18.0.0`). Si la fuente del sistema se actualiza, sube `emoji_max_version` por defecto en `config.rs`.
- Cambiar nombres o categorías de grupo: `emoji::GROUPS`.
- Agregar bloques al mapa de caracteres: `chars::BLOCKS` (`nombre`, `inicio`, `fin`). El test `bloques_validos` verifica que no queden vacíos.
- Buscar emoji en otro idioma: en `tools/gen_emoji.py` suma los términos de `pkg/<idioma>/data.json`.

## 9. Instalación y empaquetado

Si agregas un archivo que se instala (icono, `.desktop`, servicio, etc.):
1. Plantilla en `packaging/` (usa `@BIN@` si necesita la ruta del binario).
2. `install.sh` (copiarlo), `uninstall.sh` (borrarlo).
3. `Cargo.toml` → `[package.metadata.deb] assets` y, si es plantilla, el `sed` del target `deb` del `Makefile`.

Iconos: `packaging/icons/hicolor` tiene el de color (`scalable`), uno redibujado para 16 px y el simbólico del panel. En el simbólico todo son formas con `fill`: GTK lo recolorea rellenando, y un `stroke` no se vería bien.

## 10. Renombrar la app

`src/main.rs` (`APP_ID`, `APP_NAME`, `BIN`, `HELP`), `Cargo.toml` (`name`, assets del deb), `install.sh` / `uninstall.sh` (`APP_ID`, rutas), `packaging/*.desktop.in` (nombre del archivo y `Name=`), `src/shortcuts.rs` (títulos de `SHORTCUTS`, `is_ours`), `Makefile` (`BIN_*`), `scripts/e2e.sh` (rutas de la BD), README y estas docs. Luego `grep -ri canela .` para lo que falte. Los datos de usuarios existentes quedan en las carpetas viejas: decide si migrarlos.

## 12. Texto visible nuevo (idioma)

1. Escríbelo en español dentro de `tr("…")` (`crate::i18n::tr`), o `trf!("… {} …", valor)` si lleva valores. Nada de `format!` con el texto adentro: la plantilla entera tiene que ser el literal.
2. Agrega el par (español, inglés) a la tabla `EN` de `src/i18n.rs`, en la sección del archivo.
3. Si el texto vive en una constante (como `chars::BLOCKS`), tradúcelo donde se muestra (`tr(nombre)`) y agrega la constante a `from_constants()` en los tests de `i18n.rs`.
4. `cargo test todas_traducidas` falla si falta una traducción, si sobra una o si no coinciden los `{}`.
5. Los logs de `debug!` y los comentarios quedan en español.

## 11. Nueva acción de ejemplo (Fase 5)

1. `src/actions.rs` → `defaults()`: agrega su nombre a `DEFAULT_NAMES` (y su traducción en `i18n.rs`) y un `act(name(i), tipos, expresión, comando, stdin, output)`. Si el programa puede no estar instalado, no pasa nada: la acción no se muestra mientras falte.
2. Si el contenido puede empezar por `-`, mándalo por `stdin` (o dentro de una URL con `{text_url}`), nunca como argumento suelto con `{text}`.
3. Una variable nueva va en `VARIABLES` y en `variable()`, con su test en `actions::tests`. El test `acciones_de_ejemplo_validas` cuenta las de ejemplo.
4. README → sección Acciones personalizadas.
