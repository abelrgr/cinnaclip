//! Custom clipboard actions (Phase 5): which actions apply to an item and what their command line
//! looks like. Everything is pure (no GTK) so it can be tested; they are run in `ui/clipboard.rs`
//! (`run_action`), always with arguments and never through a shell.
use crate::db::Kind;
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

/// An action from `[[actions]]` in config.toml.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Action {
    pub name: String,
    /// Kinds it applies to ("text", "code", "link", "color", "image", "file"); empty = all.
    pub kinds: Vec<String>,
    /// Optional regular expression that the content has to match.
    pub matches: String,
    /// Program and arguments. Variables: {text}, {text_url}, {path}, {uri}, {file}.
    pub command: Vec<String>,
    /// Whether it is the Ctrl+Enter action (replaces the default action of the kind).
    pub default: bool,
    /// What to do with the output: "" nothing, "copy" copies it, "paste" copies and pastes it,
    /// "image" is a PNG that is copied and pasted.
    pub output: String,
    /// Send the content through standard input instead of as an argument.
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

/// Names of the sample actions, in English (translated when they are created).
pub const DEFAULT_NAMES: [&str; 4] = [
    "Search the web",
    "Open in the text editor",
    "Format JSON",
    "QR code (paste it as an image)",
];

/// Sample actions (5.3). Those that need a program that isn't installed are not shown. Their names
/// stay in config.toml in the language active when they were created.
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
        // The text goes through stdin: that way content starting with "-" isn't read as an option.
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

/// `%XX` → bytes (for paths in `file://` URIs). Anything invalid is left as is.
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

/// Encodes the text to put it in a URL (RFC 3986: only A-Z a-z 0-9 - . _ ~ stay unencoded).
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

/// Value of each variable for an item. `None` = makes no sense for this kind.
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

    /// Does this action apply to this item? (kind, regular expression and available variables)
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
                _ => return false, // no match, or the expression is invalid
            }
        }
        VARIABLES
            .iter()
            .all(|v| !self.uses(v) || variable(v, kind, content, Some("")).is_some())
    }

    /// Command line with the variables replaced. Each argument is still one argument: it doesn't go
    /// through a shell, so content with quotes, `;` or `$()` is not interpreted.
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
                            crate::trf!("{} does not apply to an item of type {}", v, kind.label())
                        })?;
                        a = a.replace(v, &val);
                    }
                }
                Ok(a)
            })
            .collect()
    }

    /// What is sent through standard input (if `stdin`).
    pub fn input(&self, kind: Kind, content: &str) -> Option<String> {
        self.stdin
            .then(|| variable("{text}", kind, content, None))
            .flatten()
    }
}

/// Splits a hand-written command line into program and arguments: spaces, single and double quotes
/// and `\\`, as in the terminal. Nothing else is special (`$`, `;`, `#`, `*`…), because it never
/// goes through a shell.
pub fn parse_command(line: &str) -> Result<Vec<String>, String> {
    let mut out = vec![];
    let mut cur: Option<String> = None; // None = between arguments (a quoted "" is one)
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
        return Err(tr("A quote in the command is not closed.").into());
    }
    out.extend(cur);
    Ok(out)
}

/// The inverse of `parse_command`: an editable line, with quotes only where needed.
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

/// Checks an action before saving it; the error is meant to be shown in the form.
pub fn validate(a: &Action) -> Result<(), String> {
    if a.name.trim().is_empty() {
        return Err(tr("Enter a name.").into());
    }
    if a.command.first().is_none_or(|p| p.trim().is_empty()) {
        return Err(tr("Enter the command.").into());
    }
    if !a.matches.is_empty()
        && let Err(e) = regex_lite::Regex::new(&a.matches)
    {
        return Err(crate::trf!("The regular expression is not valid: {}", e));
    }
    // Is there any chosen kind for which it can be shown? (e.g. {path} doesn't exist for a text)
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
        return Err(
            tr("It would never show up: no checked type has the data the command uses.").into(),
        );
    }
    Ok(())
}

/// Actions that apply to an item, in config order.
pub fn applicable<'a>(actions: &'a [Action], kind: Kind, content: &str) -> Vec<&'a Action> {
    actions
        .iter()
        .filter(|a| a.applies(kind, content))
        .collect()
}

