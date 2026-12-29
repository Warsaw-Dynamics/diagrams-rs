//! Tokens of one line. The statement's first word decides how the rest of the line is cut.
//! Based on PlantUML MIT CommandActivityList and others. Copyright 2009-2024 Arnaud Roques.
use crate::activity::model::{Join, Side, Symbol};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Token {
    /// The text between `:` and `;`.
    Action(String),
    /// The text between brackets.
    Paren(String),
    /// Everything that is left of the line.
    Text(String),
    /// What stands between the dashes of an arrow.
    Arrow(String),
    Spot(String),
    Color(String),
    Stereotype(String),
    Link(String),
    Join(Join),
    Open(Symbol),
    Side(Side),
    Lane(String),
    /// The header of a group whose brace is missing.
    NoBrace(String),
    ArrowColor,
    Start,
    Stop,
    End,
    Kill,
    Break,
    Label,
    Goto,
    If,
    ElseIf,
    Else,
    Then,
    Is,
    Not,
    When,
    EndIf,
    Switch,
    Case,
    EndSwitch,
    Repeat,
    RepeatWhile,
    Backward,
    While,
    EndWhile,
    Fork,
    ForkAgain,
    Split,
    SplitAgain,
    EndSplit,
    Close,
    Note,
    Floating,
    Nothing,
}

type Tokens = Option<Vec<Token>>;

/// Statements that a whole line spells, after the words are pulled together.
const PHRASES: [(&str, Token); 24] = [
    ("start", Token::Start),
    ("stop", Token::Stop),
    ("end", Token::End),
    ("kill", Token::Kill),
    ("detach", Token::Kill),
    ("break", Token::Break),
    ("endif", Token::EndIf),
    ("endswitch", Token::EndSwitch),
    ("fork", Token::Fork),
    ("forkagain", Token::ForkAgain),
    ("endfork", Token::Join(Join::Bar)),
    ("forkend", Token::Join(Join::Bar)),
    ("endmerge", Token::Join(Join::Diamond)),
    ("mergeend", Token::Join(Join::Diamond)),
    ("split", Token::Split),
    ("splitagain", Token::SplitAgain),
    ("endsplit", Token::EndSplit),
    ("splitend", Token::EndSplit),
    ("endgroup", Token::Close),
    ("groupend", Token::Close),
    ("endpartition", Token::Close),
    ("}", Token::Close),
    ("endwhile", Token::EndWhile),
    ("whileend", Token::EndWhile),
];

pub(super) fn read(line: &str) -> Tokens {
    let mut scanner = Scanner {
        rest: line.trim(),
        tokens: Vec::new(),
    };
    scanner.read_looks();
    if scanner.read_marked().is_some() {
        return scanner.finish();
    }
    if scanner.rest.starts_with('(') {
        scanner.read_paren()?;
    }
    if scanner.read_phrase().is_none() {
        scanner.read_worded()?;
    }
    scanner.finish()
}

struct Scanner<'t> {
    rest: &'t str,
    tokens: Vec<Token>,
}

impl<'t> Scanner<'t> {
    fn advance(&mut self, used: usize) {
        self.rest = self.rest[used..].trim_start();
    }

    fn push(&mut self, token: Token, used: usize) {
        self.tokens.push(token);
        self.advance(used);
    }

