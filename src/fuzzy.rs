//! History search with `nucleo-matcher` (Helix's engine). Two modes (`search_mode`): by letters
//! (6.5, "glphus" finds "glyphous") or by words (each word has to appear as is). In both, "cafe"
//! finds "café". Pure, no GTK. The word mode doesn't use nucleo: its substring search (0.3.1) fails
//! on texts with accents ("leche" is not found in "Un Café con Leche").
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

/// How much of each text is looked at: huge texts don't slow the search down.
const MAX_CHARS: usize = 4000;

/// Indices of the texts that match `query`, best to worst. Equal scores keep the input order (the
/// history comes newest to oldest). With `by_words`, each word of the query has to appear in one
/// piece (in any order); otherwise its letters in order are enough (and nucleo's syntax works:
/// `'word`, `^start`, `end$`, `!exclude`).
pub fn rank<S: AsRef<str>>(query: &str, texts: &[S], by_words: bool) -> Vec<usize> {
    let q = query.trim();
    if q.is_empty() {
        return (0..texts.len()).collect();
    }
    if by_words {
        return by_words_rank(q, texts);
    }
    let pattern = Pattern::parse(q, CaseMatching::Ignore, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = Vec::new();
    let mut hits: Vec<(u32, usize)> = texts
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let t = t.as_ref();
            let t = match t.char_indices().nth(MAX_CHARS) {
                Some((cut, _)) => &t[..cut],
                None => t,
            };
            pattern
                .score(Utf32Str::new(t, &mut buf), &mut matcher)
                .map(|s| (s, i))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().map(|(_, i)| i).collect()
}

/// By words: each word, ignoring case and accents, has to be in the text (also inside another one:
/// "glyph" in "glyphous"). The history order is kept (newest first).
fn by_words_rank<S: AsRef<str>>(query: &str, texts: &[S]) -> Vec<usize> {
    let words: Vec<String> = crate::emoji::fold(query)
        .split_whitespace()
        .map(String::from)
        .collect();
    texts
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            let t = t.as_ref();
            let t = match t.char_indices().nth(MAX_CHARS) {
                Some((cut, _)) => &t[..cut],
                None => t,
            };
            let t = crate::emoji::fold(t);
            words.iter().all(|w| t.contains(w.as_str()))
        })
        .map(|(i, _)| i)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_in_order_even_if_others_are_missing() {
        let t = [
            "https://github.com/supSugam/glyphous",
            "something else",
            "gloss",
        ];
        assert_eq!(rank("glphus", &t, false), vec![0]);
    }

    #[test]
    fn ignores_accents_and_case() {
        let t = ["Un Café con Leche", "nothing"];
        assert_eq!(rank("cafe con", &t, false), vec![0]);
        assert_eq!(rank("CAFÉ", &t, false), vec![0]);
    }

    #[test]
    fn exact_before_scattered() {
        let t = ["h_o_m_e_ scattered", "my home"];
        assert_eq!(rank("home", &t, false)[0], 1);
    }

    #[test]
    fn ties_keep_the_newest_first() {
        let t = ["hello 1", "hello 2"];
        assert_eq!(rank("hello", &t, false), vec![0, 1]);
    }

    #[test]
    fn empty_returns_all_and_long_texts_do_not_break() {
        assert_eq!(rank("  ", &["a", "b"], false), vec![0, 1]);
        let long = "ñ".repeat(10_000) + "needle";
        assert!(
            rank("needle", &[long], false).is_empty(),
            "only the first 4000 characters are looked at"
        );
    }

    #[test]
    fn several_words_in_any_order() {
        let t = ["fn main() { println!() }", "main"];
        assert_eq!(rank("println main", &t, false), vec![0]);
    }

    #[test]
    fn by_words_rejects_scattered_letters() {
        let t = [
            "https://github.com/supSugam/glyphous",
            "exact glphus",
            "Un Café con Leche",
        ];
        assert_eq!(rank("glphus", &t, true), vec![1]);
        assert_eq!(
            rank("leche cafe", &t, true),
            vec![2],
            "in any order and without accents"
        );
        assert_eq!(rank("glyph", &t, true), vec![0], "part of a word works too");
        assert!(rank("'glphus", &t, true).is_empty(), "no special syntax");
    }
}