/// The Ctrl+Enter action for this item, if the user marked one as `default`.
pub fn default_for<'a>(actions: &'a [Action], kind: Kind, content: &str) -> Option<&'a Action> {
    actions
        .iter()
        .find(|a| a.default && a.applies(kind, content))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(kinds: &[&str], matches: &str, command: &[&str]) -> Action {
        act("Test", kinds, matches, command, false, "")
    }

    #[test]
    fn encodes_for_urls() {
        assert_eq!(
            percent_encode("café con ñ & 100%"),
            "caf%C3%A9%20con%20%C3%B1%20%26%20100%25"
        );
        assert_eq!(percent_encode("a-b_c.d~e"), "a-b_c.d~e");
        assert_eq!(percent_decode("informe%20a%C3%B1o.txt"), "informe año.txt");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(
            percent_decode("%ñ1"),
            "%ñ1",
            "without splitting UTF-8 characters"
        );
    }

    #[test]
    fn command_line() {
        let p = |s: &str| parse_command(s).unwrap();
        assert_eq!(p("  wc   -c "), ["wc", "-c"]);
        assert_eq!(
            p(r#"a 'b  c' "d \"e\"" f\ g '' x"y"z"#),
            ["a", "b  c", "d \"e\"", "f g", "", "xyz"]
        );
        assert_eq!(
            p("echo #no $HOME ; *"),
            ["echo", "#no", "$HOME", ";", "*"],
            "not a shell"
        );
        assert!(p("  ").is_empty());
        assert!(parse_command("echo 'unclosed").is_err());
    }

    #[test]
    fn command_round_trip() {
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
                "two\nlines",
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
    fn validates_before_saving() {
        for d in defaults() {
            assert_eq!(validate(&d), Ok(()), "{}", d.name);
        }
        assert!(validate(&a(&["text"], "", &[])).is_err(), "no command");
        assert!(
            validate(&a(&["text"], "([", &["echo"])).is_err(),
            "invalid expression"
        );
        assert!(
            validate(&a(&["text"], "", &["ls", "{path}"])).is_err(),
            "a text has no path"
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
    fn filters_by_kind_and_expression() {
        let x = a(&["text"], r"^\d+$", &["echo", "{text}"]);
        assert!(x.applies(Kind::Text, "12345"));
        assert!(
            !x.applies(Kind::Text, "12a45"),
            "doesn't match the expression"
        );
        assert!(!x.applies(Kind::Code, "12345"), "another kind");
        assert!(
            a(&[], "", &["echo", "{text}"]).applies(Kind::Code, "x"),
            "empty = all"
        );
        assert!(
            !a(&[], "([", &["echo"]).applies(Kind::Text, "x"),
            "invalid expression: doesn't apply"
        );
        assert!(!a(&[], "", &[]).applies(Kind::Text, "x"), "no command");
    }

    #[test]
    fn variables_that_do_not_apply() {
        assert!(
            !a(&[], "", &["xdg-open", "{path}"]).applies(Kind::Text, "hello"),
            "{{path}} only for files/images"
        );
        assert!(a(&[], "", &["xdg-open", "{path}"]).applies(Kind::Image, "/tmp/x.png"));
        assert!(!a(&[], "", &["echo", "{text}"]).applies(Kind::Image, "/tmp/x.png"));
        assert!(a(&[], "", &["xdg-open", "{uri}"]).applies(Kind::Link, "www.x.org"));
    }

    #[test]
    fn replaces_variables_without_a_shell() {
        let x = a(
            &[],
            "",
            &["search", "https://e.com/?q={text_url}", "--", "{text}"],
        );
        let argv = x.expand(Kind::Text, "a b; rm -rf ~ $(x)", None).unwrap();
        assert_eq!(
            argv[1],
            "https://e.com/?q=a%20b%3B%20rm%20-rf%20~%20%24%28x%29"
        );
        assert_eq!(argv[3], "a b; rm -rf ~ $(x)", "a single argument, as is");
        assert_eq!(argv.len(), 4);
    }

    #[test]
    fn files_and_images() {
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
            variable("{uri}", Kind::Image, "/tmp/my img.png", None).as_deref(),
            Some("file:///tmp/my%20img.png")
        );
        assert_eq!(
            variable("{uri}", Kind::Link, "www.x.org", None).as_deref(),
            Some("https://www.x.org")
        );
        let x = a(&[], "", &["xed", "{file}"]);
        assert_eq!(
            x.expand(Kind::Text, "hello", Some("/run/u/cinnaclip/t.txt"))
                .unwrap()[1],
            "/run/u/cinnaclip/t.txt"
        );
    }

    #[test]
    fn standard_input() {
        let mut x = a(&[], "", &["python3", "-m", "json.tool"]);
        x.stdin = true;
        assert_eq!(
            x.input(Kind::Text, "{\"a\":1}").as_deref(),
            Some("{\"a\":1}")
        );
        assert!(
            !x.applies(Kind::Image, "/tmp/x.png"),
            "an image has no text to send"
        );
    }

    #[test]
    fn default_action() {
        let mut first = a(&["link"], "", &["echo"]);
        first.default = true;
        let second = a(&["text"], "", &["echo"]);
        let v = vec![second, first];
        assert_eq!(
            default_for(&v, Kind::Link, "https://x.org").map(|a| a.kinds[0].as_str()),
            Some("link")
        );
        assert!(
            default_for(&v, Kind::Text, "hello").is_none(),
            "the text one isn't marked"
        );
        assert_eq!(applicable(&v, Kind::Text, "hello").len(), 1);
    }

    #[test]
    fn sample_actions_are_valid() {
        let d = defaults();
        assert_eq!(d.len(), 4);
        assert!(
            d.iter()
                .all(|x| !x.command.is_empty() && !x.name.is_empty())
        );
        assert!(d[2].applies(Kind::Code, "{\n  \"a\": 1\n}"), "JSON");
        assert!(!d[2].applies(Kind::Text, "hello"), "not JSON");
        assert!(
            d[0].expand(Kind::Text, "hello world", None).unwrap()[1].ends_with("q=hello%20world")
        );
        assert!(
            d[3].stdin,
            "the QR goes through stdin (no option injection)"
        );
    }
}
