//! Tokens of one line of the old syntax, cut as MIT CommandLinkActivity and CommandIf cut them.
//! Copyright 2009-2024 Arnaud Roques.
use super::syntax::{Arrow, Direction, Shaft};
use crate::{
    graphs::Side,
    parser::activity::lexer::{Token as Other, cut_looks, read_look},
};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Token {
    Round(String),
    Bar(String),
    Quoted(String),
    Name(String),
    Arrow(Arrow),
    Label(String),
    /// Everything that is left of the line.
    Text(String),
    Color(String),
    Stereotype(String),
    Link(String),
    Side(Side),
    As,
    In,
    Of,
    OnLink,
    If,
    Then,
    Else,
    EndIf,
    Partition,
    Brace,
    Close,
    Note,
}

/// Statements that a whole line spells, without their spaces.
const PHRASES: [(&str, Token); 5] = [
    ("else", Token::Else),
    ("endif", Token::EndIf),
    ("}", Token::Close),
    ("endpartition", Token::Close),
    ("noteonlink", Token::Note),
];

/// `None` for a line that is not of this syntax.
pub(super) fn read(line: &str) -> Option<Vec<Token>> {
    let whole: String = line.split_whitespace().collect();
    let whole = whole.to_ascii_lowercase();
    if let Some((_, token)) = PHRASES.iter().find(|(phrase, _)| *phrase == whole) {
        let tokens = match token {
            Token::Note => vec![Token::Note, Token::OnLink],
            token => vec![token.clone()],
        };
        return Some(tokens);
    }
    let mut scanner = Scanner {
        rest: line.trim(),
        tokens: Vec::new(),
    };
    if scanner.eat("note") {
        scanner.push(Token::Note, 0);
        scanner.read_note()?;
        return Some(scanner.tokens);
    }
    if scanner.eat("partition") {
        scanner.push(Token::Partition, 0);
    }
    while !scanner.rest.is_empty() {
        scanner.read_token()?;
    }
    Some(scanner.tokens)
}

struct Scanner<'t> {
    rest: &'t str,
    tokens: Vec<Token>,
}

impl<'t> Scanner<'t> {
    fn push(&mut self, token: Token, used: usize) {
        self.tokens.push(token);
        self.rest = self.rest[used..].trim_start();
    }

    fn peek_name(&self) -> &'t str {
        let is_name = |ch: char| ch.is_alphanumeric() || ch == '_' || ch == '.';
        let end = self.rest.find(|ch| !is_name(ch));
        &self.rest[..end.unwrap_or(self.rest.len())]
    }

    /// Eats `word` when it comes next.
    fn eat(&mut self, word: &str) -> bool {
        let is_next = self.peek_name().eq_ignore_ascii_case(word);
        if is_next {
            self.rest = self.rest[word.len()..].trim_start();
        }
        is_next
    }

    fn read_note(&mut self) -> Option<()> {
        while !self.rest.is_empty() {
            if let Some(text) = self.rest.strip_prefix(':') {
                self.push(Token::Text(text.trim().to_owned()), self.rest.len());
                return Some(());
            }
            let side = match self.peek_name().to_ascii_lowercase().as_str() {
                "left" => Some(Side::Left),
                "right" => Some(Side::Right),
                "top" => Some(Side::Top),
                "bottom" => Some(Side::Bottom),
                _ => None,
            };
            if let Some(side) = side {
                self.push(Token::Side(side), self.peek_name().len());
            } else if self.eat("of") {
                self.push(Token::Of, 0);
            } else if self.eat("on") {
                self.eat("link").then_some(())?;
                self.push(Token::OnLink, 0);
            } else {
                self.read_token()?;
            }
        }
        Some(())
    }

    fn read_token(&mut self) -> Option<()> {
        if let Some(name) = read_round(self.rest) {
            self.push(Token::Round(name.to_owned()), name.len() + 3);
            return Some(());
        }
        if let Some((name, used)) = read_bar(self.rest) {
            self.push(Token::Bar(name.to_owned()), used);
            return Some(());
        }
        if let Some((look, used)) = read_look(self.rest) {
            let look = match look {
                Other::Color(text) => Token::Color(text),
                Other::Stereotype(text) => Token::Stereotype(text),
                Other::Link(text) => Token::Link(text),
                _ => return None,
            };
            self.push(look, used);
            return Some(());
        }
        if let Some((arrow, used)) = read_arrow(self.rest) {
            self.push(Token::Arrow(arrow), used);
            return self.read_label();
        }
        if let Some(text) = self.rest.strip_prefix('"') {
            let end = text.find('"')?;
            self.push(Token::Quoted(text[..end].to_owned()), end + 2);
            return Some(());
        }
        if self.rest.starts_with('{') {
            self.push(Token::Brace, 1);
            return Some(());
        }
        self.read_word()
    }

    fn read_label(&mut self) -> Option<()> {
        if let Some(text) = self.rest.strip_prefix('[') {
            let end = text.find(']')?;
            self.push(Token::Label(text[..end].to_owned()), end + 2);
        }
        self.read_bare();
        Some(())
    }

    /// An activity behind an arrow may do without quotes: `--> close(file)`.
    fn read_bare(&mut self) {
        let is_text = self.rest.starts_with(|ch: char| ch.is_alphanumeric());
        if !is_text || self.peek_name().eq_ignore_ascii_case("if") {
            return;
        }
        let text = cut_code(cut_looks(self.rest));
        if text.len() > self.peek_name().len() {
            self.push(Token::Quoted(text.to_owned()), text.len());
        }
    }

    fn read_word(&mut self) -> Option<()> {
        let name = self.peek_name();
        let token = match name.to_ascii_lowercase().as_str() {
            "" => return None,
            "as" => Token::As,
            "in" => Token::In,
            "then" => Token::Then,
            "if" => {
                self.push(Token::If, name.len());
                return self.read_test();
            }
            _ => Token::Name(name.to_owned()),
        };
        self.push(token, name.len());
        Some(())
    }

    /// The condition may stand without quotes.
    fn read_test(&mut self) -> Option<()> {
        if self.rest.starts_with('"') {
            return Some(());
        }
        let test = self.rest;
        let is_then = test.to_ascii_lowercase().ends_with(" then");
        let test = test[..test.len() - if is_then { 5 } else { 0 }].trim_end();
        let is_plain = !test.is_empty() && !test.starts_with('(');
        is_plain.then(|| self.push(Token::Quoted(test.to_owned()), test.len()))
    }
}

