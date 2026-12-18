//! Character map: Unicode blocks and search by name or code.
use std::sync::OnceLock;

/// (display name, start, end)
pub const BLOCKS: &[(&str, u32, u32)] = &[
    ("Basic Latin", 0x0020, 0x007E),
    ("Latin-1 (accents, ñ, ¿¡)", 0x00A0, 0x00FF),
    ("Latin Extended-A", 0x0100, 0x017F),
    ("Latin Extended-B", 0x0180, 0x024F),
    ("Phonetic alphabet (IPA)", 0x0250, 0x02AF),
    ("Combining diacritics", 0x0300, 0x036F),
    ("Greek", 0x0370, 0x03FF),
    ("Cyrillic", 0x0400, 0x04FF),
    ("Hebrew", 0x0590, 0x05FF),
    ("Arabic", 0x0600, 0x06FF),
    ("Devanagari", 0x0900, 0x097F),
    ("Thai", 0x0E00, 0x0E7F),
    ("Latin Extended Additional", 0x1E00, 0x1EFF),
    ("General punctuation", 0x2000, 0x206F),
    ("Superscripts and subscripts", 0x2070, 0x209F),
    ("Currency symbols", 0x20A0, 0x20C0),
    ("Letterlike symbols (™ ℃ №)", 0x2100, 0x214F),
    ("Number forms (½ Ⅻ)", 0x2150, 0x218F),
    ("Arrows", 0x2190, 0x21FF),
    ("Mathematical operators", 0x2200, 0x22FF),
    ("Miscellaneous technical (⌘ ⌫ ⏎)", 0x2300, 0x23FF),
    ("Enclosed alphanumerics (① ⓐ)", 0x2460, 0x24FF),
    ("Box drawing", 0x2500, 0x257F),
    ("Block elements", 0x2580, 0x259F),
    ("Geometric shapes", 0x25A0, 0x25FF),
    ("Miscellaneous symbols (☀ ♥ ♫)", 0x2600, 0x26FF),
    ("Dingbats (✓ ✗ ❤)", 0x2700, 0x27BF),
    ("Supplemental arrows A", 0x27F0, 0x27FF),
    ("Braille", 0x2800, 0x28FF),
    ("Supplemental arrows B", 0x2900, 0x297F),
    ("Miscellaneous mathematical symbols B", 0x2980, 0x29FF),
    ("Miscellaneous symbols and arrows", 0x2B00, 0x2BFF),
    ("Supplemental punctuation", 0x2E00, 0x2E7F),
    ("CJK symbols and punctuation", 0x3000, 0x303F),
    ("Hiragana", 0x3040, 0x309F),
    ("Katakana", 0x30A0, 0x30FF),
    ("Fullwidth forms", 0xFF00, 0xFFEF),
    ("Mathematical alphanumerics (𝐀 𝔸 𝓐)", 0x1D400, 0x1D7FF),
    ("Domino tiles", 0x1F030, 0x1F09F),
    ("Playing cards", 0x1F0A0, 0x1F0FF),
    ("Miscellaneous symbols and pictographs", 0x1F300, 0x1F5FF),
    ("Geometric shapes extended", 0x1F780, 0x1F7FF),
    ("Supplemental arrows C", 0x1F800, 0x1F8FF),
    ("Symbols for legacy computing", 0x1FB00, 0x1FBFF),
];

pub fn name(c: char) -> Option<String> {
    unicode_names2::name(c).map(|n| n.to_string())
}

pub fn codepoint(c: char) -> String {
    format!("U+{:04X}", c as u32)
}

/// Named characters within a block.
pub fn block_chars(idx: usize) -> Vec<char> {
    let (_, start, end) = BLOCKS[idx];
    (start..=end)
        .filter_map(char::from_u32)
        .filter(|c| unicode_names2::name(*c).is_some())
        .collect()
}

/// Name index (planes 0 and 1, without ideographs with algorithmic names). Built on first use.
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

/// Warms up the index in the background so the first search is instant.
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
    // A "bare" hexadecimal number of 1–3 letters (e.g. "add") is treated as a word.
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
        out.push(c); // the character itself was typed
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
    fn valid_blocks() {
        for (i, (name, start, end)) in BLOCKS.iter().enumerate() {
            assert!(start <= end, "{name}");
            assert!(!block_chars(i).is_empty(), "empty block: {name}");
        }
    }

    #[test]
    fn codepoints() {
        assert_eq!(parse_codepoint("U+2192"), Some('→'));
        assert_eq!(parse_codepoint("u+00e9"), Some('é'));
        assert_eq!(parse_codepoint("0x20AC"), Some('€'));
        assert_eq!(parse_codepoint("2192"), Some('→'));
        assert_eq!(parse_codepoint("add"), None, "short word, not a code");
        assert_eq!(parse_codepoint("U+ZZZZ"), None);
        assert_eq!(codepoint('é'), "U+00E9");
    }

    #[test]
    fn searches() {
        assert_eq!(search("U+00E9", 10)[0], 'é');
        assert_eq!(search("ñ", 10)[0], 'ñ');
        assert!(search("rightwards arrow", 50).contains(&'→'));
        assert!(search("euro", 50).contains(&'€'));
        assert!(search("  ", 10).is_empty());
        assert!(search("arrow", 5).len() <= 5);
        assert_eq!(name('€').as_deref(), Some("EURO SIGN"));
    }
}
