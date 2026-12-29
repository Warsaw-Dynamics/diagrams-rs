//! Library files that come with the engine: themes, and C4-PlantUML. Licences: THIRD-PARTY-NOTICES.md.
//! Based on PlantUML MIT ThemeUtils. Copyright 2009-2024 Arnaud Roques.
use super::style::Sprite;
use crate::{IncludeRequest, IncludeResolver, IncludedSource, Includes};

const THEMES: [(&str, &str); 36] = [
    (
        "amiga",
        include_str!("library/themes/puml-theme-amiga.puml"),
    ),
    (
        "aws-orange",
        include_str!("library/themes/puml-theme-aws-orange.puml"),
    ),
    (
        "black-knight",
        include_str!("library/themes/puml-theme-black-knight.puml"),
    ),
    (
        "bluegray",
        include_str!("library/themes/puml-theme-bluegray.puml"),
    ),
    (
        "cerulean",
        include_str!("library/themes/puml-theme-cerulean.puml"),
    ),
    (
        "cerulean-outline",
        include_str!("library/themes/puml-theme-cerulean-outline.puml"),
    ),
    (
        "cloudscape-design",
        include_str!("library/themes/puml-theme-cloudscape-design.puml"),
    ),
    (
        "cyborg",
        include_str!("library/themes/puml-theme-cyborg.puml"),
    ),
    (
        "cyborg-outline",
        include_str!("library/themes/puml-theme-cyborg-outline.puml"),
    ),
    (
        "hacker",
        include_str!("library/themes/puml-theme-hacker.puml"),
    ),
    (
        "lightgray",
        include_str!("library/themes/puml-theme-lightgray.puml"),
    ),
    ("mars", include_str!("library/themes/puml-theme-mars.puml")),
    (
        "materia",
        include_str!("library/themes/puml-theme-materia.puml"),
    ),
    (
        "materia-outline",
        include_str!("library/themes/puml-theme-materia-outline.puml"),
    ),
    (
        "metal",
        include_str!("library/themes/puml-theme-metal.puml"),
    ),
    (
        "minty",
        include_str!("library/themes/puml-theme-minty.puml"),
    ),
    (
        "plain",
        include_str!("library/themes/puml-theme-plain.puml"),
    ),
    (
        "reddress-darkblue",
        include_str!("library/themes/puml-theme-reddress-darkblue.puml"),
    ),
    (
        "reddress-darkgreen",
        include_str!("library/themes/puml-theme-reddress-darkgreen.puml"),
    ),
    (
        "reddress-darkorange",
        include_str!("library/themes/puml-theme-reddress-darkorange.puml"),
    ),
    (
        "reddress-darkred",
        include_str!("library/themes/puml-theme-reddress-darkred.puml"),
    ),
    (
        "reddress-lightblue",
        include_str!("library/themes/puml-theme-reddress-lightblue.puml"),
    ),
    (
        "reddress-lightgreen",
        include_str!("library/themes/puml-theme-reddress-lightgreen.puml"),
    ),
    (
        "reddress-lightorange",
        include_str!("library/themes/puml-theme-reddress-lightorange.puml"),
    ),
    (
        "reddress-lightred",
        include_str!("library/themes/puml-theme-reddress-lightred.puml"),
    ),
    (
        "sandstone",
        include_str!("library/themes/puml-theme-sandstone.puml"),
    ),
    (
        "silver",
        include_str!("library/themes/puml-theme-silver.puml"),
    ),
    (
        "sketchy",
        include_str!("library/themes/puml-theme-sketchy.puml"),
    ),
    (
        "sketchy-outline",
        include_str!("library/themes/puml-theme-sketchy-outline.puml"),
    ),
    (
        "spacelab",
        include_str!("library/themes/puml-theme-spacelab.puml"),
    ),
    (
        "spacelab-white",
        include_str!("library/themes/puml-theme-spacelab-white.puml"),
    ),
    (
        "superhero",
        include_str!("library/themes/puml-theme-superhero.puml"),
    ),
    (
        "superhero-outline",
        include_str!("library/themes/puml-theme-superhero-outline.puml"),
    ),
    ("toy", include_str!("library/themes/puml-theme-toy.puml")),
    (
        "united",
        include_str!("library/themes/puml-theme-united.puml"),
    ),
    (
        "vibrant",
        include_str!("library/themes/puml-theme-vibrant.puml"),
    ),
];

