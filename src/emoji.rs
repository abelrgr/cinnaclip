//! Emoji data (Unicode/CLDR via emojibase), with names and search in Spanish and English.
use std::sync::OnceLock;

static DATA: &str = include_str!("../data/emoji.tsv");

pub struct Emoji {
    pub group: u8,
    pub version: f32,
    pub base: &'static str,
    pub skins: Vec<&'static str>,
    /// Name in Spanish and in English (the Spanish one if the data lacks the English one).
    pub label_es: &'static str,
    pub label_en: &'static str,
    /// Search terms, already normalized (lowercase, no accents).
    pub terms: String,
}

/// (group id, icon, name)
pub const GROUPS: [(u8, &str, &str); 9] = [
    (0, "😀", "Smileys and emotion"),
    (1, "👋", "People and body"),
    (3, "🐻", "Animals and nature"),
    (4, "🍔", "Food and drink"),
    (5, "✈️", "Travel and places"),
    (6, "⚽", "Activities"),
    (7, "💡", "Objects"),
    (8, "🔣", "Symbols"),
    (9, "🏁", "Flags"),
];

pub const TONES: [&str; 6] = ["✋", "✋🏻", "✋🏼", "✋🏽", "✋🏾", "✋🏿"];

/// Lowercase and without diacritics, so that "corazon" finds "corazón".
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

pub fn all() -> &'static [Emoji] {
    static ALL: OnceLock<Vec<Emoji>> = OnceLock::new();
    ALL.get_or_init(|| {
        DATA.lines()
            .filter_map(|line| {
                let mut f = line.split('\t');
                let group = f.next()?.parse().ok()?;
                let version = f.next()?.parse().ok()?;
                let base = f.next()?;
                let skins: Vec<&str> = f.next()?.split(' ').filter(|s| !s.is_empty()).collect();
                let label_es = f.next()?;
                let terms = fold(f.next().unwrap_or(""));
                let label_en = f.next().filter(|s| !s.is_empty()).unwrap_or(label_es);
                Some(Emoji {
                    group,
                    version,
                    base,
                    skins,
                    label_es,
                    label_en,
                    terms,
                })
            })
            .collect()
    })
}

pub fn find(base: &str) -> Option<&'static Emoji> {
    all().iter().find(|e| e.base == base)
}

impl Emoji {
    /// Name in the interface language.
    pub fn label(&self) -> &'static str {
        match crate::i18n::current() {
            crate::i18n::Lang::Es => self.label_es,
            crate::i18n::Lang::En => self.label_en,
        }
    }

    /// Variant with the chosen skin tone (if the emoji supports it).
    pub fn with_tone(&self, tone: u8) -> &'static str {
        if tone > 0 && self.skins.len() == 5 {
            self.skins[tone as usize - 1]
        } else {
            self.base
        }
    }
}

pub fn by_group(group: u8, max_version: f32) -> Vec<&'static Emoji> {
    all()
        .iter()
        .filter(|e| e.group == group && e.version <= max_version)
        .collect()
}

/// The most used emoji, from Unicode's frequency list (2021), in order. It breaks ties in the
/// search: "corazón" gives ❤️ before 💔, even though 💔 comes first in the data.
const POPULAR: &[&str] = &[
    "😂", "❤️", "🤣", "👍", "😭", "🙏", "😘", "🥰", "😍", "😊", "🎉", "😁", "💕", "🥺", "😅", "🔥",
    "☺️", "🤦", "♥️", "🤷", "🙄", "😆", "🤗", "😉", "🎂", "🤔", "👏", "🙂", "😳", "🥳", "😎", "👌",
    "💜", "😔", "💪", "✨", "💖", "👀", "😋", "😏", "😢", "👉", "💗", "😩", "💯", "🌹", "💞", "🎈",
    "💙", "😃", "😡", "💐", "😜", "🙈", "🤞", "😄", "🤤", "🙌", "🤪", "❣️", "😀", "💋", "💀", "👇",
    "💔", "😌", "💓", "🤩", "🙃", "😬", "😱", "😴", "🤭", "😐", "🌞", "😒", "😇", "🌸", "😈", "🎶",
];

/// Sort key of a result: (match bucket, position in recents, popularity, name length). Lower =
/// earlier.
type Rank = (u8, usize, usize, usize);

fn popularity(base: &str) -> usize {
    POPULAR
        .iter()
        .position(|p| *p == base)
        .unwrap_or(POPULAR.len())
}

