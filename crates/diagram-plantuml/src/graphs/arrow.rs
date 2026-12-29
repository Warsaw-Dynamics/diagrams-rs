//! Finds arrows in a line. The heads follow PlantUML MIT LinkDecor. Copyright 2009-2024 Arnaud Roques.
use super::{
    syntax::{Head, Middle, Turn},
    token::Token,
};

/// Heads at the start of an arrow, longest first.
const TAILS: [(&str, Head); 24] = [
    ("<||", Head::Redefines),
    ("<|:", Head::DefinedBy),
    ("<|", Head::Extends),
    ("<<", Head::Triangle),
    ("<_", Head::Arrow),
    ("}o", Head::CircleCrowfoot),
    ("}|", Head::LineCrowfoot),
    ("|o", Head::CircleLine),
    ("||", Head::DoubleLine),
    ("0)", Head::CircleConnect),
    ("()", Head::Lollipop),
    ("<", Head::Arrow),
    ("^", Head::Extends),
    ("*", Head::Composition),
    ("o", Head::Aggregation),
    ("x", Head::NotNavigable),
    ("}", Head::Crowfoot),
    ("0", Head::Circle),
    ("@", Head::FilledCircle),
    (")", Head::Socket),
    ("(", Head::Socket),
    ("#", Head::Square),
    ("+", Head::Plus),
    ("{", Head::Crowfoot),
];

/// Heads at the end of an arrow, longest first.
const HEADS: [(&str, Head); 26] = [
    ("||>", Head::Redefines),
    (":|>", Head::DefinedBy),
    ("|>", Head::Extends),
    (">>", Head::Triangle),
    ("_>", Head::Arrow),
    ("o{", Head::CircleCrowfoot),
    ("|{", Head::LineCrowfoot),
    ("o|", Head::CircleLine),
    ("||", Head::DoubleLine),
    ("(0", Head::CircleConnect),
    ("()", Head::Lollipop),
    ("\\\\", Head::HalfUp),
    ("//", Head::HalfDown),
    (">o", Head::ArrowCircle),
    (">", Head::Arrow),
    ("^", Head::Extends),
    ("*", Head::Composition),
    ("o", Head::Aggregation),
    ("x", Head::NotNavigable),
    ("{", Head::Crowfoot),
    ("0", Head::Circle),
    ("@", Head::FilledCircle),
    ("(", Head::Socket),
    (")", Head::Socket),
    ("#", Head::Square),
    ("+", Head::Plus),
];

const TURNS: [(&str, Turn); 12] = [
    ("left", Turn::Left),
    ("right", Turn::Right),
    ("up", Turn::Up),
    ("down", Turn::Down),
    ("le", Turn::Left),
    ("ri", Turn::Right),
    ("do", Turn::Down),
    ("l", Turn::Left),
    ("r", Turn::Right),
    ("u", Turn::Up),
    ("d", Turn::Down),
    ("up", Turn::Up),
];

const MIDDLES: [(&str, Middle); 4] = [
    ("(0)", Middle::Socket),
    ("(0", Middle::SocketBefore),
    ("0)", Middle::SocketAfter),
    ("0", Middle::Circle),
];

/// The pieces of the arrow at the start of a text, with their offsets, and its length.
pub(super) struct Found<'s> {
    pub tokens: Vec<(usize, Token<'s>, usize)>,
    pub length: usize,
}

/// Reads the arrow at the start of `text`; `None` when there is none.
pub(super) fn find(text: &str) -> Option<Found<'_>> {
    let mut found = Found {
        tokens: Vec::new(),
        length: 0,
    };
    if body_length(text) == 0 {
        let (mark, head) = TAILS.iter().find(|(mark, _)| {
            text.strip_prefix(mark)
                .is_some_and(|rest| body_length(rest) > 0 && is_tail(mark, rest))
        })?;
        found.push(mark.len(), Token::Tail(*head));
    }
    while let Some((length, token)) = read_shaft(text, found.length) {
        found.push(length, token);
    }
    if let Some((mark, head)) = find_head(&text[found.length..]) {
        found.push(mark.len(), Token::Head(head));
    }
    Some(found)
}

impl<'s> Found<'s> {
    fn push(&mut self, length: usize, token: Token<'s>) {
        let end = self.length + length;
        self.tokens.push((self.length, token, end));
        self.length = end;
    }
}

