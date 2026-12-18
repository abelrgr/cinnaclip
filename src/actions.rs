//! Acciones personalizadas del portapapeles (Fase 5): qué acciones aplican a un elemento y cómo
//! queda su línea de comandos. Todo es puro (sin GTK) para poder probarlo; la ejecución está en
//! `ui/clipboard.rs` (`run_action`), siempre con argumentos y nunca a través de un shell.
use crate::db::Kind;
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

/// Una acción de `[[actions]]` en config.toml.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Action {
    pub name: String,
    /// Tipos a los que aplica ("text", "code", "link", "color", "image", "file"); vacío = todos.
    pub kinds: Vec<String>,
    /// Expresión regular opcional que el contenido tiene que cumplir.
    pub matches: String,
    /// Programa y argumentos. Variables: {text}, {text_url}, {path}, {uri}, {file}.
    pub command: Vec<String>,
    /// Si es la acción de Ctrl+Enter (reemplaza la acción por defecto del tipo).
    pub default: bool,
    /// Qué hacer con la salida: "" nada, "copy" copiarla, "paste" copiarla y pegarla,
    /// "image" es un PNG que se copia y se pega.
    pub output: String,
    /// Mandar el contenido por la entrada estándar en vez de como argumento.
    pub stdin: bool,
}

pub const VARIABLES: [&str; 5] = ["{text}", "{text_url}", "{path}", "{uri}", "{file}"];

fn act(
    name: &str,
    kinds: &[&str],
    matches: &str,
    command: &[&str],
    stdin: bool,
    output: &str,
) -> Action {
    Action {
        name: name.into(),
        kinds: kinds.iter().map(|s| s.to_string()).collect(),
        matches: matches.into(),
        command: command.iter().map(|s| s.to_string()).collect(),
        default: false,
        output: output.into(),
        stdin,
    }
}

/// Nombres de las acciones de ejemplo, en español (se traducen al crearlas).
pub const DEFAULT_NAMES: [&str; 4] = [
    "Buscar en la web",
    "Abrir en el editor de texto",
    "Formatear JSON",
    "Código QR (pegarlo como imagen)",
];

/// Acciones de ejemplo (5.3). Las que necesitan un programa que no está instalado no se muestran.
/// Sus nombres quedan en config.toml en el idioma activo al crearlas.
pub fn defaults() -> Vec<Action> {
    let name = |i: usize| crate::i18n::tr(DEFAULT_NAMES[i]);
    vec![
        act(
            name(0),
            &["text", "code"],
            "",
            &["xdg-open", "https://www.google.com/search?q={text_url}"],
            false,
            "",
        ),
        act(
            name(1),
            &["text", "code"],
            "",
            &["xdg-open", "{file}"],
            false,
            "",
        ),
        act(
            name(2),
            &["text", "code"],
            r"^\s*[\[{]",
            &[
                "python3",
                "-c",
                "import json,sys; print(json.dumps(json.load(sys.stdin), indent=2, ensure_ascii=False))",
            ],
            true,
            "paste",
        ),
        // El texto va por stdin: así un contenido que empiece por "-" no se lee como una opción.
        act(
            name(3),
            &["text", "link"],
            "",
            &["qrencode", "-t", "PNG", "-s", "6", "-o", "-"],
            true,
            "image",
        ),
    ]
}

/// `%XX` → bytes (para rutas de URIs `file://`). Lo inválido se deja tal cual.
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Codifica para meter el texto en una URL (RFC 3986: solo quedan sin codificar A-Z a-z 0-9 - . _ ~).
pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for &c in s.as_bytes() {
        if c.is_ascii_alphanumeric() || b"-._~".contains(&c) {
            out.push(c as char);
        } else {
            out.push_str(&format!("%{c:02X}"));
        }
    }
    out
}

/// Valor de cada variable para un elemento. `None` = no tiene sentido para este tipo.
pub fn variable(var: &str, kind: Kind, content: &str, file: Option<&str>) -> Option<String> {
    let first_uri = || {
        content
            .lines()
            .next()
            .map(str::trim)
            .filter(|u| !u.is_empty())
    };
    let text = || match kind {
        Kind::File => content
            .lines()
            .filter_map(|u| u.trim().strip_prefix("file://").map(percent_decode))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => content.to_string(),
    };
    match var {
        "{text}" => (kind != Kind::Image).then(text),
        "{text_url}" => (kind != Kind::Image).then(|| percent_encode(&text())),
        "{path}" => match kind {
            Kind::File => first_uri()
                .and_then(|u| u.strip_prefix("file://"))
                .map(percent_decode),
            Kind::Image => Some(content.to_string()),
            _ => None,
        },
        "{uri}" => match kind {
            Kind::File => first_uri().map(str::to_string),
            Kind::Image => Some(format!(
                "file://{}",
                percent_encode(content).replace("%2F", "/")
            )),
            Kind::Link => {
                let c = content.trim();
                Some(if c.starts_with("www.") {
                    format!("https://{c}")
                } else {
                    c.to_string()
                })
            }
            _ => None,
        },
        "{file}" => (kind != Kind::Image).then(|| file.unwrap_or("{file}").to_string()),
        _ => None,
    }
}

