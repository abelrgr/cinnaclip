//! Datos de emoji (Unicode/CLDR vía emojibase), con nombres y búsqueda en español e inglés.
use std::sync::OnceLock;

static DATA: &str = include_str!("../data/emoji.tsv");

pub struct Emoji {
    pub group: u8,
    pub version: f32,
    pub base: &'static str,
    pub skins: Vec<&'static str>,
    /// Nombre en español y en inglés (si los datos no traen el inglés, el español).
    pub label_es: &'static str,
    pub label_en: &'static str,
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
    /// Nombre en el idioma de la interfaz.
    pub fn label(&self) -> &'static str {
        match crate::i18n::current() {
            crate::i18n::Lang::Es => self.label_es,
            crate::i18n::Lang::En => self.label_en,
        }
    }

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

/// Los emoji más usados, según la lista de frecuencia de Unicode (2021), en orden. Desempata
/// la búsqueda: con "corazón" sale ❤️ antes que 💔, aunque los datos traigan 💔 primero.
const POPULAR: &[&str] = &[
    "😂", "❤️", "🤣", "👍", "😭", "🙏", "😘", "🥰", "😍", "😊", "🎉", "😁", "💕", "🥺", "😅", "🔥",
    "☺️", "🤦", "♥️", "🤷", "🙄", "😆", "🤗", "😉", "🎂", "🤔", "👏", "🙂", "😳", "🥳", "😎", "👌",
    "💜", "😔", "💪", "✨", "💖", "👀", "😋", "😏", "😢", "👉", "💗", "😩", "💯", "🌹", "💞", "🎈",
    "💙", "😃", "😡", "💐", "😜", "🙈", "🤞", "😄", "🤤", "🙌", "🤪", "❣️", "😀", "💋", "💀", "👇",
    "💔", "😌", "💓", "🤩", "🙃", "😬", "😱", "😴", "🤭", "😐", "🌞", "😒", "😇", "🌸", "😈", "🎶",
];

/// Clave de orden de un resultado: (grupo de coincidencia, posición en recientes, popularidad,
/// largo del nombre). Menor = antes.
type Rank = (u8, usize, usize, usize);

fn popularity(base: &str) -> usize {
    POPULAR
        .iter()
        .position(|p| *p == base)
        .unwrap_or(POPULAR.len())
}

/// Busca emoji. Orden (6.8): 1) nombre igual a la búsqueda; 2) cada palabra es una etiqueta
/// completa ("corazon" es etiqueta de ❤️ y de 💔); 3) el nombre empieza por la búsqueda;
/// 4) el nombre contiene la primera palabra; 5) el resto. Dentro de cada grupo: primero los
/// usados hace poco (`recent`), luego los más usados en general (`POPULAR`), luego el nombre más
/// corto y, al final, el orden de Unicode.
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
    hits.sort_by_key(|(k, _)| *k); // estable: a igual clave se respeta el orden Unicode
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
    fn nombres_en_ingles() {
        assert!(all().iter().all(|e| !e.label_en.is_empty()));
        assert_eq!(find("❤️").map(|e| e.label_en), Some("red heart"));
        assert_eq!(find("❤️").map(|e| e.label_es), Some("corazón rojo"));
    }

    #[test]
    fn busca_en_espanol_e_ingles() {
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
    fn respeta_la_version_maxima() {
        assert!(
            search("cara", 1.0, 500, &[])
                .iter()
                .all(|e| e.version <= 1.0)
        );
    }

    #[test]
    fn ranking_corazon_y_populares() {
        // 6.8: "corazon" es etiqueta exacta de ❤️ y de 💔; gana el más usado.
        assert_eq!(search("corazon", 15.1, 10, &[])[0].base, "❤️");
        assert_eq!(search("corazón", 15.1, 10, &[])[0].base, "❤️");
        assert_eq!(search("heart", 15.1, 10, &[])[0].base, "❤️");
        assert_eq!(search("pulgar", 15.1, 10, &[])[0].base, "👍");
        assert_eq!(search("fuego", 15.1, 10, &[])[0].base, "🔥");
    }

    #[test]
    fn etiqueta_exacta_antes_que_prefijo() {
        // "rojo" es etiqueta completa de ❤️; "corazón rojo" no empieza por "rojo" pero gana a
        // los que solo lo contienen como parte de otra palabra.
        let r = search("rojo", 15.1, 30, &[]);
        assert!(r.iter().position(|e| e.base == "❤️").unwrap() < 10);
    }

    #[test]
    fn los_recientes_suben() {
        let recent = vec!["💔".to_string()];
        assert_eq!(search("corazon", 15.1, 10, &recent)[0].base, "💔");
    }

    #[test]
    fn tonos_de_piel() {
        let up = find("👍").unwrap();
        assert_eq!(up.with_tone(0), "👍");
        assert_eq!(up.with_tone(3), "👍🏽");
        assert_eq!(find("🌮").unwrap().with_tone(3), "🌮");
    }
}
