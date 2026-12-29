//! Tokens of one line. Words are keywords only where the statement's first word makes them so.
//! Based on PlantUML MIT FactorySequenceNoteAcrossCommand and others. Copyright 2009-2024 Arnaud Roques.
use super::syntax::{ArrowText, GroupWord, LifeWord, Shorthand, SideWord};
use crate::sequence::model::{Body, Head, Kind, Mark, NoteShape, Side, Tip};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Token {
    Word(String),
    Quoted(String),
    Number(String),
    /// Everything after a colon.
    Text(String),
    /// Everything that is left of the line.
    Rest(String),
    Arrow(ArrowText),
    Stereotype(String),
    Color(String),
    Link(String),
    Anchor(String),
    Order(i64),
    Shorthand(Shorthand),
    And,
    Slash,
    Comma,
    Left,
    Right,
    Near,
    Open,
    As,
    Of,
    Is,
    Over,
    Across,
    Side(SideWord),
    Create,
    Kind(Kind),
    Note(NoteShape),
    Reference,
    Group(GroupWord),
    Life(LifeWord),
    Return,
    AutoNumber,
    Stop,
    Resume,
    Raise,
    AutoActivate,
    Switch(bool),
    Divider(String),
    Delay(String),
    Space(Option<f64>),
    Page,
    IgnorePages,
    Box,
    EndBox,
    Footbox,
    Unlinked,
    Url,
    Nothing,
}

type Tokens = Option<Vec<Token>>;

/// The line read as a message, if it has an arrow.
pub(super) fn read_message(line: &str) -> Tokens {
    let mut scanner = Scanner::new(line);
    let mut has_arrow = false;
    while !scanner.is_done() {
        if let Some(token) = scanner.read_border(has_arrow) {
            scanner.tokens.push(token);
            continue;
        }
        let shorthand = has_arrow.then(|| scanner.read_shorthand()).flatten();
        if let Some(token) = shorthand {
            scanner.tokens.push(token);
            continue;
        }
        if let Some((arrow, used)) = read_arrow(scanner.rest).filter(|_| !has_arrow) {
            has_arrow = true;
            // An arrow that nothing precedes comes from the left border.
            if matches!(scanner.tokens.last(), None | Some(Token::And)) {
                scanner.tokens.push(Token::Left);
            }
            scanner.push(Token::Arrow(arrow), used);
            continue;
        }
        scanner.read_common()?;
    }
    has_arrow.then_some(scanner.tokens)
}

/// The line read as any statement but a message.
pub(super) fn read_command(line: &str) -> Tokens {
    read_marked(line).or_else(|| read_worded(line))
}

fn read_marked(line: &str) -> Tokens {
    let token = if let Some(rest) = line.strip_prefix("==") {
        rest.strip_suffix("==")
            .map(|title| Token::Divider(title.trim_start().to_owned()))
    } else if let Some(rest) = line.strip_prefix("...").or_else(|| line.strip_prefix('…')) {
        let end = rest.strip_suffix("...").or_else(|| rest.strip_suffix('…'));
        let is_bare = rest.trim_matches('.').is_empty();
        match end {
            _ if is_bare => Some(Token::Delay(String::new())),
            end => end.map(|text| Token::Delay(text.to_owned())),
        }
    } else {
        read_space(line)
    };
    Some(vec![token?])
}

fn read_space(line: &str) -> Option<Token> {
    let rest = line.strip_prefix("||")?;
    if rest == "|" {
        return Some(Token::Space(None));
    }
    let height = rest.trim_end_matches('|').trim();
    let height = height.trim_end_matches("px").parse::<f64>().ok()?;
    Some(Token::Space(Some(height.clamp(0., 10_000.))))
}

/// Whether spaces follow a word.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Gap {
    Some,
    None,
}