impl Action {
    pub fn uses(&self, var: &str) -> bool {
        self.command.iter().any(|a| a.contains(var))
    }

    /// ¿Esta acción aplica a este elemento? (tipo, expresión regular y variables disponibles)
    pub fn applies(&self, kind: Kind, content: &str) -> bool {
        if self.command.is_empty() || self.name.trim().is_empty() {
            return false;
        }
        if !self.kinds.is_empty()
            && !self
                .kinds
                .iter()
                .any(|k| k.eq_ignore_ascii_case(kind.as_str()))
        {
            return false;
        }
        if self.stdin && kind == Kind::Image {
            return false;
        }
        if !self.matches.is_empty() {
            match regex_lite::Regex::new(&self.matches) {
                Ok(re) if re.is_match(content) => {}
                _ => return false, // no coincide, o la expresión es inválida
            }
        }
        VARIABLES
            .iter()
            .all(|v| !self.uses(v) || variable(v, kind, content, Some("")).is_some())
    }

    /// Línea de comandos con las variables reemplazadas. Cada argumento sigue siendo un argumento:
    /// no pasa por un shell, así que un contenido con comillas, `;` o `$()` no se interpreta.
    pub fn expand(
        &self,
        kind: Kind,
        content: &str,
        file: Option<&str>,
    ) -> Result<Vec<String>, String> {
        self.command
            .iter()
            .map(|arg| {
                let mut a = arg.clone();
                for v in VARIABLES {
                    if a.contains(v) {
                        let val = variable(v, kind, content, file).ok_or_else(|| {
                            crate::trf!("{} no aplica a un elemento de tipo {}", v, kind.label())
                        })?;
                        a = a.replace(v, &val);
                    }
                }
                Ok(a)
            })
            .collect()
    }

    /// Lo que se manda por la entrada estándar (si `stdin`).
    pub fn input(&self, kind: Kind, content: &str) -> Option<String> {
        self.stdin
            .then(|| variable("{text}", kind, content, None))
            .flatten()
    }
}

/// Separa una línea de comando escrita a mano en programa y argumentos: espacios, comillas
/// simples y dobles y `\\`, como en la terminal. Nada más es especial (`$`, `;`, `#`, `*`…), porque
/// nunca pasa por un shell.
pub fn parse_command(line: &str) -> Result<Vec<String>, String> {
    let mut out = vec![];
    let mut cur: Option<String> = None; // None = entre argumentos ("" entre comillas sí es uno)
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) if c == q => quote = None,
            Some('"') if c == '\\' && matches!(chars.peek(), Some('"' | '\\')) => {
                cur.get_or_insert_default().extend(chars.next());
            }
            Some(_) => cur.get_or_insert_default().push(c),
            None if c.is_whitespace() => out.extend(cur.take()),
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                cur.get_or_insert_default();
            }
            None if c == '\\' => cur
                .get_or_insert_default()
                .push(chars.next().unwrap_or('\\')),
            None => cur.get_or_insert_default().push(c),
        }
    }
    if quote.is_some() {
        return Err(tr("Falta cerrar una comilla en el comando.").into());
    }
    out.extend(cur);
    Ok(out)
}

