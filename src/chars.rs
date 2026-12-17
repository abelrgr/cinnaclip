//! Mapa de caracteres: bloques Unicode y búsqueda por nombre o código.
use std::sync::OnceLock;

/// (nombre visible, inicio, fin)
pub const BLOCKS: &[(&str, u32, u32)] = &[
    ("Latín básico", 0x0020, 0x007E),
    ("Latín-1 (acentos, ñ, ¿¡)", 0x00A0, 0x00FF),
    ("Latín extendido A", 0x0100, 0x017F),
    ("Latín extendido B", 0x0180, 0x024F),
    ("Alfabeto fonético (IPA)", 0x0250, 0x02AF),
    ("Diacríticos combinables", 0x0300, 0x036F),
    ("Griego", 0x0370, 0x03FF),
    ("Cirílico", 0x0400, 0x04FF),
    ("Hebreo", 0x0590, 0x05FF),
    ("Árabe", 0x0600, 0x06FF),
    ("Devanagari", 0x0900, 0x097F),
    ("Tailandés", 0x0E00, 0x0E7F),
    ("Latín extendido adicional", 0x1E00, 0x1EFF),
    ("Puntuación general", 0x2000, 0x206F),
    ("Superíndices y subíndices", 0x2070, 0x209F),
    ("Monedas", 0x20A0, 0x20C0),
    ("Símbolos tipo letra (™ ℃ №)", 0x2100, 0x214F),
    ("Formas numéricas (½ Ⅻ)", 0x2150, 0x218F),
    ("Flechas", 0x2190, 0x21FF),
    ("Operadores matemáticos", 0x2200, 0x22FF),
    ("Técnicos varios (⌘ ⌫ ⏎)", 0x2300, 0x23FF),
    ("Alfanuméricos encerrados (① ⓐ)", 0x2460, 0x24FF),
    ("Dibujo de cajas", 0x2500, 0x257F),
    ("Elementos de bloque", 0x2580, 0x259F),
    ("Formas geométricas", 0x25A0, 0x25FF),
    ("Símbolos varios (☀ ♥ ♫)", 0x2600, 0x26FF),
    ("Dingbats (✓ ✗ ❤)", 0x2700, 0x27BF),
    ("Flechas suplementarias A", 0x27F0, 0x27FF),
    ("Braille", 0x2800, 0x28FF),
    ("Flechas suplementarias B", 0x2900, 0x297F),
    ("Matemáticos varios B", 0x2980, 0x29FF),
    ("Símbolos y flechas varios", 0x2B00, 0x2BFF),
    ("Puntuación suplementaria", 0x2E00, 0x2E7F),
    ("Símbolos y puntuación CJK", 0x3000, 0x303F),
    ("Hiragana", 0x3040, 0x309F),
    ("Katakana", 0x30A0, 0x30FF),
    ("Formas de ancho completo", 0xFF00, 0xFFEF),
    ("Alfanuméricos matemáticos (𝐀 𝔸 𝓐)", 0x1D400, 0x1D7FF),
    ("Fichas de dominó", 0x1F030, 0x1F09F),
    ("Naipes", 0x1F0A0, 0x1F0FF),
    ("Símbolos y pictogramas varios", 0x1F300, 0x1F5FF),
    ("Formas geométricas extendidas", 0x1F780, 0x1F7FF),
    ("Flechas suplementarias C", 0x1F800, 0x1F8FF),
    ("Símbolos para computación antigua", 0x1FB00, 0x1FBFF),
];

pub fn name(c: char) -> Option<String> {
    unicode_names2::name(c).map(|n| n.to_string())
}

pub fn codepoint(c: char) -> String {
    format!("U+{:04X}", c as u32)
}

/// Caracteres con nombre dentro de un bloque.
pub fn block_chars(idx: usize) -> Vec<char> {
    let (_, start, end) = BLOCKS[idx];
    (start..=end)
        .filter_map(char::from_u32)
        .filter(|c| unicode_names2::name(*c).is_some())
        .collect()
}

/// Índice de nombres (planos 0 y 1, sin ideogramas con nombre algorítmico). Se crea al primer uso.
fn index() -> &'static [(char, String)] {
    static INDEX: OnceLock<Vec<(char, String)>> = OnceLock::new();
    INDEX.get_or_init(|| {
        (0x20u32..0x20000)
            .filter(|cp| {
                !(0x3400..=0x4DBF).contains(cp)
                    && !(0x4E00..=0x9FFF).contains(cp)
                    && !(0xAC00..=0xD7A3).contains(cp)
            })
            .filter_map(char::from_u32)
            .filter_map(|c| unicode_names2::name(c).map(|n| (c, n.to_string())))
            .collect()
    })
}

/// Precalienta el índice en segundo plano para que la primera búsqueda sea instantánea.
pub fn warm_up() {
    std::thread::spawn(|| {
        let _ = index();
    });
}

fn parse_codepoint(q: &str) -> Option<char> {
    let t = q.trim();
    let hex = t
        .strip_prefix("U+")
        .or_else(|| t.strip_prefix("u+"))
        .or_else(|| t.strip_prefix("0x"))
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    if hex.is_empty() || hex.len() > 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    // Un número hexadecimal "puro" de 1–3 letras (ej. "add") se trata como palabra.
    if hex.len() == t.len() && hex.len() < 4 {
        return None;
    }
    u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
}

pub fn search(query: &str, limit: usize) -> Vec<char> {
    let q = query.trim();
    let mut out = Vec::new();
    if q.is_empty() {
        return out;
    }
    if let Some(c) = parse_codepoint(q) {
        out.push(c);
    }
    let mut it = q.chars();
    if let (Some(c), None) = (it.next(), it.next())
        && !out.contains(&c)
    {
        out.push(c); // se escribió el propio carácter
    }
    let words: Vec<String> = q
        .to_uppercase()
        .split_whitespace()
        .map(String::from)
        .collect();
    let mut starts = Vec::new();
    let mut rest = Vec::new();
    for (c, n) in index() {
        if words.iter().all(|w| n.contains(w.as_str())) {
            if n.starts_with(&words[0]) {
                starts.push(*c)
            } else {
                rest.push(*c)
            }
        }
    }
    for c in starts.into_iter().chain(rest) {
        if out.len() >= limit {
            break;
        }
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bloques_validos() {
        for (i, (name, start, end)) in BLOCKS.iter().enumerate() {
            assert!(start <= end, "{name}");
            assert!(!block_chars(i).is_empty(), "bloque vacío: {name}");
        }
    }

    #[test]
    fn codigos() {
        assert_eq!(parse_codepoint("U+2192"), Some('→'));
        assert_eq!(parse_codepoint("u+00e9"), Some('é'));
        assert_eq!(parse_codepoint("0x20AC"), Some('€'));
        assert_eq!(parse_codepoint("2192"), Some('→'));
        assert_eq!(parse_codepoint("add"), None, "palabra corta, no código");
        assert_eq!(parse_codepoint("U+ZZZZ"), None);
        assert_eq!(codepoint('é'), "U+00E9");
    }

    #[test]
    fn busqueda() {
        assert_eq!(search("U+00E9", 10)[0], 'é');
        assert_eq!(search("ñ", 10)[0], 'ñ');
        assert!(search("rightwards arrow", 50).contains(&'→'));
        assert!(search("euro", 50).contains(&'€'));
        assert!(search("  ", 10).is_empty());
        assert!(search("arrow", 5).len() <= 5);
        assert_eq!(name('€').as_deref(), Some("EURO SIGN"));
    }
}
