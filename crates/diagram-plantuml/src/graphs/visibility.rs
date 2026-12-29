//! `hide`, `show`, `remove` and `restore`. Follows PlantUML MIT CommandHideShowByGender, CommandHideShowByVisibility,
//! CommandRemoveRestore and HideOrShow. Copyright 2009-2024 Arnaud Roques.
use super::{
    model::{Diagram, Entity, Kind, Link, LinkKind, Presence},
    syntax::{Keyword, Verb},
};
use crate::{RenderError, budget::Budget};
use std::collections::HashSet;

/// A command in the order of the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Command {
    pub verb: Verb,
    pub words: Vec<String>,
}

impl Command {
    /// Reads a command that was taken out of the document.
    pub fn read(visibility: &crate::style::Visibility) -> Option<Self> {
        let verb = match visibility.command.to_ascii_lowercase().as_str() {
            "hide" => Verb::Hide,
            "show" => Verb::Show,
            "remove" => Verb::Remove,
            "restore" => Verb::Restore,
            _ => return None,
        };
        let words = visibility
            .target
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        Some(Self { verb, words })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Portion {
    Fields,
    Methods,
    Circle,
    Stereotype,
    /// The empty box below the name of a state.
    Description,
}

/// Which elements a command is about.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Subject {
    All,
    Kind(Keyword),
    Stereotype(String),
    Tag(String),
    Unlinked,
    /// A name, which may hold `*`.
    Name(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Extent {
    Always,
    WhenEmpty,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Rule {
    Portions(Verb, Subject, Extent, Vec<Portion>),
    /// Members with these visibility marks.
    Marks(Verb, Vec<char>, Vec<Portion>),
    Elements(Verb, Subject),
}

/// What is left out inside the elements.
#[derive(Clone, Debug, Default)]
pub(super) struct Visibility {
    rules: Vec<Rule>,
}

impl Visibility {
    /// Commands that make no sense come back as messages.
    pub fn read(commands: &[Command]) -> (Self, Vec<String>) {
        let mut rules = Vec::new();
        let mut problems = Vec::new();
        for command in commands {
            match read_rule(command) {
                Some(rule) => rules.push(rule),
                None => problems.push(
                    format!(
                        "left out \"{:?} {}\"",
                        command.verb,
                        command.words.join(" ")
                    )
                    .to_lowercase(),
                ),
            }
        }
        (Self { rules }, problems)
    }

    /// Whether `portion` of `entity`, which is empty or not, is drawn.
    pub fn shows(&self, entity: &Entity, portion: Portion, is_empty: bool) -> bool {
        let last = self.rules.iter().rev().find_map(|rule| match rule {
            Rule::Portions(verb, subject, extent, portions) => {
                let applies = portions.contains(&portion)
                    && (*extent == Extent::Always || is_empty)
                    && matches_entity(subject, entity, &HashSet::new(), usize::MAX);
                applies.then_some(*verb)
            }
            _ => None,
        });
        last != Some(Verb::Hide)
    }

    /// Whether members with this visibility mark are drawn.
    pub fn shows_mark(&self, mark: char, portion: Portion) -> bool {
        let last = self.rules.iter().rev().find_map(|rule| match rule {
            Rule::Marks(verb, marks, portions) => {
                (marks.contains(&mark) && portions.contains(&portion)).then_some(*verb)
            }
            _ => None,
        });
        last != Some(Verb::Hide)
    }

    /// Marks elements and links that are hidden or removed.
    pub fn apply(&self, diagram: Diagram, budget: &mut Budget) -> Result<Diagram, RenderError> {
        let linked: HashSet<_> = diagram
            .links
            .iter()
            .filter(|link| link.kind != LinkKind::Unseen && !link.has_style("hidden"))
            .flat_map(|link| [link.tail.entity, link.head.entity])
            .collect();
        let mut entities: Vec<Entity> = Vec::with_capacity(diagram.entities.len());
        for (index, entity) in diagram.entities.into_iter().enumerate() {
            budget.charge(self.rules.len())?;
            let inherited = entity
                .parent
                .map_or(Presence::Shown, |parent| entities[parent].presence);
            let own = self.presence_of(&entity, (&linked, index));
            entities.push(Entity {
                presence: hidden_most([entity.presence, inherited, own]),
                ..entity
            });
        }
        let presence_of = |link: &Link| {
            let ends = [link.tail.entity, link.head.entity].map(|end| entities[end].presence);
            hidden_most([ends[0], ends[1], link.presence])
        };
        let links = diagram
            .links
            .into_iter()
            .map(|link| Link {
                presence: presence_of(&link),
                ..link
            })
            .collect();
        Ok(Diagram {
            entities,
            links,
            ..diagram
        })
    }

    fn presence_of(&self, entity: &Entity, (linked, index): (&HashSet<usize>, usize)) -> Presence {
        self.rules
            .iter()
            .fold(Presence::Shown, |presence, rule| match rule {
                Rule::Elements(verb, subject) if matches_entity(subject, entity, linked, index) => {
                    match verb {
                        Verb::Hide => Presence::Invisible,
                        Verb::Remove => Presence::Gone,
                        Verb::Show | Verb::Restore => Presence::Shown,
                    }
                }
                _ => presence,
            })
    }
}

fn hidden_most(presences: [Presence; 3]) -> Presence {
    if presences.contains(&Presence::Gone) {
        return Presence::Gone;
    }
    if presences.contains(&Presence::Invisible) {
        return Presence::Invisible;
    }
    Presence::Shown
}

fn read_rule(command: &Command) -> Option<Rule> {
    let words: Vec<_> = command.words.iter().map(String::as_str).collect();
    let (last, rest) = words.split_last()?;
    if let Some(portions) = find_portions(last) {
        return read_portions(command.verb, rest, portions);
    }
    match words.as_slice() {
        ["empty", "description"] => Some(Rule::Portions(
            command.verb,
            Subject::All,
            Extent::Always,
            vec![Portion::Description],
        )),
        _ => Some(Rule::Elements(command.verb, read_subject(&words.join(" ")))),
    }
}

fn read_portions(verb: Verb, words: &[&str], portions: Vec<Portion>) -> Option<Rule> {
    let marks: Option<Vec<_>> = words
        .iter()
        .flat_map(|word| word.split(','))
        .filter(|word| !word.is_empty())
        .map(find_mark)
        .collect();
    if let Some(marks) = marks.filter(|marks| !marks.is_empty()) {
        return Some(Rule::Marks(verb, marks, portions));
    }
    let (extent, words) = match words {
        [rest @ .., "empty"] => (Extent::WhenEmpty, rest),
        _ => (Extent::Always, words),
    };
    let subject = match words {
        [] => Subject::All,
        _ => read_subject(&words.join(" ")),
    };
    Some(Rule::Portions(verb, subject, extent, portions))
}

fn find_portions(word: &str) -> Option<Vec<Portion>> {
    match word.to_ascii_lowercase().as_str() {
        "members" | "member" => Some(vec![Portion::Fields, Portion::Methods]),
        "attributes" | "attribute" | "fields" | "field" => Some(vec![Portion::Fields]),
        "methods" | "method" => Some(vec![Portion::Methods]),
        "circle" | "circled" => Some(vec![Portion::Circle]),
        "stereotype" | "stereotypes" => Some(vec![Portion::Stereotype]),
        _ => None,
    }
}

fn find_mark(word: &str) -> Option<char> {
    match word.to_ascii_lowercase().as_str() {
        "public" => Some('+'),
        "private" => Some('-'),
        "protected" => Some('#'),
        "package" => Some('~'),
        _ => None,
    }
}

fn read_subject(text: &str) -> Subject {
    let text = text.trim().trim_matches('"');
    if text == "*" {
        return Subject::All;
    }
    if let Some(stereotype) = text
        .strip_prefix("<<")
        .and_then(|rest| rest.strip_suffix(">>"))
    {
        return Subject::Stereotype(stereotype.trim().to_owned());
    }
    if let Some(tag) = text.strip_prefix('$') {
        return Subject::Tag(tag.to_owned());
    }
    if text.eq_ignore_ascii_case("@unlinked") {
        return Subject::Unlinked;
    }
    match Keyword::find(&text.to_ascii_lowercase()).filter(|keyword| keyword.has_members()) {
        Some(keyword) => Subject::Kind(keyword),
        None => Subject::Name(text.to_owned()),
    }
}

fn matches_entity(
    subject: &Subject,
    entity: &Entity,
    linked: &HashSet<usize>,
    index: usize,
) -> bool {
    match subject {
        Subject::All => true,
        Subject::Kind(Keyword::Object) => entity.kind == Kind::Object,
        Subject::Kind(keyword) => entity.kind == Kind::Class(*keyword),
        Subject::Stereotype(name) => entity.stereotypes.iter().any(|stereotype| {
            let label = stereotype
                .rsplit_once(')')
                .map_or(stereotype.as_str(), |(_, label)| label);
            matches_pattern(name, label.trim())
        }),
        Subject::Tag(tag) => entity.tags.iter().any(|own| matches_pattern(tag, own)),
        Subject::Unlinked => !entity.is_group() && !linked.contains(&index),
        Subject::Name(name) => {
            matches_pattern(name, &entity.name) || matches_pattern(name, &entity.title)
        }
    }
}

/// Compares without case; `*` stands for any text.
fn matches_pattern(pattern: &str, text: &str) -> bool {
    let (pattern, text) = (pattern.to_lowercase(), text.to_lowercase());
    let parts: Vec<_> = pattern.split('*').collect();
    let [first, middle @ .., last] = parts.as_slice() else {
        return pattern == text;
    };
    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };
    for part in middle {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.ends_with(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_match_names_with_stars() {
        // given
        let cases = [
            ("a*", "Abc", true),
            ("*c", "abc", true),
            ("a*c", "abd", false),
            ("abc", "abc", true),
            ("abc", "abcd", false),
        ];
        for (pattern, text, expected) in cases {
            // when
            let matched = matches_pattern(pattern, text);
            // then
            assert_eq!(matched, expected, "{pattern} {text}");
        }
    }

    #[test]
    fn should_tell_portions_from_elements() {
        // given
        let rule = |words: &str| {
            read_rule(&Command {
                verb: Verb::Hide,
                words: words.split(' ').map(str::to_owned).collect(),
            })
        };
        let fields = || vec![Portion::Fields];
        // when
        let rules = [
            "interface empty fields",
            "private fields",
            "$internal",
            "<<a b>>",
        ]
        .map(rule);
        // then
        let subject = Subject::Kind(Keyword::Interface);
        assert_eq!(
            rules[0],
            Some(Rule::Portions(
                Verb::Hide,
                subject,
                Extent::WhenEmpty,
                fields()
            ))
        );
        assert_eq!(rules[1], Some(Rule::Marks(Verb::Hide, vec!['-'], fields())));
        assert_eq!(
            rules[2],
            Some(Rule::Elements(Verb::Hide, Subject::Tag("internal".into())))
        );
        assert_eq!(
            rules[3],
            Some(Rule::Elements(
                Verb::Hide,
                Subject::Stereotype("a b".into())
            ))
        );
    }
}