/// Lo inverso de `parse_command`: una línea editable, con comillas solo donde hacen falta.
pub fn format_command(command: &[String]) -> String {
    command
        .iter()
        .map(|a| {
            let plain =
                !a.is_empty() && !a.contains(|c: char| c.is_whitespace() || "'\"\\".contains(c));
            if plain {
                a.clone()
            } else if !a.contains('\'') {
                format!("'{a}'")
            } else {
                format!("\"{}\"", a.replace('\\', "\\\\").replace('"', "\\\""))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Comprueba una acción antes de guardarla; el error es para mostrarlo en el formulario.
pub fn validate(a: &Action) -> Result<(), String> {
    if a.name.trim().is_empty() {
        return Err(tr("Escribe un nombre.").into());
    }
    if a.command.first().is_none_or(|p| p.trim().is_empty()) {
        return Err(tr("Escribe el comando.").into());
    }
    if !a.matches.is_empty()
        && let Err(e) = regex_lite::Regex::new(&a.matches)
    {
        return Err(crate::trf!("La expresión regular no es válida: {}", e));
    }
    // ¿Hay algún tipo elegido en el que se pueda mostrar? (p. ej. {path} no existe en un texto)
    let any = Action {
        matches: String::new(),
        ..a.clone()
    };
    let possible = [
        (Kind::Text, "x"),
        (Kind::Code, "x"),
        (Kind::Link, "https://x.org"),
        (Kind::Color, "#fff"),
        (Kind::Image, "/x.png"),
        (Kind::File, "file:///x"),
    ]
    .iter()
    .any(|(k, sample)| any.applies(*k, sample));
    if !possible {
        return Err(tr(
            "Nunca aparecería: ningún tipo marcado tiene los datos que usa el comando.",
        )
        .into());
    }
    Ok(())
}

/// Acciones que aplican a un elemento, en el orden de la config.
pub fn applicable<'a>(actions: &'a [Action], kind: Kind, content: &str) -> Vec<&'a Action> {
    actions
        .iter()
        .filter(|a| a.applies(kind, content))
        .collect()
}

/// La acción de Ctrl+Enter para este elemento, si el usuario marcó alguna como `default`.
pub fn default_for<'a>(actions: &'a [Action], kind: Kind, content: &str) -> Option<&'a Action> {
    actions
        .iter()
        .find(|a| a.default && a.applies(kind, content))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(kinds: &[&str], matches: &str, command: &[&str]) -> Action {
        act("Prueba", kinds, matches, command, false, "")
    }

    #[test]
    fn codifica_para_urls() {
        assert_eq!(
            percent_encode("café con ñ & 100%"),
            "caf%C3%A9%20con%20%C3%B1%20%26%20100%25"
        );
        assert_eq!(percent_encode("a-b_c.d~e"), "a-b_c.d~e");
        assert_eq!(percent_decode("informe%20a%C3%B1o.txt"), "informe año.txt");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(percent_decode("%ñ1"), "%ñ1", "sin partir caracteres UTF-8");
    }

    #[test]
    fn linea_de_comando() {
        let p = |s: &str| parse_command(s).unwrap();
        assert_eq!(p("  wc   -c "), ["wc", "-c"]);
        assert_eq!(
            p(r#"a 'b  c' "d \"e\"" f\ g '' x"y"z"#),
            ["a", "b  c", "d \"e\"", "f g", "", "xyz"]
        );
        assert_eq!(
            p("echo #no $HOME ; *"),
            ["echo", "#no", "$HOME", ";", "*"],
            "no es un shell"
        );
        assert!(p("  ").is_empty());
        assert!(parse_command("echo 'abierta").is_err());
    }

    #[test]
    fn comando_ida_y_vuelta() {
        let mut all: Vec<Vec<String>> = defaults().into_iter().map(|a| a.command).collect();
        all.push(
            [
                "p",
                "",
                "it's",
                "a\"b",
                "c\\d",
                "it's \"x\" \\",
                "\\",
                "dos\nlíneas",
            ]
            .map(String::from)
            .to_vec(),
        );
        for c in all {
            assert_eq!(parse_command(&format_command(&c)).unwrap(), c);
        }
        assert_eq!(
            format_command(&["xdg-open".into(), "{file}".into()]),
            "xdg-open {file}"
        );
    }

    #[test]
    fn valida_antes_de_guardar() {
        for d in defaults() {
            assert_eq!(validate(&d), Ok(()), "{}", d.name);
        }
        assert!(validate(&a(&["text"], "", &[])).is_err(), "sin comando");
        assert!(
            validate(&a(&["text"], "([", &["echo"])).is_err(),
            "expresión inválida"
        );
        assert!(
            validate(&a(&["text"], "", &["ls", "{path}"])).is_err(),
            "un texto no tiene ruta"
        );
        assert!(validate(&a(&["text", "file"], "^z", &["ls", "{path}"])).is_ok());
        assert!(
            validate(&Action {
                name: " ".into(),
                ..a(&[], "", &["echo"])
            })
            .is_err()
        );
    }

    #[test]
    fn filtra_por_tipo_y_expresion() {
        let x = a(&["text"], r"^\d+$", &["echo", "{text}"]);
        assert!(x.applies(Kind::Text, "12345"));
        assert!(!x.applies(Kind::Text, "12a45"), "no cumple la expresión");
        assert!(!x.applies(Kind::Code, "12345"), "otro tipo");
        assert!(
            a(&[], "", &["echo", "{text}"]).applies(Kind::Code, "x"),
            "vacío = todos"
        );
        assert!(
            !a(&[], "([", &["echo"]).applies(Kind::Text, "x"),
            "expresión inválida: no aplica"
        );
        assert!(!a(&[], "", &[]).applies(Kind::Text, "x"), "sin comando");
    }

    #[test]
    fn variables_que_no_aplican() {
        assert!(
            !a(&[], "", &["xdg-open", "{path}"]).applies(Kind::Text, "hola"),
            "{{path}} solo archivos/imágenes"
        );
        assert!(a(&[], "", &["xdg-open", "{path}"]).applies(Kind::Image, "/tmp/x.png"));
        assert!(!a(&[], "", &["echo", "{text}"]).applies(Kind::Image, "/tmp/x.png"));
        assert!(a(&[], "", &["xdg-open", "{uri}"]).applies(Kind::Link, "www.x.org"));
    }

    #[test]
    fn reemplaza_variables_sin_shell() {
        let x = a(
            &[],
            "",
            &["buscar", "https://e.com/?q={text_url}", "--", "{text}"],
        );
        let argv = x.expand(Kind::Text, "a b; rm -rf ~ $(x)", None).unwrap();
        assert_eq!(
            argv[1],
            "https://e.com/?q=a%20b%3B%20rm%20-rf%20~%20%24%28x%29"
        );
        assert_eq!(argv[3], "a b; rm -rf ~ $(x)", "un solo argumento, tal cual");
        assert_eq!(argv.len(), 4);
    }

    #[test]
    fn archivos_e_imagenes() {
        let uris = "file:///home/a/informe%20a%C3%B1o.txt\nfile:///home/a/b.md";
        assert_eq!(
            variable("{path}", Kind::File, uris, None).as_deref(),
            Some("/home/a/informe año.txt")
        );
        assert_eq!(
            variable("{uri}", Kind::File, uris, None).as_deref(),
            Some("file:///home/a/informe%20a%C3%B1o.txt")
        );
        assert_eq!(
            variable("{text}", Kind::File, uris, None).as_deref(),
            Some("/home/a/informe año.txt\n/home/a/b.md")
        );
        assert_eq!(
            variable("{uri}", Kind::Image, "/tmp/mi img.png", None).as_deref(),
            Some("file:///tmp/mi%20img.png")
        );
        assert_eq!(
            variable("{uri}", Kind::Link, "www.x.org", None).as_deref(),
            Some("https://www.x.org")
        );
        let x = a(&[], "", &["xed", "{file}"]);
        assert_eq!(
            x.expand(Kind::Text, "hola", Some("/run/u/canela/t.txt"))
                .unwrap()[1],
            "/run/u/canela/t.txt"
        );
    }

    #[test]
    fn entrada_estandar() {
        let mut x = a(&[], "", &["python3", "-m", "json.tool"]);
        x.stdin = true;
        assert_eq!(
            x.input(Kind::Text, "{\"a\":1}").as_deref(),
            Some("{\"a\":1}")
        );
        assert!(
            !x.applies(Kind::Image, "/tmp/x.png"),
            "una imagen no tiene texto que mandar"
        );
    }

    #[test]
    fn accion_por_defecto() {
        let mut uno = a(&["link"], "", &["echo"]);
        uno.default = true;
        let dos = a(&["text"], "", &["echo"]);
        let v = vec![dos, uno];
        assert_eq!(
            default_for(&v, Kind::Link, "https://x.org").map(|a| a.kinds[0].as_str()),
            Some("link")
        );
        assert!(
            default_for(&v, Kind::Text, "hola").is_none(),
            "la de texto no está marcada"
        );
        assert_eq!(applicable(&v, Kind::Text, "hola").len(), 1);
    }

    #[test]
    fn acciones_de_ejemplo_validas() {
        let d = defaults();
        assert_eq!(d.len(), 4);
        assert!(
            d.iter()
                .all(|x| !x.command.is_empty() && !x.name.is_empty())
        );
        assert!(d[2].applies(Kind::Code, "{\n  \"a\": 1\n}"), "JSON");
        assert!(!d[2].applies(Kind::Text, "hola"), "no es JSON");
        assert!(
            d[0].expand(Kind::Text, "hola mundo", None).unwrap()[1].ends_with("q=hola%20mundo")
        );
        assert!(d[3].stdin, "el QR va por stdin (nada de inyectar opciones)");
    }
}