/// Paths in `<C4/...>`, in lower case and without `.puml`.
const C4: [(&str, &str); 31] = [
    ("c4", include_str!("library/c4/C4.puml")),
    ("c4_component", include_str!("library/c4/C4_Component.puml")),
    ("c4_container", include_str!("library/c4/C4_Container.puml")),
    ("c4_context", include_str!("library/c4/C4_Context.puml")),
    (
        "c4_deployment",
        include_str!("library/c4/C4_Deployment.puml"),
    ),
    ("c4_dynamic", include_str!("library/c4/C4_Dynamic.puml")),
    ("c4_sequence", include_str!("library/c4/C4_Sequence.puml")),
    (
        "themes/puml-theme-c4language_chinese",
        include_str!("library/c4/themes/puml-theme-C4Language_chinese.puml"),
    ),
    (
        "themes/puml-theme-c4language_danish",
        include_str!("library/c4/themes/puml-theme-C4Language_danish.puml"),
    ),
    (
        "themes/puml-theme-c4language_dutch",
        include_str!("library/c4/themes/puml-theme-C4Language_dutch.puml"),
    ),
    (
        "themes/puml-theme-c4language_english",
        include_str!("library/c4/themes/puml-theme-C4Language_english.puml"),
    ),
    (
        "themes/puml-theme-c4language_french",
        include_str!("library/c4/themes/puml-theme-C4Language_french.puml"),
    ),
    (
        "themes/puml-theme-c4language_german",
        include_str!("library/c4/themes/puml-theme-C4Language_german.puml"),
    ),
    (
        "themes/puml-theme-c4language_italian",
        include_str!("library/c4/themes/puml-theme-C4Language_italian.puml"),
    ),
    (
        "themes/puml-theme-c4language_japanese",
        include_str!("library/c4/themes/puml-theme-C4Language_japanese.puml"),
    ),
    (
        "themes/puml-theme-c4language_korean",
        include_str!("library/c4/themes/puml-theme-C4Language_korean.puml"),
    ),
    (
        "themes/puml-theme-c4language_portuguese",
        include_str!("library/c4/themes/puml-theme-C4Language_portuguese.puml"),
    ),
    (
        "themes/puml-theme-c4language_russian",
        include_str!("library/c4/themes/puml-theme-C4Language_russian.puml"),
    ),
    (
        "themes/puml-theme-c4language_spanish",
        include_str!("library/c4/themes/puml-theme-C4Language_spanish.puml"),
    ),
    (
        "themes/puml-theme-c4language_ukrainian",
        include_str!("library/c4/themes/puml-theme-C4Language_ukrainian.puml"),
    ),
    (
        "themes/puml-theme-c4_blue",
        include_str!("library/c4/themes/puml-theme-C4_blue.puml"),
    ),
    (
        "themes/puml-theme-c4_blue_new",
        include_str!("library/c4/themes/puml-theme-C4_blue_new.puml"),
    ),
    (
        "themes/puml-theme-c4_brown",
        include_str!("library/c4/themes/puml-theme-C4_brown.puml"),
    ),
    (
        "themes/puml-theme-c4_brown_new",
        include_str!("library/c4/themes/puml-theme-C4_brown_new.puml"),
    ),
    (
        "themes/puml-theme-c4_green",
        include_str!("library/c4/themes/puml-theme-C4_green.puml"),
    ),
    (
        "themes/puml-theme-c4_green_new",
        include_str!("library/c4/themes/puml-theme-C4_green_new.puml"),
    ),
    (
        "themes/puml-theme-c4_sandstone",
        include_str!("library/c4/themes/puml-theme-C4_sandstone.puml"),
    ),
    (
        "themes/puml-theme-c4_superhero",
        include_str!("library/c4/themes/puml-theme-C4_superhero.puml"),
    ),
    (
        "themes/puml-theme-c4_united",
        include_str!("library/c4/themes/puml-theme-C4_united.puml"),
    ),
    (
        "themes/puml-theme-c4_violet",
        include_str!("library/c4/themes/puml-theme-C4_violet.puml"),
    ),
    (
        "themes/puml-theme-c4_violet_new",
        include_str!("library/c4/themes/puml-theme-C4_violet_new.puml"),
    ),
];

/// The symbols of ArchiMate elements: a name and an SVG document or a `data:` address on each line.
const ARCHIMATE: &str = include_str!("library/archimate.txt");

/// The sprites that every diagram has: `archimate/actor` and the like.
pub(super) fn find_sprite(name: &str) -> Option<Sprite> {
    let symbol = name.strip_prefix("archimate/")?;
    let mut symbols = ARCHIMATE.lines().filter_map(|line| line.split_once(' '));
    let (_, header) = symbols.find(|(known, _)| *known == symbol)?;
    Some(Sprite {
        name: name.to_owned(),
        header: header.to_owned(),
        rows: Vec::new(),
    })
}