fn read_worded(line: &str) -> Tokens {
    let mut scanner = Scanner::new(line);
    while let Some(token) = scanner.read_prefix() {
        scanner.push(token, 1);
    }
    let word = scanner.peek_word().to_ascii_lowercase();
    let gap = match scanner.rest[word.len()..].starts_with(char::is_whitespace) {
        true => Gap::Some,
        false => Gap::None,
    };
    scanner.advance(word.len());
    if let Some(shape) = read_note_shape(&word) {
        scanner.tokens.push(Token::Note(shape));
        return scanner.finish_with(note_keyword);
    }
    if let Some(group) = read_group(&word, scanner.rest) {
        scanner.tokens.push(Token::Group(group));
        return scanner.finish_group(gap);
    }
    if let Some(kind) = read_kind(&word) {
        scanner.tokens.push(Token::Kind(kind));
        return scanner.finish_with(declaration_keyword);
    }
    match word.as_str() {
        "activate" => scanner.tokens.push(Token::Life(LifeWord::Activate)),
        "deactivate" => scanner.tokens.push(Token::Life(LifeWord::Deactivate)),
        "destroy" => scanner.tokens.push(Token::Life(LifeWord::Destroy)),
        "create" => {
            scanner.tokens.push(Token::Create);
            if let Some(kind) = read_kind(&scanner.peek_word().to_ascii_lowercase()) {
                let length = scanner.peek_word().len();
                scanner.push(Token::Kind(kind), length);
            }
        }
        "return" => {
            scanner.tokens.push(Token::Return);
            return scanner.finish_return();
        }
        "ref" => scanner.tokens.push(Token::Reference),
        "autonumber" => {
            scanner.tokens.push(Token::AutoNumber);
            return scanner.finish_numbering();
        }
        "autoactivate" => scanner.tokens.push(Token::AutoActivate),
        "newpage" => {
            scanner.tokens.push(Token::Page);
            return scanner.finish_rest();
        }
        "box" => {
            scanner.tokens.push(Token::Box);
            return scanner.finish_box();
        }
        "url" => scanner.tokens.push(Token::Url),
        "hide" | "show" => return read_hide(word == "hide", scanner.rest),
        "footbox" => {
            scanner.tokens.push(Token::Footbox);
        }
        "ignore" if scanner.rest.trim().eq_ignore_ascii_case("newpage") => {
            return Some(vec![Token::IgnorePages]);
        }
        "ignore" | "autonewpage" | "skinparam" | "scale" | "!pragma" | "mainframe" => {
            return Some(vec![Token::Nothing]);
        }
        "end" | "endbox" => return Some(vec![Token::EndBox]),
        _ => return None,
    }
    scanner.finish_with(command_keyword)
}

fn read_hide(hide: bool, rest: &str) -> Tokens {
    let token = match rest.trim().to_ascii_lowercase().as_str() {
        "footbox" => vec![Token::Footbox, Token::Switch(!hide)],
        "unlinked" => vec![Token::Unlinked, Token::Switch(hide)],
        _ => return None,
    };
    Some(token)
}

fn read_kind(word: &str) -> Option<Kind> {
    [
        Kind::Participant,
        Kind::Actor,
        Kind::Boundary,
        Kind::Control,
        Kind::Entity,
        Kind::Database,
        Kind::Collections,
        Kind::Queue,
    ]
    .into_iter()
    .find(|kind| kind.name() == word)
}

fn read_note_shape(word: &str) -> Option<NoteShape> {
    match word {
        "note" => Some(NoteShape::Folded),
        "hnote" => Some(NoteShape::Hexagon),
        "rnote" => Some(NoteShape::Rectangle),
        _ => None,
    }
}

fn read_group(word: &str, rest: &str) -> Option<GroupWord> {
    if word == "end" && rest.trim().eq_ignore_ascii_case("box") {
        return None;
    }
    match word {
        "else" => Some(GroupWord::Else),
        "also" => Some(GroupWord::Also),
        "end" => Some(GroupWord::End),
        _ => [
            "opt",
            "alt",
            "loop",
            "par",
            "par2",
            "break",
            "critical",
            "group",
            "partition",
        ]
        .into_iter()
        .find(|name| *name == word)
        .map(GroupWord::Open),
    }
}

type Keywords = fn(&str) -> Option<Token>;

fn declaration_keyword(word: &str) -> Option<Token> {
    (word == "as").then_some(Token::As)
}

fn note_keyword(word: &str) -> Option<Token> {
    Some(match word {
        "left" => Token::Side(SideWord::Left),
        "right" => Token::Side(SideWord::Right),
        "top" => Token::Side(SideWord::Top),
        "bottom" => Token::Side(SideWord::Bottom),
        "of" | "on" => Token::Of,
        "over" => Token::Over,
        "across" => Token::Across,
        _ => return None,
    })
}

fn command_keyword(word: &str) -> Option<Token> {
    Some(match word {
        "as" => Token::As,
        "of" | "for" => Token::Nothing,
        "is" => Token::Is,
        "over" => Token::Over,
        "on" => Token::Switch(true),
        "off" => Token::Switch(false),
        _ => return None,
    })
}

struct Scanner<'t> {
    rest: &'t str,
    tokens: Vec<Token>,
}

impl<'t> Scanner<'t> {
    fn new(line: &'t str) -> Self {
        Self {
            rest: line.trim(),
            tokens: Vec::new(),
        }
    }

