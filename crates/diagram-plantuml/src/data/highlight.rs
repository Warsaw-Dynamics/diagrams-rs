//! Which rows of a data diagram are marked. Follows PlantUML MIT yaml.Highlighted.
//! Copyright 2009-2024 Arnaud Roques.

/// `"address" / "*" / "city" <<important>>`
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Highlight<'p> {
    /// From here down; `*` is any key and `**` any number of keys.
    path: Vec<&'p str>,
    pub stereotype: Option<&'p str>,
}

pub(super) fn read(text: &str) -> Highlight<'_> {
    let (path, stereotype) = match text.split_once("<<") {
        Some((path, rest)) => (path, rest.split_once(">>").map(|(name, _)| name.trim())),
        None => (text, None),
    };
    Highlight {
        path: path.split('/').map(remove_quotes).collect(),
        stereotype,
    }
}

fn remove_quotes(key: &str) -> &str {
    let key = key.trim();
    let inside = key.strip_prefix('"').and_then(|key| key.strip_suffix('"'));
    inside.unwrap_or(key)
}

impl Highlight<'_> {
    pub fn marks(&self, key: &str) -> bool {
        match self.path.as_slice() {
            [last] => *last == key,
            ["**", last] => *last == key,
            _ => false,
        }
    }

    /// What is left of it for the values below `key`.
    pub fn below(&self, key: &str) -> Option<Self> {
        let [first, rest @ ..] = self.path.as_slice() else {
            return None;
        };
        let path = match *first {
            _ if rest.is_empty() => return None,
            "**" => self.path.clone(),
            "*" => rest.to_vec(),
            first if first == key => rest.to_vec(),
            _ => return None,
        };
        Some(Self {
            path,
            ..self.clone()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_mark_keys_by_their_path() {
        for (text, path, expected) in [
            ("\"a\"", &["a"][..], true),
            ("\"a\" / \"b c\" <<x>>", &["a", "b c"], true),
            ("a / b", &["b"], false),
            ("a / * / c", &["a", "7", "c"], true),
            ("** / c", &["a", "b", "c"], true),
            ("** / c", &["a", "b"], false),
        ] {
            // given
            let whole = read(text);
            let (last, above) = path.split_last().unwrap();
            // when
            let highlight = above
                .iter()
                .try_fold(whole, |highlight, key| highlight.below(key));
            // then
            let marks = highlight.is_some_and(|highlight| highlight.marks(last));
            assert_eq!(marks, expected, "{text} {path:?}");
        }
        assert_eq!(read("a <<x y>>").stereotype, Some("x y"));
    }
}