pub(super) fn theme_names() -> impl Iterator<Item = &'static str> {
    THEMES.iter().map(|(name, _)| *name)
}

pub(super) fn find_theme(name: &str) -> Option<&'static str> {
    if name == "_none_" {
        return Some("");
    }
    THEMES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name))
        .map(|(_, text)| *text)
}

pub(super) fn names() -> impl Iterator<Item = &'static str> {
    ["C4"].into_iter()
}

/// Answers `!include <C4/...>`, the web addresses of the same files and missing local copies of
/// them from the engine itself.
/// Everything else goes to the host's own answer.
#[derive(Clone, Debug, Default)]
pub struct BundledLibraries {
    others: Includes,
}

impl BundledLibraries {
    pub fn new(others: Includes) -> Self {
        Self { others }
    }
}

impl IncludeResolver for BundledLibraries {
    fn resolve(&self, request: &IncludeRequest<'_>) -> Result<IncludedSource, String> {
        let Some(path) = library_path(request.path) else {
            let answer = self.others.resolve(request);
            return answer.or_else(|refusal| find_copy(request.path).ok_or(refusal));
        };
        match C4.iter().find(|(name, _)| *name == path) {
            Some((name, text)) => Ok(IncludedSource {
                name: format!("<C4/{name}>"),
                text: (*text).to_owned(),
            }),
            None => self.others.resolve(request),
        }
    }

    fn resolve_image(&self, request: &IncludeRequest<'_>) -> Result<Vec<u8>, String> {
        self.others.resolve_image(request)
    }
}

/// The path inside C4-PlantUML, for `<C4/path>` or an address in its repository.
/// The bundled file behind the name of a missing local copy, such as `../lib/C4_Context.puml`.
fn find_copy(path: &str) -> Option<IncludedSource> {
    if path.contains("://") {
        return None;
    }
    let name = path.rsplit(['/', '\\']).next()?.to_ascii_lowercase();
    let name = name.strip_suffix(".puml")?;
    let (name, text) = C4
        .iter()
        .find(|(known, _)| known.starts_with("c4") && *known == name)?;
    Some(IncludedSource {
        name: format!("<C4/{name}>"),
        text: (*text).to_owned(),
    })
}

fn library_path(path: &str) -> Option<String> {
    let lower = path.trim().to_ascii_lowercase();
    let inner = match lower
        .strip_prefix('<')
        .and_then(|path| path.strip_suffix('>'))
    {
        Some(library) => library.trim().strip_prefix("c4/")?,
        None if lower.starts_with("https://") || lower.starts_with("http://") => {
            // After the repository's name comes a branch, a tag, or `refs/heads/branch`.
            let (_, inside) = lower.split_once("/c4-plantuml/")?;
            let inside = inside
                .trim_start_matches("raw/")
                .trim_start_matches("blob/");
            let inside = inside.strip_prefix("refs/heads/").unwrap_or(inside);
            let inside = inside.strip_prefix("refs/tags/").unwrap_or(inside);
            inside.split_once('/')?.1
        }
        None => return None,
    };
    let inner = inner.split('?').next().unwrap_or(inner);
    Some(inner.trim_end_matches(".puml").to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(path: &str) -> Result<String, String> {
        BundledLibraries::default()
            .resolve(&IncludeRequest { path, from: None })
            .map(|source| source.name)
    }

    #[test]
    fn should_answer_for_the_library_its_addresses_and_copies_only() {
        for (path, expected) in [
            ("<C4/C4_Container>", true),
            ("<c4/C4_Context.puml>", true),
            (
                "https://raw.githubusercontent.com/plantuml-stdlib/C4-PlantUML/master/C4_Component.puml",
                true,
            ),
            (
                "https://raw.githubusercontent.com/plantuml-stdlib/C4-PlantUML/refs/heads/master/C4.puml",
                true,
            ),
            ("C4_Container.puml", true),
            ("Container.puml", false),
            ("<awslib/AWSCommon>", false),
            ("https://example.org/C4_Container.puml", false),
        ] {
            // given
            let path = path.to_owned();
            // when
            let result = resolve(&path);
            // then
            assert_eq!(result.is_ok(), expected, "{path}: {result:?}");
        }
    }

    #[test]
    fn should_find_themes_by_name() {
        // given
        let names: Vec<_> = theme_names().collect();
        // when
        let missing = names
            .iter()
            .filter(|name| find_theme(name).is_none())
            .count();
        // then
        assert_eq!(missing, 0);
        assert!(names.contains(&"cerulean"));
        assert_eq!(find_theme("sunlust"), None);
    }
}