    fn is_done(&self) -> bool {
        self.rest.is_empty()
    }

    fn advance(&mut self, used: usize) {
        self.rest = self.rest[used..].trim_start();
    }

    fn push(&mut self, token: Token, used: usize) {
        self.tokens.push(token);
        self.advance(used);
    }

    fn peek_word(&self) -> &'t str {
        let end = self.rest.find(|ch: char| !is_name(ch));
        &self.rest[..end.unwrap_or(self.rest.len())]
    }

    fn read_prefix(&self) -> Option<Token> {
        match self.rest.as_bytes().first()? {
            b'&' => Some(Token::And),
            b'/' => Some(Token::Slash),
            _ => None,
        }
    }

    /// `[`, `]` and `?` stand for the outside, next to an arrow.
    fn read_border(&mut self, after_arrow: bool) -> Option<Token> {
        let is_first = !after_arrow && self.tokens.iter().all(|token| *token == Token::And);
        let is_last = matches!(self.tokens.last(), Some(Token::Arrow(_)));
        if !(is_first || is_last) || self.rest.starts_with("[[") {
            return None;
        }
        let token = match self.rest.as_bytes().first()? {
            b'[' => Token::Left,
            b']' => Token::Right,
            b'?' => Token::Near,
            _ => return None,
        };
        self.advance(1);
        Some(token)
    }

    fn read_shorthand(&mut self) -> Option<Token> {
        let shorthand = match self.rest.as_bytes().get(..2)? {
            b"++" => Shorthand::Activate,
            b"--" => Shorthand::Deactivate,
            b"**" => Shorthand::Create,
            b"!!" => Shorthand::Destroy,
            _ => return None,
        };
        self.advance(2);
        Some(Token::Shorthand(shorthand))
    }

    /// Names, colours, links and the rest that look the same in every statement.
    fn read_common(&mut self) -> Option<()> {
        let rest = self.rest;
        let enclosed = |open: &str, close: &str| {
            let content = rest.strip_prefix(open)?;
            let length = content.find(close)?;
            Some((
                content[..length].to_owned(),
                length + open.len() + close.len(),
            ))
        };
        let (token, used) = match rest.as_bytes()[0] {
            b':' => (Token::Text(rest[1..].trim().to_owned()), rest.len()),
            b',' => (Token::Comma, 1),
            b'&' => (Token::And, 1),
            b'"' => enclosed("\"", "\"").map(|(text, used)| (Token::Quoted(text), used))?,
            b'<' => read_stereotype(rest)?,
            b'[' if rest.starts_with("[[") => {
                enclosed("[[", "]]").map(|(text, used)| (Token::Link(text), used))?
            }
            b'[' if rest == "[" => (Token::Open, 1),
            b'{' => enclosed("{", "}").map(|(text, used)| (Token::Anchor(text), used))?,
            b'#' => {
                let used = color_length(rest);
                (Token::Color(rest[..used].to_owned()), used)
            }
            _ => {
                let word = self.peek_word();
                if word.is_empty() {
                    return None;
                }
                let follows_name =
                    matches!(self.tokens.last(), Some(Token::Word(_) | Token::Quoted(_)));
                let token = match follows_name && word.eq_ignore_ascii_case("as") {
                    true => Token::As,
                    false => Token::Word(word.to_owned()),
                };
                (token, word.len())
            }
        };
        self.push(token, used);
        Some(())
    }

    fn finish_with(mut self, keywords: Keywords) -> Tokens {
        while !self.is_done() {
            let word = self.peek_word().to_ascii_lowercase();
            let is_name = matches!(self.tokens.last(), Some(Token::As | Token::Comma));
            if word == "order"
                && let Some((order, used)) = read_order(self.rest)
            {
                self.push(Token::Order(order), used);
                continue;
            }
            // "note over of A" names A.
            if word == "of"
                && self.tokens.last() == Some(&Token::Over)
                && self.rest.len() > word.len()
            {
                self.advance(word.len());
                continue;
            }
            match keywords(&word).filter(|_| !is_name) {
                Some(Token::Nothing) => self.advance(word.len()),
                Some(token) => self.push(token, word.len()),
                None => self.read_common()?,
            }
        }
        Some(self.tokens)
    }

    fn finish_rest(mut self) -> Tokens {
        if !self.is_done() {
            self.push(Token::Rest(self.rest.to_owned()), self.rest.len());
        }
        Some(self.tokens)
    }

    fn finish_return(mut self) -> Tokens {
        if self.rest.starts_with('#') && color_length(self.rest) > 1 {
            self.read_common()?;
        }
        self.finish_rest()
    }

    /// The colour of the corner, right behind the word, and that of the frame, after a gap.
    /// Without the first one an empty colour stands in its place.
    fn finish_group(mut self, gap: Gap) -> Tokens {
        let has_frame_color_only = gap == Gap::Some && self.rest.starts_with('#');
        if has_frame_color_only {
            self.tokens.push(Token::Color(String::new()));
        }
        for _ in usize::from(has_frame_color_only)..2 {
            let used = match self.rest.starts_with('#') {
                true => color_length(self.rest),
                false => 0,
            };
            let ends = self.rest[used..].starts_with([' ', '\t', '#']) || used == self.rest.len();
            if used > 1 && ends {
                self.push(Token::Color(self.rest[..used].to_owned()), used);
            }
        }
        self.finish_rest()
    }

    fn finish_box(mut self) -> Tokens {
        if self.rest.starts_with('"') {
            return self.finish_with(|_| None);
        }
        let color = self
            .rest
            .char_indices()
            .rev()
            .find(|(place, ch)| {
                let before = self.rest[..*place].chars().next_back();
                *ch == '#' && before.is_none_or(char::is_whitespace)
            })
            .map(|(place, _)| place)
            .filter(|place| color_length(&self.rest[*place..]) == self.rest.len() - place);
        let title_end = color.unwrap_or(self.rest.len());
        let title = self.rest[..title_end].trim_start();
        let mut tail = self.rest[title_end..].trim();
        let mut title = title;
        if let Some((name, stereotype)) = title.split_once("<<") {
            self.tokens.push(Token::Rest(name.trim().to_owned()));
            let name = stereotype.split(">>").next().unwrap_or("");
            self.tokens.push(Token::Stereotype(name.to_owned()));
            title = "";
        }
        if !title.trim().is_empty() {
            self.tokens.push(Token::Rest(title.to_owned()));
        }
        while !tail.is_empty() {
            let used = color_length(tail);
            self.tokens.push(Token::Color(tail[..used].to_owned()));
            tail = tail[used..].trim();
        }
        Some(self.tokens)
    }

    fn finish_numbering(mut self) -> Tokens {
        while !self.is_done() {
            let end = self.rest.find(char::is_whitespace);
            let word = &self.rest[..end.unwrap_or(self.rest.len())];
            let is_number = word.starts_with(|ch: char| ch.is_ascii_digit())
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || b".:;,_-".contains(&byte));
            match word.to_ascii_lowercase().as_str() {
                "stop" => self.push(Token::Stop, word.len()),
                "resume" => self.push(Token::Resume, word.len()),
                "inc" => self.push(Token::Raise, word.len()),
                _ if is_number => self.push(Token::Number(word.to_owned()), word.len()),
                _ => self.read_common()?,
            }
        }
        Some(self.tokens)
    }
}