/// The text before `as code` or `in partition`.
fn cut_code(text: &str) -> &str {
    let is_name = |name: &str| !name.is_empty() && !name.contains([' ', '"']);
    let cut = [" as ", " in "].iter().find_map(|word| {
        let (text, name) = text.rsplit_once(word)?;
        is_name(name.trim()).then_some(text.trim_end())
    });
    cut.unwrap_or(text)
}

/// What stands behind the star of `(*)` or `(*top)`.
fn read_round(rest: &str) -> Option<&str> {
    let inner = rest.strip_prefix("(*")?;
    let name = &inner[..inner.find(')')?];
    let is_name = name.chars().all(char::is_alphanumeric);
    is_name.then_some(name)
}

/// `== name ==` with at least two signs on both sides.
fn read_bar(rest: &str) -> Option<(&str, usize)> {
    let inner = rest.trim_start_matches('=');
    if rest.len() - inner.len() < 2 {
        return None;
    }
    let length = inner.find("==")?;
    let name = inner[..length].trim();
    let after = inner[length..].trim_start_matches('=');
    (!name.is_empty()).then_some((name, rest.len() - after.len()))
}

/// `-->`, `-left->`, `..>` or `-[#red]down->`.
fn read_arrow(rest: &str) -> Option<(Arrow, usize)> {
    let is_shaft = |ch: char| matches!(ch, '-' | '.');
    let first = rest.chars().next().filter(|ch| is_shaft(*ch))?;
    let mut left = rest;
    let mut arrow = Arrow {
        shaft: match first {
            '.' => Shaft::Dotted,
            _ => Shaft::Solid,
        },
        length: 0,
        direction: None,
        styles: Vec::new(),
        label: None,
    };
    loop {
        let dashes = left.len() - left.trim_start_matches(is_shaft).len();
        arrow.length += dashes;
        left = &left[dashes..];
        if let Some(after) = left.strip_prefix('>') {
            return Some((arrow, rest.len() - after.len()));
        }
        if let Some(inner) = left.strip_prefix('[') {
            let end = inner.find(']')?;
            arrow.styles.push(inner[..end].to_owned());
            left = &inner[end + 1..];
            continue;
        }
        let end = left.find(|ch: char| !ch.is_ascii_alphabetic())?;
        arrow.direction = Some(find_direction(&left[..end])?);
        left = &left[end..];
    }
}

fn find_direction(word: &str) -> Option<Direction> {
    match word.to_ascii_lowercase().as_str() {
        "l" | "le" | "left" => Some(Direction::Left),
        "r" | "ri" | "right" => Some(Direction::Right),
        "u" | "up" => Some(Direction::Up),
        "d" | "do" | "down" => Some(Direction::Down),
        _ => None,
    }
}
