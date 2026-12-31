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

pub fn detect(text: &str) -> Option<Language> {
    use whatlang::Lang::*;

    // Let the detector recognize unsupported languages too, so they don't
    // get forced into one of the installed models.
    let info = whatlang::detect(text)?;
    if !info.is_reliable() {
        return None;
    }
    let code = match info.lang() {
        Ara => "ar",
        Ben => "bn",
        Cmn => "zh",
        Ces => "cs",
        Nld => "nl",
        Eng => "en",
        Tgl => "tl",
        Fra => "fr",
        Deu => "de",
        Guj => "gu",
        Heb => "he",
        Hin => "hi",
        Ind => "id",
        Ita => "it",
        Jpn => "ja",
        Kor => "ko",
        Mar => "mr",
        Pes => "fa",
        Pol => "pl",
        Por => "pt",
        Rus => "ru",
        Spa => "es",
        Tam => "ta",
        Tel => "te",
        Tha => "th",
        Tur => "tr",
        Ukr => "uk",
        Urd => "ur",
        Vie => "vi",
        _ => return None,
    };
    LANGUAGES
        .iter()
        .copied()
        .find(|language| language.code == code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn detection_resolves_only_known_models() {
        assert_eq!(
            detect("De trein naar Utrecht vertrekt over vijf minuten van het tweede perron."),
            Some(DUTCH)
        );
        assert_eq!(
            detect("This is a sentence written in English for the language detector."),
            Some(ENGLISH)
        );
        assert_eq!(detect("123..."), None);
    }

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