    fn peek_word(&self) -> &'t str {
        let end = self.rest.find(|ch: char| !ch.is_alphabetic());
        &self.rest[..end.unwrap_or(self.rest.len())]
    }

    /// Eats `word` when it comes next.
    fn eat(&mut self, word: &str) -> bool {
        let is_next = self.peek_word().eq_ignore_ascii_case(word);
        if is_next {
            self.advance(word.len());
        }
        is_next
    }

    /// Colours, stereotypes and links before or after what they belong to.
    fn read_looks(&mut self) {
        while let Some((token, used)) = read_look(self.rest) {
            self.push(token, used);
            let is_color = matches!(self.tokens.last(), Some(Token::Color(_)));
            // The colon after a colour is a bridge to a spot or a keyword, or starts an action.
            let bridged = self.rest.strip_prefix(':').filter(|_| is_color);
            if bridged.is_some_and(|rest| find_spot(rest).is_some() || is_condition(rest)) {
                self.advance(1);
            }
        }
    }

    /// Statements that a sign starts.
    fn read_marked(&mut self) -> Option<()> {
        let rest = self.rest;
        if let Some(spot) = find_spot(rest) {
            self.push(Token::Spot(spot.to_owned()), rest.len());
            return Some(());
        }
        match rest.chars().next()? {
            ':' => self.read_action(),
            '|' => {
                let (color, lane) = read_lane(rest)?;
                self.tokens.extend(color.map(Token::Color));
                self.push(Token::Lane(lane), rest.len());
                Some(())
            }
            '-' | '*' if !is_old_arrow(rest) => {
                if let Some((style, used)) = read_arrow(rest) {
                    self.push(Token::Arrow(style), used);
                    self.read_text();
                    return Some(());
                }
                let text = cut_looks(rest[1..].trim());
                self.push(
                    Token::Action(text.to_owned()),
                    rest.find(text)? + text.len(),
                );
                Some(())
            }
            _ => None,
        }
    }

    /// `:text;`, with the last semicolon that only looks follow.
    fn read_action(&mut self) -> Option<()> {
        let end = find_action_end(self.rest)?;
        let text = self.rest[1..end].to_owned();
        self.push(Token::Action(text), end + 1);
        Some(())
    }

    fn read_text(&mut self) {
        let text = self.rest.strip_suffix(';').unwrap_or(self.rest);
        if !text.is_empty() {
            self.tokens.push(Token::Text(text.to_owned()));
        }
        self.rest = "";
    }

    fn read_paren(&mut self) -> Option<()> {
        let used = paren_length(self.rest)?;
        let text = self.rest[1..used - 1].to_owned();
        self.push(Token::Paren(text), used);
        Some(())
    }

    fn read_phrase(&mut self) -> Option<()> {
        let end = self.rest.find(['(', '{', ';', '<']);
        let end = end.map_or(self.rest.len(), |end| end.max(1));
        let phrase: String = self.rest[..end].split_whitespace().collect();
        let phrase = phrase.to_ascii_lowercase();
        let (_, token) = PHRASES.into_iter().find(|(name, _)| *name == phrase)?;
        self.push(token, end);
        if let Some(label) = self.rest.strip_prefix('{') {
            let label = label.trim_end_matches([';', '}', ' ']);
            self.tokens.push(Token::Text(format!("{{{label}}}")));
            self.rest = "";
        }
        Some(())
    }

    fn read_worded(&mut self) -> Option<()> {
        let word = self.peek_word().to_ascii_lowercase();
        if let Some(symbol) = Symbol::find(&word) {
            let header = self.rest;
            self.advance(word.len());
            self.read_group(symbol)?;
            if !header.ends_with('{') {
                self.tokens.push(Token::NoBrace(header.to_owned()));
            }
            return Some(());
        }
        let token = match word.as_str() {
            "if" => Token::If,
            "elseif" => Token::ElseIf,
            "else" => Token::Else,
            "switch" => Token::Switch,
            "case" => Token::Case,
            "repeat" => Token::Repeat,
            "repeatwhile" => Token::RepeatWhile,
            "backward" => Token::Backward,
            "while" => Token::While,
            "note" => Token::Note,
            "floating" => Token::Floating,
            "link" => Token::ArrowColor,
            "label" | "goto" => return self.read_named(&word),
            "swimlane" => return self.read_swimlane(),
            "skinparam" | "hide" | "show" | "scale" | "autonumber" => {
                self.push(Token::Nothing, self.rest.len());
                return Some(());
            }
            _ => return None,
        };
        self.advance(word.len());
        let token = match token {
            Token::Else if self.eat("if") => Token::ElseIf,
            Token::Repeat if self.eat("while") => Token::RepeatWhile,
            token => token,
        };
        self.tokens.push(token);
        Some(())
    }

    fn read_named(&mut self, word: &str) -> Option<()> {
        self.advance(word.len());
        self.tokens.push(match word {
            "label" => Token::Label,
            _ => Token::Goto,
        });
        self.rest = self.rest.trim_end_matches([';', ' ']);
        self.read_text();
        Some(())
    }

    /// `swimlane #color name as label` in the form of the other syntax.
    fn read_swimlane(&mut self) -> Option<()> {
        self.advance("swimlane".len());
        self.read_looks();
        let lane = match self.rest.split_once(" as ") {
            Some((name, label)) => format!("{}|{}", name.trim(), label.trim()),
            None => self.rest.trim().to_owned(),
        };
        let is_named = !lane.is_empty();
        self.push(Token::Lane(lane), self.rest.len());
        is_named.then_some(())
    }

    fn read_group(&mut self, symbol: Symbol) -> Option<()> {
        self.tokens.push(Token::Open(symbol));
        self.read_looks();
        let rest = self.rest.strip_suffix('{').unwrap_or(self.rest).trim_end();
        let title = match rest.strip_prefix('"').and_then(|rest| rest.split_once('"')) {
            Some((title, _)) => title,
            None => cut_looks(rest).trim(),
        };
        self.tokens.push(Token::Text(title.to_owned()));
        self.rest = &rest[rest.find(title)? + title.len()..];
        self.rest = self.rest.trim_start_matches('"').trim_start();
        self.read_looks();
        self.rest.is_empty().then_some(())
    }

    /// Conditions, labels and looks, as every statement ends.
    fn finish(mut self) -> Tokens {
        loop {
            self.read_looks();
            match self.rest.chars().next() {
                None => return Some(self.tokens),
                Some('(') => self.read_paren()?,
                Some(';') => self.advance(1),
                Some(':') if self.tokens.contains(&Token::Note) => {
                    self.advance(1);
                    let text = self.rest.to_owned();
                    self.push(Token::Text(text), self.rest.len());
                }
                Some(':') => self.read_action()?,
                Some('-') => {
                    let (style, used) = read_arrow(self.rest)?;
                    self.push(Token::Arrow(style), used);
                    self.read_text();
                }
                Some(_) => self.read_keyword()?,
            }
        }
    }

    fn read_keyword(&mut self) -> Option<()> {
        let word = self.peek_word();
        let token = match word.to_ascii_lowercase().as_str() {
            "then" => Token::Then,
            "is" | "equal" | "equals" => Token::Is,
            "not" => Token::Not,
            "note" => Token::Note,
            "left" => Token::Side(Side::Left),
            "right" => Token::Side(Side::Right),
            "when" => {
                self.push(Token::When, word.len());
                self.read_text();
                return Some(());
            }
            "backward" => Token::Backward,
            "elseif" => Token::ElseIf,
            _ => return None,
        };
        self.push(token, word.len());
        Some(())
    }
}

