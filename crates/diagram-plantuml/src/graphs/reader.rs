//! Reads the lines of a diagram one statement at a time. A line that makes no sense costs only that line.
//! Based on PlantUML MIT StateDiagram and others. Copyright 2009-2024 Arnaud Roques.
use super::{
    lexer::{self, Reading},
    syntax::{
        Attribute, Declaration, Ending, Keyword, Name, Note, Point, Quoting, Relation, Statement,
        Subject,
    },
    token::{Spanned, Token},
};
use crate::{
    RenderError,
    budget::{Budget, bound},
    parser::{
        error::{FailureKind, ParseFailure, generated_failure},
        generated_graph::{AttributesParser, RelationParser, StatementParser},
    },
};
use std::ops::Range;

/// Longer lines hold text, which is read without the grammar.
const LONGEST_LINE: usize = 16 * 1024;

/// A line of the diagram and its number in the preprocessed text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SourceLine<'s> {
    pub number: usize,
    pub text: &'s str,
}

/// A statement with the lines it owns: members, the text of a note or a description.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item<'s> {
    pub line: usize,
    pub statement: Statement<'s>,
    pub body: Vec<&'s str>,
}

/// A line that was left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Problem {
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Default)]
pub(crate) struct Script<'s> {
    pub items: Vec<Item<'s>>,
    pub problems: Vec<Problem>,
}

pub(crate) fn read<'s>(
    lines: &[SourceLine<'s>],
    budget: &mut Budget,
) -> Result<Script<'s>, RenderError> {
    let mut script = Script::default();
    let mut next = 0;
    while let Some(line) = lines.get(next) {
        budget.charge(line.text.len() + 1)?;
        next += 1;
        let text = line.text.trim();
        if text.is_empty() || text.starts_with('\'') {
            continue;
        }
        budget.item()?;
        match read_item(*line, &lines[next..]) {
            Ok((item, used)) => {
                next += used;
                script.items.push(item);
            }
            Err(failure) => script.problems.push(Problem {
                line: line.number,
                message: describe(text, failure)?,
            }),
        }
    }
    Ok(script)
}

fn describe(text: &str, failure: ParseFailure) -> Result<String, RenderError> {
    let shown: String = text.chars().take(120).collect();
    match failure.kind {
        FailureKind::Terminal(error) => Err(error),
        FailureKind::Syntax(detail) | FailureKind::Unsupported(detail) => {
            Ok(format!("left out {shown:?}: {detail}"))
        }
    }
}

fn read_item<'s>(
    line: SourceLine<'s>,
    following: &[SourceLine<'s>],
) -> Result<(Item<'s>, usize), ParseFailure> {
    let text = line.text.trim();
    let statement = read_statement(text)?;
    let opens_later = following
        .first()
        .is_some_and(|next| next.text.trim() == "{");
    let (statement, skipped) = match opens_later {
        true => open(statement),
        false => (statement, 0),
    };
    let block = Block::of(&statement);
    let taken = block.take(&following[skipped..])?;
    let item = Item {
        line: line.number,
        statement: with_attributes(statement, taken.attributes),
        body: taken.lines,
    };
    Ok((item, skipped + taken.used))
}

/// Moves a brace on the next line behind the declaration.
fn open(statement: Statement<'_>) -> (Statement<'_>, usize) {
    match statement {
        Statement::Declaration(declaration) if declaration.ending == Ending::None => (
            Statement::Declaration(Declaration {
                ending: Ending::Open,
                ..declaration
            }),
            1,
        ),
        other => (other, 0),
    }
}

fn with_attributes<'s>(statement: Statement<'s>, added: Vec<Attribute<'s>>) -> Statement<'s> {
    match statement {
        Statement::Declaration(declaration) => Statement::Declaration(Declaration {
            attributes: [declaration.attributes, added].concat(),
            ..declaration
        }),
        other => other,
    }
}

/// Reads one line. An arrow outside quotes makes it a relation.
pub(super) fn read_statement(text: &str) -> Result<Statement<'_>, ParseFailure> {
    bound("statement bytes", text.len(), LONGEST_LINE)?;
    for reading in [Reading::Joined, Reading::Split] {
        if let Some(relation) = read_relation(text, reading) {
            return Ok(relation);
        }
    }
    let tokens = lexer::lex(text, Reading::Plain)?;
    StatementParser::new()
        .parse(tokens)
        .map_err(|error| generated_failure(error, text.len(), "not a statement of this diagram"))
}

