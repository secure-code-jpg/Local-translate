#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
}

impl Language {
    const fn new(code: &'static str, name: &'static str) -> Self {
        Self { code, name }
    }

    pub fn matches(self, query: &str) -> bool {
        let query = query.as_bytes();
        query.is_empty()
            || [self.name, self.code].iter().any(|label| {
                label
                    .as_bytes()
                    .windows(query.len())
                    .any(|part| part.eq_ignore_ascii_case(query))
            })
    }
}

pub const ENGLISH: Language = Language::new("en", "English");
pub const DUTCH: Language = Language::new("nl", "Dutch");
pub const GERMAN: Language = Language::new("de", "German");

// Firefox desktop models with both English directions packaged.
pub const LANGUAGES: [Language; 31] = [
    Language::new("ar", "Arabic"),
    Language::new("bn", "Bengali"),
    Language::new("zh", "Chinese (Simplified)"),
    Language::new("cs", "Czech"),
    DUTCH,
    ENGLISH,
    Language::new("tl", "Filipino"),
    Language::new("fr", "French"),
    GERMAN,
    Language::new("gu", "Gujarati"),
    Language::new("he", "Hebrew"),
    Language::new("hi", "Hindi"),
    Language::new("id", "Indonesian"),
    Language::new("it", "Italian"),
    Language::new("ja", "Japanese"),
    Language::new("ko", "Korean"),
    Language::new("ms", "Malay"),
    Language::new("mr", "Marathi"),
    Language::new("fa", "Persian"),
    Language::new("pl", "Polish"),
    Language::new("pt", "Portuguese"),
    Language::new("ru", "Russian"),
    Language::new("es", "Spanish"),
    Language::new("ta", "Tamil"),
    Language::new("te", "Telugu"),
    Language::new("th", "Thai"),
    Language::new("tr", "Turkish"),
    Language::new("uk", "Ukrainian"),
    Language::new("ur", "Urdu"),
    Language::new("ug", "Uyghur"),
    Language::new("vi", "Vietnamese"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn registry_matches_the_model_language_ids() {
        let registry = include_str!("../tools/firefox-models.lock");
        let codes: BTreeSet<_> = LANGUAGES.iter().map(|language| language.code).collect();
        assert_eq!(codes.len(), LANGUAGES.len());
        for code in codes.into_iter().filter(|code| *code != "en") {
            for pair in [format!("{code}-en"), format!("en-{code}")] {
                assert!(registry.contains(&format!(" {pair}/model ")), "{pair}");
            }
        }
        assert!(DUTCH.matches("NL"));
    }
}