/// `-->`, `-down->` and their like, which the old syntax has between its activities.
fn is_old_arrow(rest: &str) -> bool {
    let first = rest.split_whitespace().next().unwrap_or_default();
    first.starts_with("--") || first.contains("->") && read_arrow(rest).is_none()
}

pub(super) fn is_condition(rest: &str) -> bool {
    let word = rest.split(|ch: char| !ch.is_alphabetic()).next();
    let is_test = word.is_some_and(|word| ["if", "switch", "while"].contains(&word));
    is_test && !rest.trim_end().ends_with(';')
}

/// The letter in `(A)`, when nothing follows.
pub(super) fn find_spot(rest: &str) -> Option<&str> {
    let inner = rest.trim_end_matches(';').strip_prefix('(')?;
    let inner = inner.strip_suffix(')')?;
    let is_spot = (1..=2).contains(&inner.chars().count()) && inner != "*";
    is_spot.then_some(inner)
}

/// `->` or `-[style]->`.
pub(super) fn read_arrow(rest: &str) -> Option<(String, usize)> {
    if rest.starts_with("->") {
        return Some((String::new(), 2));
    }
    let inner = rest.strip_prefix("-[")?;
    let end = inner.find("]->")?;
    Some((inner[..end].to_owned(), end + 5))
}