fn read_relation(text: &str, reading: Reading) -> Option<Statement<'_>> {
    let tokens = lexer::lex(text, reading).ok()?;
    let has_arrow = tokens
        .iter()
        .any(|(_, token, _)| matches!(token, Token::Body(_)));
    let has_keyword = matches!(tokens.first(), Some((_, Token::Keyword(_), _)));
    if !has_arrow || (has_keyword && reading == Reading::Split) {
        return None;
    }
    let statement = RelationParser::new().parse(tokens).ok()?;
    match &statement {
        Statement::Relation(relation) if has_ends(relation) => Some(statement),
        _ => None,
    }
}

/// One element on either side, and only labels between it and the arrow.
fn has_ends(relation: &Relation<'_>) -> bool {
    let before = relation
        .before
        .iter()
        .skip_while(|point| matches!(point, Point::Keyword(_)));
    let after = relation
        .after
        .iter()
        .filter(|point| !matches!(point, Point::Keyword(_)));
    is_side(before) && is_side(after.rev())
}

fn is_side<'p>(mut points: impl Iterator<Item = &'p Point<'p>>) -> bool {
    let is_end =
        |point: &Point<'_>| matches!(point, Point::Name(_) | Point::Pseudo(_) | Point::Inner(..));
    points.next().is_some_and(is_end) && points.all(is_label)
}

pub(super) fn is_label(point: &Point<'_>) -> bool {
    match point {
        Point::Name(name) => matches!(name.quoting, Quoting::Quoted | Quoting::Component),
        Point::Role(_) | Point::Stereotype(_) => true,
        _ => false,
    }
}

/// A statement that starts with a name: a member, a stereotype, or an element whose brackets say what it is.
pub(crate) fn read_named<'s>(
    name: Name<'s>,
    attributes: Vec<Attribute<'s>>,
    ending: Ending<'s>,
    span: Range<usize>,
) -> Result<Statement<'s>, ParseFailure> {
    let is_plain = matches!(name.quoting, Quoting::Plain | Quoting::Quoted);
    match attributes.as_slice() {
        [Attribute::Text(text)] if is_plain && ending == Ending::None => {
            return Ok(Statement::Member(name, text));
        }
        [Attribute::Stereotype(_), ..] if is_plain && ending == Ending::None => {
            return Ok(Statement::Restyle(name, attributes));
        }
        _ => {}
    }
    let has_alias = attributes
        .iter()
        .any(|attribute| matches!(attribute, Attribute::Alias(_)));
    if is_plain && !(name.quoting == Quoting::Quoted && has_alias) {
        return Err(ParseFailure::syntax(
            span,
            "not a statement of this diagram",
        ));
    }
    Ok(Statement::Declaration(Declaration {
        keyword: None,
        visibility: None,
        attributes: [vec![Attribute::Name(name)], attributes].concat(),
        ending,
    }))
}

/// The lines a statement owns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Block<'s> {
    None,
    /// Up to a line with only a brace.
    Brace,
    /// Up to the brace that closes the first one.
    Balanced,
    Note,
    Bracket(&'s str),
    Quote(&'s str),
}

struct Taken<'s> {
    lines: Vec<&'s str>,
    attributes: Vec<Attribute<'s>>,
    used: usize,
}

impl<'s> Block<'s> {
    fn of(statement: &Statement<'s>) -> Self {
        match statement {
            Statement::Declaration(declaration) => Self::of_declaration(declaration),
            Statement::Note(note) => Self::of_note(note),
            _ => Self::None,
        }
    }

    fn of_declaration(declaration: &Declaration<'s>) -> Self {
        match (declaration.ending, declaration.keyword) {
            (Ending::Open, Some(Keyword::Json)) => Self::Balanced,
            (Ending::Open, Some(keyword)) if keyword.has_members() => Self::Brace,
            (Ending::Bracket(first), _) => Self::Bracket(first),
            (Ending::Quote(first), _) => Self::Quote(first),
            _ => Self::None,
        }
    }

    fn of_note(note: &Note<'s>) -> Self {
        let has_text = note
            .attributes
            .iter()
            .any(|attribute| matches!(attribute, Attribute::Text(_)));
        match (note.ending, note.subject) {
            (Ending::Open, _) => Self::Brace,
            _ if has_text || note.quoted.is_some() => Self::None,
            (_, Subject::Last(_) | Subject::Of(..) | Subject::Link(_) | Subject::Named(_)) => {
                Self::Note
            }
        }
    }

