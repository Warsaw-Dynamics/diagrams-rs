//! Words for the classes of regular expressions. From PlantUML MIT i18n_*.properties.
//! Copyright 2009-2024 Arnaud Roques.

const CLASSES: [&str; 9] = ["\\b", "\\B", "\\d", "\\D", "\\w", "\\W", "\\s", "\\S", "."];

type Table = [&'static str; 9];

const LANGUAGES: [(&str, Table); 7] = [
    (
        "en",
        [
            "WordBoundary",
            "NonWordBoundary",
            "Digit",
            "NonDigit",
            "Word",
            "NonWord",
            "Whitespace",
            "NonWhitespace",
            "AnyChar",
        ],
    ),
    (
        "de",
        [
            "WortGrenze",
            "NichtWortGrenze",
            "Ziffer",
            "KeineZiffer",
            "Wort",
            "NichtWort",
            "Leerzeichen",
            "KeinLeerzeichen",
            "BeliebigesZeichen",
        ],
    ),
    (
        "fr",
        [
            "LimiteMot",
            "NonLimiteMot",
            "Chiffre",
            "NonChiffre",
            "Mot",
            "NonMot",
            "EspaceBlanc",
            "NonEspaceBlanc",
            "ToutCaractère",
        ],
    ),
    (
        "ja",
        [
            "単語境界",
            "非単語境界",
            "数字",
            "非数字",
            "単語",
            "非単語",
            "空白文字",
            "非空白文字",
            "任意文字",
        ],
    ),
    (
        "ko",
        [
            "단어경계",
            "비단어경계",
            "숫자",
            "비숫자",
            "단어",
            "비단어",
            "공백문자",
            "비공백문자",
            "임의문자",
        ],
    ),
    (
        "zh_cn",
        [
            "单词边界",
            "非单词边界",
            "数字",
            "非数字",
            "单词",
            "非单词",
            "空白字符",
            "非空白字符",
            "任意字符",
        ],
    ),
    (
        "zh_tw",
        [
            "單詞邊界",
            "非單詞邊界",
            "數字",
            "非數字",
            "單詞",
            "非單詞",
            "空白字元",
            "非空白字元",
            "任意字元",
        ],
    ),
];

/// Nothing is translated unless the diagram asks for it.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Names(Option<&'static Table>);

/// Reads `!option useDescriptiveNames true` and `!option language de`.
pub(super) fn find(options: &[(String, String)]) -> Names {
    let get = |name: &str| {
        let mut options = options.iter().rev();
        options
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    };
    if get("useDescriptiveNames").is_none_or(|value| !value.eq_ignore_ascii_case("true")) {
        return Names(None);
    }
    let language = get("language")
        .unwrap_or("en")
        .to_lowercase()
        .replace('-', "_");
    let is_near = |(code, _): &&(&str, Table)| *code == language || language.starts_with(code);
    let (_, table) = LANGUAGES.iter().find(is_near).unwrap_or(&LANGUAGES[0]);
    Names(Some(table))
}

impl Names {
    pub fn translate(&self, text: &str) -> Option<&'static str> {
        let index = CLASSES.iter().position(|class| *class == text)?;
        self.0.map(|table| table[index])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_name_classes_only_when_asked() {
        for (options, expected) in [
            (vec![], None),
            (vec![("useDescriptiveNames", "false")], None),
            (vec![("useDescriptiveNames", "true")], Some("Digit")),
            (
                vec![("useDescriptiveNames", "true"), ("language", "de")],
                Some("Ziffer"),
            ),
            (
                vec![("useDescriptiveNames", "true"), ("language", "xx")],
                Some("Digit"),
            ),
        ] {
            // given
            let options: Vec<_> = options
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect();
            // when
            let names = find(&options);
            // then
            assert_eq!(names.translate("\\d"), expected, "{options:?}");
            assert_eq!(names.translate("d"), None);
        }
    }
}
