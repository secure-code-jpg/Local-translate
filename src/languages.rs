#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
    pub model_name: &'static str,
}

impl Language {
    const fn new(code: &'static str, name: &'static str) -> Self {
        Self {
            code,
            name,
            model_name: name,
        }
    }

    pub fn matches(self, query: &str) -> bool {
        let query = query.as_bytes();
        query.is_empty()
            || [self.name, self.code, self.model_name].iter().any(|label| {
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

// Language identifiers and prompt names come from the pinned Hy-MT2 model card.
pub const LANGUAGES: [Language; 38] = [
    Language::new("ar", "Arabic"),
    Language::new("bn", "Bengali"),
    Language::new("my", "Burmese"),
    Language::new("yue", "Cantonese"),
    Language {
        code: "zh",
        name: "Chinese (Simplified)",
        model_name: "Chinese",
    },
    Language {
        code: "zh-Hant",
        name: "Chinese (Traditional)",
        model_name: "Traditional Chinese",
    },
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
    Language::new("kk", "Kazakh"),
    Language::new("km", "Khmer"),
    Language::new("ko", "Korean"),
    Language::new("ms", "Malay"),
    Language::new("mr", "Marathi"),
    Language::new("mn", "Mongolian"),
    Language::new("fa", "Persian"),
    Language::new("pl", "Polish"),
    Language::new("pt", "Portuguese"),
    Language::new("ru", "Russian"),
    Language::new("es", "Spanish"),
    Language::new("ta", "Tamil"),
    Language::new("te", "Telugu"),
    Language::new("th", "Thai"),
    Language::new("bo", "Tibetan"),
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
        let expected = [
            "ar", "bn", "my", "yue", "zh", "zh-Hant", "cs", "nl", "en", "tl", "fr", "de", "gu",
            "he", "hi", "id", "it", "ja", "kk", "km", "ko", "ms", "mr", "mn", "fa", "pl", "pt",
            "ru", "es", "ta", "te", "th", "bo", "tr", "uk", "ur", "ug", "vi",
        ];
        let codes: BTreeSet<_> = LANGUAGES.iter().map(|language| language.code).collect();
        assert_eq!(codes.len(), LANGUAGES.len());
        assert_eq!(codes, BTreeSet::from(expected));
        let traditional = LANGUAGES[5];
        assert_eq!(traditional.model_name, "Traditional Chinese");
        assert!(traditional.matches("ZH-hant"));
        assert!(traditional.matches("Traditional Chinese"));
    }
}