    fn take(self, following: &[SourceLine<'s>]) -> Result<Taken<'s>, ParseFailure> {
        match self {
            Self::None => Ok(Taken {
                lines: Vec::new(),
                attributes: Vec::new(),
                used: 0,
            }),
            Self::Brace => take_until(following, |text| text == "}"),
            Self::Balanced => take_balanced(following),
            Self::Note => take_until(following, is_note_end),
            Self::Bracket(first) => take_text(first, following, ']'),
            Self::Quote(first) => take_text(first, following, '"'),
        }
    }
}

fn is_note_end(text: &str) -> bool {
    let compact: String = text
        .split_whitespace()
        .collect::<String>()
        .to_ascii_lowercase();
    matches!(compact.as_str(), "endnote" | "endhnote" | "endrnote")
}

fn take_until<'s>(
    following: &[SourceLine<'s>],
    is_end: impl Fn(&str) -> bool,
) -> Result<Taken<'s>, ParseFailure> {
    let end = following
        .iter()
        .position(|line| is_end(line.text.trim()))
        .ok_or_else(|| ParseFailure::syntax(0..0, "its text has no end"))?;
    Ok(Taken {
        lines: following[..end].iter().map(|line| line.text).collect(),
        attributes: Vec::new(),
        used: end + 1,
    })
}

fn take_balanced<'s>(following: &[SourceLine<'s>]) -> Result<Taken<'s>, ParseFailure> {
    let mut depth = 1i64;
    let end = following.iter().position(|line| {
        let opened = line.text.matches('{').count() as i64;
        depth += opened - line.text.matches('}').count() as i64;
        depth <= 0
    });
    let end = end.ok_or_else(|| ParseFailure::syntax(0..0, "its data has no end"))?;
    Ok(Taken {
        lines: following[..end].iter().map(|line| line.text).collect(),
        attributes: Vec::new(),
        used: end + 1,
    })
}

/// A text of several lines and what follows its closing mark.
fn take_text<'s>(
    first: &'s str,
    following: &[SourceLine<'s>],
    mark: char,
) -> Result<Taken<'s>, ParseFailure> {
    let first = Some(first).filter(|text| !text.trim().is_empty());
    let mut lines: Vec<_> = first.into_iter().collect();
    for (index, line) in following.iter().enumerate() {
        if let Some((text, attributes)) = split_end(line.text, mark) {
            lines.extend(Some(text).filter(|text| !text.trim().is_empty()));
            return Ok(Taken {
                lines,
                attributes,
                used: index + 1,
            });
        }
        lines.push(line.text);
    }
    Err(ParseFailure::syntax(0..0, "its text has no end"))
}