pub(super) fn is_name(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '.' | '@' | '$' | '%' | '\u{300}'..='\u{36f}')
}

fn read_order(rest: &str) -> Option<(i64, usize)> {
    let digits = rest.get(5..)?.trim_start();
    let end = digits.find(|ch: char| !(ch.is_ascii_digit() || ch == '-'));
    let end = end.unwrap_or(digits.len());
    let order = digits[..end].parse().ok()?;
    Some((order, rest.len() - digits.len() + end))
}

fn read_stereotype(rest: &str) -> Option<(Token, usize)> {
    let content = rest.strip_prefix("<<")?;
    let mut length = content.find(">>")?;
    // The name of an icon ends in one more bracket.
    while content[length + 1..].starts_with(">>") {
        length += 1;
    }
    Some((Token::Stereotype(content[..length].to_owned()), length + 4))
}

/// `#name`, `#a|b` and `#a;line:b;text:c`.
fn color_length(rest: &str) -> usize {
    let end = rest[1..].find(|ch: char| {
        !(ch.is_alphanumeric()
            || matches!(ch, '|' | '/' | '\\' | '-' | ';' | ':' | '.' | '?' | '_'))
    });
    let end = end.map_or(rest.len(), |end| end + 1);
    // A colon that ends the colour starts the text of a note.
    let color = rest[..end].trim_end_matches(':');
    match color.split_once(':') {
        Some((plain, _)) if !color.contains(';') && !is_line_style(color) => plain.len(),
        _ => color.len(),
    }
}

fn is_line_style(color: &str) -> bool {
    ["line", "text", "back", "header", "?"]
        .iter()
        .any(|name| color.trim_start_matches('#').starts_with(name))
}