/// `+-foo` is a member and `#..` rarely an arrow, but `(-` never is one without a second line character.
fn is_tail(mark: &str, rest: &str) -> bool {
    !matches!(mark, "(" | "{") || body_length(rest) > 1
}

fn body_length(text: &str) -> usize {
    text.bytes()
        .take_while(|byte| matches!(byte, b'-' | b'.' | b'=' | b'~'))
        .count()
}

fn read_shaft(text: &str, at: usize) -> Option<(usize, Token<'_>)> {
    let rest = &text[at..];
    let body = body_length(rest);
    if body > 0 {
        return Some((body, Token::Body(&rest[..body])));
    }
    read_style(rest)
        .or_else(|| read_turn(rest))
        .or_else(|| read_middle(rest))
}

/// A line continues after a turn or a middle symbol.
fn continues(rest: &str) -> bool {
    body_length(rest) > 0 || rest.starts_with('[')
}

fn read_style(rest: &str) -> Option<(usize, Token<'_>)> {
    let inside = rest.strip_prefix('[')?;
    let end = inside.find(']')?;
    let style = &inside[..end];
    is_style(style).then_some((end + 2, Token::Style(style)))
}

/// The inside of `[#red,dashed;#blue]`, as against the name of a component.
fn is_style(text: &str) -> bool {
    !text.is_empty()
        && text.split([',', ';']).all(|part| {
            let part = part.trim();
            part.starts_with('#')
                || part.starts_with("thickness=")
                || [
                    "dotted", "dashed", "plain", "bold", "hidden", "norank", "single", "node",
                ]
                .contains(&part)
        })
}

fn read_turn(rest: &str) -> Option<(usize, Token<'_>)> {
    TURNS
        .iter()
        .filter(|(word, _)| {
            rest.get(..word.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(word))
        })
        .map(|(word, turn)| (word, turn, &rest[word.len()..]))
        .find(|(_, _, after)| continues(after) || after.starts_with(['0', '(']))
        .map(|(word, turn, _)| (word.len(), Token::Turn(*turn)))
}

fn read_middle(rest: &str) -> Option<(usize, Token<'_>)> {
    MIDDLES
        .iter()
        .find(|(mark, _)| {
            rest.strip_prefix(mark)
                .is_some_and(|after| body_length(after) > 0)
        })
        .map(|(mark, middle)| (mark.len(), Token::Middle(*middle)))
}

/// Letters and brackets count as a head only when no name starts there.
fn find_head(rest: &str) -> Option<(&'static str, Head)> {
    HEADS
        .iter()
        .find(|(mark, _)| {
            rest.strip_prefix(mark).is_some_and(|after| {
                let is_letter = mark.ends_with(|ch: char| {
                    ch.is_alphanumeric() || matches!(ch, '@' | '(' | ')' | '#')
                });
                !is_letter || after.is_empty() || after.starts_with([' ', '\t', '"'])
            })
        })
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<(Vec<Token<'_>>, &str)> {
        let found = find(text)?;
        let tokens = found.tokens.iter().map(|(_, token, _)| *token).collect();
        Some((tokens, &text[found.length..]))
    }

    #[test]
    fn should_split_an_arrow_into_its_pieces() {
        // given
        let text = "<|-[#red,dashed]left-0)-o B";
        // when
        let read = read(text);
        // then
        let pieces = vec![
            Token::Tail(Head::Extends),
            Token::Body("-"),
            Token::Style("#red,dashed"),
            Token::Turn(Turn::Left),
            Token::Body("-"),
            Token::Middle(Middle::SocketAfter),
            Token::Body("-"),
            Token::Head(Head::Aggregation),
        ];
        assert_eq!(read, Some((pieces, " B")));
    }

    #[test]
    fn should_leave_names_beside_an_arrow_alone() {
        // given
        let cases = [
            ("-UP-A", "A"),
            ("--order", "order"),
            ("--[A]", "[A]"),
            ("->x1", "x1"),
            ("--(use)", "(use)"),
            ("-left", "left"),
        ];
        for (text, name) in cases {
            // when
            let rest = read(text).map(|(_, rest)| rest);
            // then
            assert_eq!(rest, Some(name), "{text}");
        }
        assert_eq!(read("order"), None);
    }
}