pub(in crate::parser) fn read_look(rest: &str) -> Option<(Token, usize)> {
    if let Some(inner) = rest.strip_prefix("<<") {
        let end = inner.find(">>")?;
        return Some((Token::Stereotype(inner[..end].trim().to_owned()), end + 4));
    }
    if let Some(inner) = rest.strip_prefix("[[") {
        let end = inner.find("]]")?;
        return Some((Token::Link(inner[..end].to_owned()), end + 4));
    }
    let inner = rest.strip_prefix('#')?;
    let is_color = |ch: char| ch.is_alphanumeric() || matches!(ch, '|' | '\\' | '/' | '-');
    let end = inner.find(|ch| !is_color(ch)).unwrap_or(inner.len());
    (end > 0).then(|| (Token::Color(rest[..=end].to_owned()), end + 1))
}

/// The text before the stereotypes and links at its end.
pub(in crate::parser) fn cut_looks(text: &str) -> &str {
    let mut left = text.trim_end();
    loop {
        let open = match left {
            _ if left.ends_with(">>") => left.rfind("<<"),
            _ if left.ends_with("]]") => left.rfind("[["),
            _ => {
                let color = left.rfind(" #").map(|place| place + 1);
                color.filter(|place| {
                    read_look(&left[*place..]).is_some_and(|(_, used)| place + used == left.len())
                })
            }
        };
        match open {
            Some(open) => left = left[..open].trim_end(),
            None => return left,
        }
    }
}

/// The place of the semicolon that ends an action: only looks and a label may follow.
pub(super) fn find_action_end(text: &str) -> Option<usize> {
    let mut left = cut_looks(text);
    if left.ends_with(')')
        && let Some(open) = left.rfind(';')
    {
        let tail = cut_looks(left[open + 1..].trim_start());
        let starts = left[open + 1..].trim_start();
        let is_label = starts.starts_with('(') || starts.starts_with("<<");
        if is_label && !tail.is_empty() {
            left = &left[..=open];
        }
    }
    let left = left.trim_end();
    left.ends_with(';').then(|| left.len() - 1)
}

/// The length of `(...)` with its brackets, counting the ones inside.
fn paren_length(rest: &str) -> Option<usize> {
    let mut depth = 0_usize;
    for (place, ch) in rest.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(place + 1);
        }
    }
    None
}

/// The colour and the `name` or `name|label` of `|#color|name|label`.
fn read_lane(rest: &str) -> Option<(Option<String>, String)> {
    let inner = rest.strip_prefix('|')?;
    let (color, inner) = match read_look(inner.trim_start_matches('[')) {
        Some((Token::Color(color), used)) => {
            // A gradient may itself hold a bar.
            let (first, after) = inner.trim_start_matches('[').split_at(used);
            match after.trim_start_matches(']').strip_prefix('|') {
                Some(inner) => (Some(first.to_owned()), inner),
                None if after.starts_with(']') => (Some(first.to_owned()), &after[1..]),
                None => {
                    let inner = inner.trim_start_matches('[');
                    let (color, _) = color.split_once('|')?;
                    (Some(color.to_owned()), &inner[color.len() + 1..])
                }
            }
        }
        _ => (None, inner),
    };
    let (name, label) = inner.split_once('|')?;
    let label = label.trim_end().trim_end_matches('|');
    let lane = match label.trim().is_empty() {
        true => name.to_owned(),
        false => format!("{name}|{label}"),
    };
    (!name.trim().is_empty()).then_some((color, lane))
}
