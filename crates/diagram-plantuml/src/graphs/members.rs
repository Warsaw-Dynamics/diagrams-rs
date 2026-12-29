//! Splits the lines between the braces of a class into fields, methods and sections.
//! Follows PlantUML MIT cucadiagram.Member and BodierLikeClassOrObject. Copyright 2009-2024 Arnaud Roques.
use super::body::Content;
use crate::parser::creole::is_table;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MemberKind {
    Field,
    Method,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Member {
    pub text: String,
    pub kind: MemberKind,
    pub visibility: Option<char>,
    pub is_static: bool,
    pub is_abstract: bool,
    /// Whether nothing stood on the line, not even a space.
    pub is_gap: bool,
    /// Whether an address stood at the end of the line.
    pub is_linked: bool,
}

/// How a section is parted from the one above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Divider {
    /// No line.
    Absent,
    /// The border of a compartment.
    Edge,
    /// `--`
    Solid,
    /// `..`
    Dotted,
    /// `==`
    Double,
    /// `__`
    Thin,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Section {
    pub divider: Divider,
    pub title: String,
    pub members: Vec<Member>,
    pub content: Content,
    /// Of a table or tree.
    pub rows: Vec<String>,
}

const MODIFIERS: [&str; 6] = [
    "static",
    "classifier",
    "abstract",
    "field",
    "method",
    "attribute",
];

impl Member {
    pub fn read(line: &str) -> Self {
        let mut text = drop_address(line.trim()).to_owned();
        let mut found = Vec::new();
        for modifier in MODIFIERS {
            let mark = format!("{{{modifier}}}");
            let lower = text.to_ascii_lowercase();
            if let Some(at) = lower.find(&mark) {
                text = format!("{}{}", &text[..at], text[at + mark.len()..].trim_start())
                    .trim()
                    .to_owned();
                found.push(modifier);
            }
        }
        let has = |names: &[&str]| found.iter().any(|modifier| names.contains(modifier));
        let (visibility, text) = split_visibility(&text);
        let is_method =
            has(&["method"]) || (text.contains(['(', ')']) && !has(&["field", "attribute"]));
        Self {
            visibility,
            text: text.to_owned(),
            kind: if is_method {
                MemberKind::Method
            } else {
                MemberKind::Field
            },
            is_static: has(&["static", "classifier"]),
            is_abstract: has(&["abstract"]),
            is_gap: line.is_empty(),
            is_linked: drop_address(line.trim()) != line.trim(),
        }
    }

    /// Whether `Class::name` means this member.
    pub fn is_called(&self, name: &str) -> bool {
        let is_signature = name.contains(|ch: char| !(ch.is_alphanumeric() || ch == '_'));
        (is_signature && self.text.contains(name))
            || self
                .text
                .split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
                .any(|word| word == name)
    }
}

/// The text without the `[[[address]]]` at its end.
fn drop_address(text: &str) -> &str {
    let start = text.strip_suffix("]]]").and_then(|text| text.rfind("[[["));
    start.map_or(text, |start| text[..start].trim_end())
}

fn split_visibility(text: &str) -> (Option<char>, &str) {
    let mark = text
        .chars()
        .next()
        .filter(|ch| matches!(ch, '+' | '-' | '#' | '~' | '*'));
    match mark {
        Some(mark) if text[1..].starts_with(mark) => (None, text),
        // Shorter texts are operators.
        Some(_) if text.chars().count() <= 2 => (None, text),
        Some(mark) => (Some(mark), text[1..].trim_start()),
        None => (None, text),
    }
}

/// `None` when nothing parts the body: then fields and methods have a section each.
pub(super) fn read_sections(body: &[String]) -> Option<Vec<Section>> {
    if body
        .iter()
        .any(|line| read_divider(line).is_some() || find_content(line) != Content::Members)
    {
        return Some(part_body(body));
    }
    None
}

/// Every line, table and tree begins a section.
pub(super) fn part_body(body: &[String]) -> Vec<Section> {
    let mut sections = vec![Section::new(Divider::Edge, "")];
    for line in body {
        let content = find_content(line);
        if let Some((divider, title)) = read_divider(line) {
            sections.push(Section::new(divider, title));
        } else if content == Content::Members {
            let Some(section) = sections.last_mut() else {
                continue;
            };
            if section.content == Content::Members {
                section.members.push(Member::read(line));
                continue;
            }
            let mut section = Section::new(Divider::Absent, "");
            section.members.push(Member::read(line));
            sections.push(section);
        } else {
            add_row(&mut sections, (content, line));
        }
    }
    if sections
        .last()
        .is_some_and(|section| section.content != Content::Members)
    {
        sections.push(Section::new(Divider::Absent, ""));
    }
    sections
}

fn add_row(sections: &mut Vec<Section>, (content, line): (Content, &str)) {
    if let Some(section) = sections
        .last_mut()
        .filter(|section| section.content != Content::Members)
    {
        section.rows.push(line.to_owned());
        return;
    }
    sections.push(Section {
        content,
        rows: vec![line.to_owned()],
        ..Section::new(Divider::Absent, "")
    });
}

fn find_content(line: &str) -> Content {
    let line = line.trim();
    if line.starts_with("|_") {
        return Content::Tree;
    }
    if is_table(line) {
        return Content::Table;
    }
    Content::Members
}

/// The mark a text begins with, unless it is the whole of it.
pub(super) fn find_visibility(text: &str) -> Option<char> {
    let mut letters = text.chars();
    let mark = letters.next().filter(|mark| "-#+~*".contains(*mark))?;
    let is_single = letters.next()? != mark;
    (is_single && letters.next().is_some()).then_some(mark)
}

impl Section {
    pub fn of(members: Vec<Member>) -> Self {
        Self {
            members,
            ..Self::new(Divider::Edge, "")
        }
    }

    fn new(divider: Divider, title: &str) -> Self {
        Self {
            divider,
            title: title.to_owned(),
            members: Vec::new(),
            content: Content::Members,
            rows: Vec::new(),
        }
    }
}

/// `--`, `== title ==` and the like.
pub(super) fn read_divider(line: &str) -> Option<(Divider, &str)> {
    let marks = [
        ("--", Divider::Solid),
        ("..", Divider::Dotted),
        ("==", Divider::Double),
        ("__", Divider::Thin),
    ];
    let (_, divider) = marks
        .into_iter()
        .find(|(mark, _)| line.starts_with(mark) && line.ends_with(mark))?;
    if line == "..." {
        return None;
    }
    let title = line.get(2..line.len() - 2).filter(|_| line.len() > 4);
    Some((divider, title.unwrap_or_default().trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_modifiers_and_visibility() {
        // given
        let cases = [
            (
                "+run(x: int): void",
                MemberKind::Method,
                Some('+'),
                "run(x: int): void",
            ),
            (
                "  {static} -count : int",
                MemberKind::Field,
                Some('-'),
                "count : int",
            ),
            ("{field} f() ok", MemberKind::Field, None, "f() ok"),
            ("+a : {abstract}  b", MemberKind::Field, Some('+'), "a : b"),
            ("~pack", MemberKind::Field, Some('~'), "pack"),
            ("--x", MemberKind::Field, None, "--x"),
            ("*id : int", MemberKind::Field, Some('*'), "id : int"),
        ];
        for (line, kind, visibility, text) in cases {
            // when
            let member = Member::read(line);
            // then
            assert_eq!(
                (member.kind, member.visibility, member.text.as_str()),
                (kind, visibility, text)
            );
        }
        assert!(Member::read("- {static} count").is_static);
        assert!(Member::read("+run(x: int)").is_called("run"));
    }

    #[test]
    fn should_part_a_body_at_its_dividers() {
        // given
        let body = ["a", "-- group --", "b", "==", "c()"].map(str::to_owned);
        // when
        let sections = read_sections(&body).unwrap();
        // then
        let shown: Vec<_> = sections
            .iter()
            .map(|section| {
                (
                    section.divider,
                    section.title.as_str(),
                    section.members.len(),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                (Divider::Edge, "", 1),
                (Divider::Solid, "group", 1),
                (Divider::Double, "", 1)
            ]
        );
        assert_eq!(read_sections(&body[..1]), None);
    }
}
