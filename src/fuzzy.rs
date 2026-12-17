//! Búsqueda en el historial con `nucleo-matcher` (el motor de Helix). Dos modos
//! (`search_mode`): por letras (6.5, "glphus" encuentra "glyphous") o por palabras (cada palabra
//! tiene que estar tal cual). En los dos, "cafe" encuentra "café". Puro, sin GTK.
//! El modo por palabras no usa nucleo: su búsqueda por subcadena (0.3.1) falla en textos con
//! tildes ("leche" no aparece en "Un Café con Leche").
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

/// Cuánto de cada texto se mira: los textos enormes no hacen lenta la búsqueda.
const MAX_CHARS: usize = 4000;

/// Índices de los textos que coinciden con `query`, del mejor al peor. A igual puntaje se respeta
/// el orden de entrada (el historial viene del más reciente al más antiguo). Con `by_words`, cada
/// palabra de la búsqueda tiene que aparecer seguida (en cualquier orden); si no, basta con sus
/// letras en orden (y vale la sintaxis de nucleo: `'palabra`, `^inicio`, `fin$`, `!excluir`).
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

/// Por palabras: cada palabra, sin mayúsculas ni tildes, tiene que estar en el texto (también
/// dentro de otra: "glyph" en "glyphous"). Se conserva el orden del historial (lo más reciente).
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
    fn letras_en_orden_aunque_falten_otras() {
        let t = ["https://github.com/supSugam/glyphous", "otra cosa", "glosa"];
        assert_eq!(rank("glphus", &t, false), vec![0]);
    }

    #[test]
    fn sin_tildes_ni_mayusculas() {
        let t = ["Un Café con Leche", "nada"];
        assert_eq!(rank("cafe con", &t, false), vec![0]);
        assert_eq!(rank("CAFÉ", &t, false), vec![0]);
    }

    #[test]
    fn lo_exacto_antes_que_lo_disperso() {
        let t = ["c_a_s_a_ en desorden", "mi casa"];
        assert_eq!(rank("casa", &t, false)[0], 1);
    }

    #[test]
    fn empate_respeta_lo_mas_reciente() {
        let t = ["hola 1", "hola 2"];
        assert_eq!(rank("hola", &t, false), vec![0, 1]);
    }

    #[test]
    fn vacio_devuelve_todo_y_textos_largos_no_rompen() {
        assert_eq!(rank("  ", &["a", "b"], false), vec![0, 1]);
        let largo = "ñ".repeat(10_000) + "aguja";
        assert!(
            rank("aguja", &[largo], false).is_empty(),
            "solo se miran los primeros 4000 caracteres"
        );
    }

    #[test]
    fn varias_palabras_en_cualquier_orden() {
        let t = ["fn main() { println!() }", "main"];
        assert_eq!(rank("println main", &t, false), vec![0]);
    }

    #[test]
    fn por_palabras_no_acepta_letras_sueltas() {
        let t = [
            "https://github.com/supSugam/glyphous",
            "glphus exacto",
            "Un Café con Leche",
        ];
        assert_eq!(rank("glphus", &t, true), vec![1]);
        assert_eq!(
            rank("leche cafe", &t, true),
            vec![2],
            "en cualquier orden y sin tildes"
        );
        assert_eq!(
            rank("glyph", &t, true),
            vec![0],
            "parte de una palabra también vale"
        );
        assert!(
            rank("'glphus", &t, true).is_empty(),
            "sin sintaxis especial"
        );
    }
}