/// Searches emoji. Order (6.8): 1) name equal to the query; 2) every word is a whole tag ("corazon"
/// is a tag of both ❤️ and 💔); 3) the name starts with the query; 4) the name contains the first
/// word; 5) the rest. Within each bucket: first the recently used ones (`recent`), then the most
/// used overall (`POPULAR`), then the shortest name and, finally, the Unicode order.
pub fn search(
    query: &str,
    max_version: f32,
    limit: usize,
    recent: &[String],
) -> Vec<&'static Emoji> {
    let words: Vec<String> = fold(query).split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return vec![];
    }
    let q = words.join(" ");
    let mut hits: Vec<(Rank, &Emoji)> = all()
        .iter()
        .filter(|e| e.version <= max_version && words.iter().all(|w| e.terms.contains(w.as_str())))
        .map(|e| {
            let label = fold(e.label());
            let exact_tags = words
                .iter()
                .all(|w| e.terms.split_whitespace().any(|t| t == w));
            let bucket = if label == q {
                0
            } else if exact_tags {
                1
            } else if label.starts_with(&q) {
                2
            } else if label.contains(&words[0]) {
                3
            } else {
                4
            };
            let recency = recent
                .iter()
                .position(|r| r == e.base)
                .unwrap_or(usize::MAX);
            (
                (bucket, recency, popularity(e.base), label.chars().count()),
                e,
            )
        })
        .collect();
    hits.sort_by_key(|(k, _)| *k); // stable: equal keys keep the Unicode order
    hits.into_iter().take(limit).map(|(_, e)| e).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_accents() {
        assert_eq!(fold("Corazón Ñandú Pingüino"), "corazon nandu pinguino");
    }

    #[test]
    fn data_loaded_and_groups_not_empty() {
        assert!(all().len() > 1500);
        for (g, _, name) in GROUPS {
            assert!(!by_group(g, 15.1).is_empty(), "empty group: {name}");
        }
    }

    #[test]
    fn english_names() {
        assert!(all().iter().all(|e| !e.label_en.is_empty()));
        assert_eq!(find("❤️").map(|e| e.label_en), Some("red heart"));
        assert_eq!(find("❤️").map(|e| e.label_es), Some("corazón rojo"));
    }

    #[test]
    fn searches_in_spanish_and_english() {
        assert_eq!(search("taco", 15.1, 10, &[])[0].base, "🌮");
        assert_eq!(search("Taco", 15.1, 10, &[])[0].base, "🌮");
        assert!(
            search("corazon", 15.1, 50, &[])
                .iter()
                .any(|e| e.base == "❤️")
        );
        assert!(
            search("thumbs up", 15.1, 10, &[])
                .iter()
                .any(|e| e.base == "👍")
        );
        assert!(search("", 15.1, 10, &[]).is_empty());
    }

    #[test]
    fn respects_the_maximum_version() {
        assert!(
            search("cara", 1.0, 500, &[])
                .iter()
                .all(|e| e.version <= 1.0)
        );
    }

    #[test]
    fn ranking_heart_and_popular() {
        // 6.8: "corazon" is an exact tag of both ❤️ and 💔; the most used one wins.
        assert_eq!(search("corazon", 15.1, 10, &[])[0].base, "❤️");
        assert_eq!(search("corazón", 15.1, 10, &[])[0].base, "❤️");
        assert_eq!(search("heart", 15.1, 10, &[])[0].base, "❤️");
        assert_eq!(search("pulgar", 15.1, 10, &[])[0].base, "👍");
        assert_eq!(search("fuego", 15.1, 10, &[])[0].base, "🔥");
    }

    #[test]
    fn exact_tag_before_prefix() {
        // "rojo" is a whole tag of ❤️; "corazón rojo" doesn't start with "rojo" but beats those
        // that only contain it as part of another word.
        let r = search("rojo", 15.1, 30, &[]);
        assert!(r.iter().position(|e| e.base == "❤️").unwrap() < 10);
    }

    #[test]
    fn recent_ones_move_up() {
        let recent = vec!["💔".to_string()];
        assert_eq!(search("corazon", 15.1, 10, &recent)[0].base, "💔");
    }

    #[test]
    fn skin_tones() {
        let up = find("👍").unwrap();
        assert_eq!(up.with_tone(0), "👍");
        assert_eq!(up.with_tone(3), "👍🏽");
        assert_eq!(find("🌮").unwrap().with_tone(3), "🌮");
    }
}