fn split_end(text: &str, mark: char) -> Option<(&str, Vec<Attribute<'_>>)> {
    let at = match mark {
        '"' => text.find(mark)?,
        _ => text
            .rfind(mark)
            .filter(|_| !text.trim_end().ends_with("]]"))?,
    };
    let after = text[at + 1..].trim();
    if after.is_empty() {
        return Some((&text[..at], Vec::new()));
    }
    // A leading name makes the lexer look for attributes.
    let tokens: Vec<Spanned<'_>> = lexer::lex_attributes(after).ok()?;
    let attributes = AttributesParser::new().parse(tokens).ok()?;
    Some((&text[..at], attributes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        RenderOptions,
        graphs::syntax::{Head, Line, Turn},
    };

    fn read_text(text: &str) -> Script<'_> {
        let lines: Vec<_> = text
            .lines()
            .enumerate()
            .map(|(index, text)| SourceLine {
                number: index + 1,
                text,
            })
            .collect();
        read(&lines, &mut Budget::new(&RenderOptions::default())).unwrap()
    }

    fn relation(text: &str) -> Relation<'_> {
        match read_statement(text) {
            Ok(Statement::Relation(relation)) => relation,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn should_read_relations_of_every_family() {
        // given
        let cases = [
            ("Foo <|-- Bar", Head::Extends, Head::None),
            (
                "Foo \"1\" *--> \"many\" Bar : has >",
                Head::Composition,
                Head::Arrow,
            ),
            ("[a b] ..> () \"I b\"", Head::None, Head::Arrow),
            (":Main Admin: --> (Use the app)", Head::None, Head::Arrow),
            ("[*] -left-> S1", Head::None, Head::Arrow),
            ("S1[H] --> S2", Head::None, Head::Arrow),
            ("A }o--|{ B", Head::CircleCrowfoot, Head::LineCrowfoot),
            ("A x-- B", Head::NotNavigable, Head::None),
            ("A-B", Head::None, Head::None),
            ("web-app --> data-base", Head::None, Head::Arrow),
            ("(A, B) .. C", Head::None, Head::None),
            ("A [q1] --> [q2] B", Head::None, Head::Arrow),
            ("A --( B", Head::None, Head::Socket),
            ("A -(0- B", Head::None, Head::None),
        ];
        for (text, tail, head) in cases {
            // when
            let relation = relation(text);
            // then
            assert_eq!(
                (relation.arrow.tail, relation.arrow.head),
                (tail, head),
                "{text}"
            );
        }
    }

    #[test]
    fn should_read_the_length_style_and_direction_of_an_arrow() {
        // given
        let text = "A .[#blue,bold]up.> B";
        // when
        let arrow = relation(text).arrow;
        // then
        assert_eq!(
            (arrow.length, arrow.line, arrow.turn),
            (2, Line::Dashed, Some(Turn::Up))
        );
        assert_eq!(arrow.styles, ["#blue,bold"]);
    }

    #[test]
    fn should_give_a_statement_the_lines_it_owns() {
        // given
        let text = "class A {\n  +x: int\n  {static} y()\n}\nnote left of A\nfirst\nsecond\nend note\n\
                    component C [\none\ntwo ] <<s>>\nusecase U as \"a\nb\" #red\nA --> C";
        // when
        let script = read_text(text);
        // then
        assert_eq!(script.problems, []);
        let bodies: Vec<_> = script
            .items
            .iter()
            .map(|item| (item.line, item.body.clone()))
            .collect();
        assert_eq!(
            bodies,
            [
                (1, vec!["  +x: int", "  {static} y()"]),
                (5, vec!["first", "second"]),
                (9, vec!["one", "two "]),
                (12, vec!["a", "b"]),
                (14, vec![]),
            ]
        );
    }

    #[test]
    fn should_lose_only_the_line_it_cannot_read() {
        // given
        let text = "class A\n)) what (( \nclass B {\nnever closed";
        // when
        let script = read_text(text);
        // then
        assert_eq!(script.items.len(), 1);
        let lines: Vec<_> = script.problems.iter().map(|problem| problem.line).collect();
        assert_eq!(lines, [2, 3, 4]);
        assert!(
            script.problems[0].message.contains(")) what (("),
            "{:?}",
            script.problems
        );
    }

    #[test]
    fn should_read_declarations_and_commands_of_the_corpus() {
        // given
        let lines = [
            "class \"A name\" as A <<(S,#FF7700) Singleton>>",
            "interface List<T> extends Collection<T>, Iterable<T>",
            "class Foo implements a.b.Bar, Baz",
            "package \"Some Group\" as g <<Cloud>> #DDDDDD {",
            "namespace a.b.c #red {",
            "together {",
            "[First Component] as Comp1 #Yellow",
            "() \"I face\" as Api",
            ":User: <<Human>> as u",
            "(Start) as (UC1)",
            "actor/ boss",
            "usecase/ (Do it) as u2",
            "state \"long name\" as s1 : text -> more",
            "state fork1 <<fork>>",
            "state c <<choice>> #line.dashed;line:red",
            "state S1 ##[dashed]blue",
            "note \"floating\" as N1 #lightblue",
            "note as N2 : text",
            "note right of (Use)::member : text",
            "note on link #red: text",
            "hide <<Serializable>> circle",
            "hide empty members",
            "remove @unlinked",
            "left to right direction",
            "set separator ::",
            "url of A is [[http://plantuml.com]]",
            "Foo : +bar(x: int) -> y",
            "<> diamond",
            "circle c",
            "port p1",
            "archimate #Technology \"VPN Server\" as vpnServerA <<technology-device>>",
            "component comp1 [text]",
            "--",
            "||",
            "end state",
            "+class Visible",
            "abstract class Foo<? extends Element> $tag1 $tag2",
            "node n [[http://x tip]] #text:red;line.dotted",
        ];
        for line in lines {
            // when
            let read = read_statement(line);
            // then
            assert!(read.is_ok(), "{line}: {read:?}");
        }
    }
}
