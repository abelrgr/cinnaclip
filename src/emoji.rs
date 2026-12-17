//! Datos de emoji (Unicode/CLDR vía emojibase), con nombres y búsqueda en español e inglés.
use std::sync::OnceLock;

static DATA: &str = include_str!("../data/emoji.tsv");

pub struct Emoji {
    pub group: u8,
    pub version: f32,
    pub base: &'static str,
    pub skins: Vec<&'static str>,
    pub label: &'static str,
    /// Términos de búsqueda ya normalizados (minúsculas, sin tildes).
    pub terms: String,
}

/// (id de grupo, icono, nombre)
pub const GROUPS: [(u8, &str, &str); 9] = [
    (0, "😀", "Caritas y emociones"),
    (1, "👋", "Personas y cuerpo"),
    (3, "🐻", "Animales y naturaleza"),
    (4, "🍔", "Comida y bebida"),
    (5, "✈️", "Viajes y lugares"),
    (6, "⚽", "Actividades"),
    (7, "💡", "Objetos"),
    (8, "🔣", "Símbolos"),
    (9, "🏁", "Banderas"),
];

pub const TONES: [&str; 6] = ["✋", "✋🏻", "✋🏼", "✋🏽", "✋🏾", "✋🏿"];

/// Minúsculas y sin diacríticos, para que "corazon" encuentre "corazón".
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
                let label = f.next()?;
                let terms = fold(f.next().unwrap_or(""));
                Some(Emoji {
                    group,
                    version,
                    base,
                    skins,
                    label,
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
    /// Variante con el tono de piel elegido (si el emoji lo admite).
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

pub fn search(query: &str, max_version: f32, limit: usize) -> Vec<&'static Emoji> {
    let words: Vec<String> = fold(query).split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return vec![];
    }
    let mut hits: Vec<(usize, &Emoji)> = all()
        .iter()
        .filter(|e| e.version <= max_version && words.iter().all(|w| e.terms.contains(w.as_str())))
        .map(|e| {
            // Mejor puntuación si el nombre empieza con la búsqueda.
            let label = fold(e.label);
            let q = words.join(" ");
            let score = if label == q {
                0
            } else if label.starts_with(&q) {
                1 + label.len()
            } else if label.contains(&words[0]) {
                1000 + label.len()
            } else {
                2000
            };
            (score, e)
        })
        .collect();
    hits.sort_by_key(|(s, _)| *s); // estable: a igual puntaje se respeta el orden Unicode
    hits.into_iter().take(limit).map(|(_, e)| e).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_tildes() {
        assert_eq!(fold("Corazón Ñandú Pingüino"), "corazon nandu pinguino");
    }

    #[test]
    fn datos_cargados_y_grupos_no_vacios() {
        assert!(all().len() > 1500);
        for (g, _, name) in GROUPS {
            assert!(!by_group(g, 15.1).is_empty(), "grupo vacío: {name}");
        }
    }

    #[test]
    fn busca_en_espanol_e_ingles() {
        assert_eq!(search("taco", 15.1, 10)[0].base, "🌮");
        assert_eq!(search("Taco", 15.1, 10)[0].base, "🌮");
        assert!(search("corazon", 15.1, 50).iter().any(|e| e.base == "❤️"));
        assert!(search("thumbs up", 15.1, 10).iter().any(|e| e.base == "👍"));
        assert!(search("", 15.1, 10).is_empty());
    }

    #[test]
    fn respeta_la_version_maxima() {
        assert!(search("cara", 1.0, 500).iter().all(|e| e.version <= 1.0));
    }

    #[test]
    fn tonos_de_piel() {
        let up = find("👍").unwrap();
        assert_eq!(up.with_tone(0), "👍");
        assert_eq!(up.with_tone(3), "👍🏽");
        assert_eq!(find("🌮").unwrap().with_tone(3), "🌮");
    }
}