fn read_arrow(rest: &str) -> Option<(ArrowText, usize)> {
    let mut reader = Reader { rest };
    let mut left = Head {
        slant: reader.read_slant(),
        ..Head::default()
    };
    left.mark = reader.read_mark();
    left.tip = reader.read_left_tip();
    let (dashes, style) = reader.read_body()?;
    let mut right = Head {
        tip: reader.read_right_tip(),
        ..Head::default()
    };
    right.mark = reader.read_last_mark();
    right.slant = reader.read_slant();
    let ends = [left.tip.is_some(), right.tip.is_some()];
    let marks = [left.mark.is_some(), right.mark.is_some()];
    if ends.into_iter().chain(marks).all(|has_end| !has_end) {
        return None;
    }
    let mut arrow = ArrowText {
        left,
        right,
        body: if dashes > 1 {
            Body::Dashed
        } else {
            Body::Solid
        },
        color: None,
    };
    for word in style.split([',', ';']).map(str::trim) {
        match word.to_ascii_lowercase().as_str() {
            "" | "plain" | "bold" => {}
            "dashed" => arrow.body = Body::Dashed,
            "dotted" => arrow.body = Body::Dotted,
            "hidden" => arrow.body = Body::Hidden,
            _ => arrow.color = Some(word.to_owned()),
        }
    }
    Some((arrow, rest.len() - reader.rest.len()))
}

struct Reader<'t> {
    rest: &'t str,
}
impl Reader<'_> {
    fn take(&mut self, text: &str) -> bool {
        match self.rest.strip_prefix(text) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn read_slant(&mut self) -> u16 {
        let number = self
            .rest
            .strip_prefix('(')
            .and_then(|rest| rest.split_once(')'))
            .and_then(|(digits, rest)| Some((digits.parse::<u16>().ok()?, rest)));
        let Some((slant, rest)) = number else {
            return 0;
        };
        self.rest = rest;
        slant.min(1000)
    }

    fn read_mark(&mut self) -> Option<Mark> {
        let (mark, rest) = split_mark(self.rest)?;
        rest.starts_with(['<', '-', '/', '\\']).then(|| {
            self.rest = rest;
            mark
        })
    }

    /// A letter right after an arrow is a mark when nothing or a border follows it.
    fn read_last_mark(&mut self) -> Option<Mark> {
        let (mark, rest) = split_mark(self.rest)?;
        let ends = rest.is_empty() || rest.starts_with([' ', '\t', ']', '?', '(']);
        ends.then(|| {
            self.rest = rest;
            mark
        })
    }

    fn read_left_tip(&mut self) -> Option<Tip> {
        [
            ("<<", Tip::Open(Side::Whole)),
            ("<", Tip::Filled(Side::Whole)),
            ("//", Tip::Open(Side::Upper)),
            ("/", Tip::Filled(Side::Upper)),
            ("\\\\", Tip::Open(Side::Lower)),
            ("\\", Tip::Filled(Side::Lower)),
        ]
        .into_iter()
        .find(|(text, _)| self.take(text))
        .map(|(_, tip)| tip)
    }

    fn read_right_tip(&mut self) -> Option<Tip> {
        [
            (">>", Tip::Open(Side::Whole)),
            (">", Tip::Filled(Side::Whole)),
            ("\\\\", Tip::Open(Side::Upper)),
            ("\\", Tip::Filled(Side::Upper)),
            ("//", Tip::Open(Side::Lower)),
            ("/", Tip::Filled(Side::Lower)),
        ]
        .into_iter()
        .find(|(text, _)| self.take(text))
        .map(|(_, tip)| tip)
    }

    /// The number of dashes, and the text in brackets between them.
    fn read_body(&mut self) -> Option<(usize, String)> {
        let before = self.read_dashes();
        let styled = self
            .rest
            .strip_prefix('[')
            .and_then(|rest| rest.split_once(']'))
            .filter(|(style, _)| !style.is_empty() && !style.starts_with('['));
        let Some((style, rest)) = styled.filter(|(_, rest)| before > 0 || rest.starts_with('-'))
        else {
            return (before > 0).then(|| (before, String::new()));
        };
        let style = style.to_owned();
        self.rest = rest;
        Some((before + self.read_dashes(), style))
    }

    fn read_dashes(&mut self) -> usize {
        let rest = self.rest.trim_start_matches('-');
        let count = self.rest.len() - rest.len();
        self.rest = rest;
        count
    }
}

fn split_mark(rest: &str) -> Option<(Mark, &str)> {
    if let Some(rest) = rest.strip_prefix(['o', 'O']) {
        return Some((Mark::Circle, rest));
    }
    let rest = rest.strip_prefix(['x', 'X'])?;
    Some((Mark::Cross, rest))
}
