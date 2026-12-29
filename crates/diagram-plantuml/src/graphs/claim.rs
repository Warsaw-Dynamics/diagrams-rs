//! Tells graph diagrams from sequence, activity and timing diagrams, which share the wrapper and some words.
use super::{
    reader::{SourceLine, read_statement},
    syntax::{Attribute, Ending, Head, Keyword, Name, Point, Quoting, Statement, Subject},
};
use crate::{RenderError, budget::Budget};

/// What one line, or all of them, say about the diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hint {
    Graph,
    Other,
    /// A message or a participant of a sequence, which may be a link or an element too.
    Message,
    /// `Name : text`
    Text,
    Nothing,
}

/// What the first telling line says.
pub(crate) fn read_kind(
    lines: &[SourceLine<'_>],
    budget: &mut Budget,
) -> Result<Hint, RenderError> {
    let mut hints = Vec::new();
    let mut in_note = false;
    for line in lines {
        budget.charge(line.text.len() + 1)?;
        let text = line.text.trim();
        if in_note {
            in_note = !is_note_end(text);
            continue;
        }
        in_note = opens_note(text);
        let hint = read_hint(text);
        match hint {
            Hint::Message | Hint::Text | Hint::Nothing => hints.push(hint),
            hint => return Ok(hint),
        }
    }
    // PlantUML tries sequence diagrams first.
    let is_sequence = hints.contains(&Hint::Message) && !hints.contains(&Hint::Text);
    Ok(if is_sequence {
        Hint::Message
    } else {
        Hint::Nothing
    })
}

/// Whether the lines below are the text of a note.
fn opens_note(text: &str) -> bool {
    let is_note = ["note ", "hnote ", "rnote "]
        .iter()
        .any(|word| text.starts_with(word));
    is_note && !text.contains(':') && !text.contains('"')
}

fn is_note_end(text: &str) -> bool {
    let word: String = text.split_whitespace().collect();
    matches!(
        word.to_ascii_lowercase().as_str(),
        "endnote" | "endhnote" | "endrnote"
    )
}

/// Words that only start lines of other diagrams.
const OTHER_WORDS: [&str; 44] = [
    "participant",
    "activate",
    "deactivate",
    "autonumber",
    "autoactivate",
    "alt",
    "else",
    "opt",
    "loop",
    "par",
    "par2",
    "break",
    "critical",
    "create",
    "destroy",
    "return",
    "ref",
    "box",
    "group",
    "start",
    "stop",
    "repeat",
    "fork",
    "if",
    "while",
    "switch",
    "split",
    "partition",
    "backward",
    "detach",
    "kill",
    "swimlane",
    "robust",
    "concise",
    "clock",
    "binary",
    "analog",
    "compact",
    "end",
    "endif",
    "endwhile",
    "case",
    "floating",
    "goto",
];

/// `:text;` and the other endings of an action, but not the actors `:name:/` and `:name: <<tag>>`.
fn is_action(text: &str) -> bool {
    let Some(rest) = text.strip_prefix(':') else {
        return false;
    };
    let is_actor = rest.contains(':') && rest.ends_with(['>', '/']);
    rest.ends_with([';', '|', '>', '<', '/', ']', '}']) && !rest.contains("--") && !is_actor
}

fn read_hint(text: &str) -> Hint {
    if text.is_empty() || text.starts_with('\'') {
        return Hint::Nothing;
    }
    // `[-> A`, `[o<- A`: messages from outside.
    let is_found = text
        .strip_prefix('[')
        .is_some_and(|rest| rest.trim_start_matches(['o', 'x']).starts_with(['-', '<']));
    let is_other = is_action(text)
        || is_found
        || text.starts_with("(*)")
        || text.contains("(*)")
        || text.starts_with(['|', '@', '#']);
    if is_other {
        return Hint::Other;
    }
    let statement = read_statement(text);
    if let Ok(Statement::Relation(relation)) = &statement {
        return hint_of_relation(
            &relation.before,
            &relation.after,
            (relation.arrow.tail, relation.arrow.head),
        );
    }
    let word = text
        .split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if OTHER_WORDS.contains(&word.as_str()) || text.starts_with("note over") {
        return Hint::Other;
    }
    match statement {
        Ok(statement) => hint_of_statement(&statement),
        Err(_) => Hint::Nothing,
    }
}

fn hint_of_relation(before: &[Point<'_>], after: &[Point<'_>], (tail, head): (Head, Head)) -> Hint {
    let is_message = |head| {
        matches!(
            head,
            Head::None
                | Head::Arrow
                | Head::Triangle
                | Head::NotNavigable
                | Head::Aggregation
                | Head::HalfUp
                | Head::HalfDown
                | Head::ArrowCircle
                | Head::CircleCross
        )
    };
    let points = || before.iter().chain(after);
    let has_shape = points().any(|point| match point {
        Point::Name(name) => is_shape(name),
        Point::Pseudo(_) | Point::Inner(..) => true,
        _ => false,
    });
    let has_labels = before.len() > 1 || after.len() > 1;
    let has_arrow = [tail, head].iter().any(|head| {
        matches!(
            head,
            Head::Arrow | Head::Triangle | Head::HalfUp | Head::HalfDown | Head::ArrowCircle
        )
    });
    if has_shape || has_labels || !is_message(tail) || !is_message(head) || !has_arrow {
        return Hint::Graph;
    }
    Hint::Message
}

fn is_shape(name: &Name<'_>) -> bool {
    !matches!(
        name.quoting,
        Quoting::Plain | Quoting::Quoted | Quoting::Bar
    )
}

fn hint_of_statement(statement: &Statement<'_>) -> Hint {
    match statement {
        Statement::Declaration(declaration) => {
            // These are participants too.
            let is_shared = declaration.keyword.is_some_and(|keyword| {
                matches!(
                    keyword,
                    Keyword::Actor
                        | Keyword::Boundary
                        | Keyword::Control
                        | Keyword::Entity
                        | Keyword::Database
                        | Keyword::Collections
                        | Keyword::Queue
                )
            });
            let is_plain = !declaration.names().any(|name| is_shape(&name))
                && declaration.ending == Ending::None;
            if is_shared && is_plain {
                Hint::Message
            } else {
                Hint::Graph
            }
        }
        Statement::Member(_, _) => Hint::Text,
        Statement::Restyle(..) | Statement::Close | Statement::Nothing => Hint::Nothing,
        Statement::Note(note) => match note.subject {
            Subject::Named(_) => Hint::Graph,
            _ if note
                .attributes
                .iter()
                .any(|attribute| matches!(attribute, Attribute::Tag(_))) =>
            {
                Hint::Graph
            }
            _ => Hint::Nothing,
        },
        Statement::Region(_) => Hint::Nothing,
        Statement::Visibility(_, words) if words.first() == Some(&"footbox") => Hint::Other,
        Statement::Relation(_)
        | Statement::Flow(_)
        | Statement::Visibility(..)
        | Statement::Separator(_)
        | Statement::Link(..) => Hint::Graph,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RenderOptions;

    #[test]
    fn should_tell_graphs_from_other_diagrams() {
        // given
        let cases = [
            ("A -> B : hi", false),
            ("[x<- A\nA ->x]", false),
            ("actor A\nA --> (use)", true),
            ("actor A\ndatabase B\nA -> B", false),
            ("A -> B\nnote right\n{ a <|-- b }\nend note\n[<- A", false),
            ("A --> B\nA : text", true),
            ("boundary A", false),
            ("control A", false),
            ("entity A", false),
            ("collections A", false),
            ("A -[#red]> B : hi", false),
            ("A <|-- B", true),
            ("A -> B\nB <->o A", false),
            ("[a] -> [b]", true),
            ("[*] --> s", true),
            (":do it;", false),
            (":user: as U << person >>", true),
            (":user:/", true),
            ("start\n:do it;", false),
            ("participant A\nclass -> B", false),
            ("A -- B", true),
            ("(*) --> first", false),
            ("package p {\nstart\n}", true),
            (":user: --> (use)", true),
        ];
        for (text, expected) in cases {
            let lines: Vec<_> = text
                .lines()
                .map(|text| SourceLine { number: 1, text })
                .collect();
            // when
            let kind = read_kind(&lines, &mut Budget::new(&RenderOptions::default())).unwrap();
            // then
            assert_eq!(
                !matches!(kind, Hint::Other | Hint::Message),
                expected,
                "{text}"
            );
        }
    }
}
