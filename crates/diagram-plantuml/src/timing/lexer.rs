//! The parts of a line in a timing diagram.
//! Based on PlantUML MIT TimingDiagramFactory and others. Copyright 2009-2024 Arnaud Roques.
use super::{syntax::Stamp, time::Instant};
use crate::{
    gantt::time::Day,
    kit::line::{Link, paint_length, read_link},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token<'i> {
    /// A word the grammar knows, where it is no name.
    Word(&'static str),
    /// The name of a player or a state, or a number.
    Name(&'i str),
    Quoted(&'i str),
    Stamp(Stamp<'i>),
    /// `@` and a time
    At(Stamp<'i>),
    /// `@` and a player
    Turn(&'i str),
    /// `:name` after `as`
    Mark(&'i str),
    Stereotype(&'i str),
    Color(&'i str),
    /// `{a,b}`
    Pair(&'i str, &'i str),
    Comma,
    Arrow(Link<'i>),
    /// `<->`
    Span(Link<'i>),
    /// What follows a colon or, in a note, the first line.
    Text(&'i str),
}

pub(crate) type Spanned<'i> = (usize, Token<'i>, usize);

const WORDS: [&str; 41] = [
    "analog",
    "and",
    "as",
    "axis",
    "between",
    "binary",
    "bottom",
    "clock",
    "compact",
    "concise",
    "date",
    "every",
    "format",
    "from",
    "has",
    "height",
    "hide",
    "highlight",
    "is",
    "manual",
    "mode",
    "multiple",
    "note",
    "num",
    "of",
    "offset",
    "on",
    "period",
    "pixel",
    "pixels",
    "pulse",
    "rectangle",
    "robust",
    "scale",
    "ticks",
    "time",
    "timeaxis",
    "to",
    "top",
    "use",
    "with",
];

const KINDS: [&str; 6] = [
    "analog",
    "binary",
    "clock",
    "concise",
    "rectangle",
    "robust",
];

/// Splits `line`; an unknown character is an error that names it.
pub(crate) fn split(line: &str) -> Result<Vec<Spanned<'_>>, String> {
    let mut tokens: Vec<Spanned<'_>> = Vec::new();
    let mut at = line.len() - line.trim_start().len();
    while let Some(ch) = line[at..].chars().next() {
        let rest = &line[at..];
        let last = tokens.last().map(|(_, token, _)| *token);
        if ch == '\n' || !ch.is_whitespace() && !(ch == '-' && last == Some(Token::Word("time"))) {
            let context = Context {
                last,
                is_highlight: matches!(tokens.first(), Some((_, Token::Word("highlight"), _))),
            };
            let (token, length) = context
                .read(rest)
                .ok_or_else(|| format!("unexpected {ch:?} at column {}", at + 1))?;
            tokens.push((at, token, at + length));
            at += length;
        } else {
            at += ch.len_utf8();
        }
    }
    Ok(tokens)
}

/// What stands before a token.
struct Context<'i> {
    last: Option<Token<'i>>,
    is_highlight: bool,
}

type Found<'i> = Option<(Token<'i>, usize)>;

impl<'i> Context<'i> {
    fn read(&self, rest: &'i str) -> Found<'i> {
        if self.takes_time()
            && let Some((stamp, length)) = read_stamp(rest)
        {
            return Some((Token::Stamp(stamp), length));
        }
        match rest.chars().next()? {
            ':' if self.last == Some(Token::Word("as")) => {
                let length = name_length(&rest[1..], "");
                (length > 0).then(|| (Token::Mark(&rest[1..=length]), length + 1))
            }
            ':' | '\n' => Some((Token::Text(rest[1..].trim()), rest.len())),
            ',' => Some((Token::Comma, 1)),
            '"' => {
                let end = rest[1..].find('"')?;
                Some((Token::Quoted(&rest[1..=end]), end + 2))
            }
            '@' => {
                if let Some((stamp, length)) = read_stamp(&rest[1..]) {
                    return Some((Token::At(stamp), length + 1));
                }
                let length = name_length(&rest[1..], "");
                (length > 0).then(|| (Token::Turn(&rest[1..=length]), length + 1))
            }
            '#' => {
                let length = paint_length(rest);
                (length > 0).then(|| (Token::Color(&rest[..length]), length))
            }
            '{' => read_special(rest),
            '<' if rest.starts_with("<<") => {
                let end = rest.find(">>")?;
                Some((Token::Stereotype(rest[2..end].trim()), end + 2))
            }
            '<' => {
                let (link, length) = read_shaft(&rest[1..])?;
                Some((Token::Span(link), length + 1))
            }
            _ => self.read_word(rest).or_else(|| {
                let (link, length) = read_shaft(rest)?;
                Some((Token::Arrow(link), length))
            }),
        }
    }

    /// At the start of a line, and around the `to` of a highlight.
    fn takes_time(&self) -> bool {
        match self.last {
            None => true,
            Some(Token::Word("highlight" | "to")) => self.is_highlight,
            _ => false,
        }
    }

    fn read_word(&self, rest: &'i str) -> Found<'i> {
        let is_state = matches!(self.last, Some(Token::Word("is" | "has") | Token::Comma));
        let is_number = matches!(
            self.last,
            Some(Token::Word("between" | "and" | "from" | "to"))
        );
        let length = name_length(rest, if is_state || is_number { "-" } else { "" });
        if length == 0 {
            return None;
        }
        let word = &rest[..length];
        let known = WORDS.iter().find(|known| known.eq_ignore_ascii_case(word));
        let token = match known.filter(|_| !self.is_name(&rest[length..])) {
            Some(known) => Token::Word(known),
            None => Token::Name(word),
        };
        Some((token, length))
    }

    /// Whether the next word, with `after` behind it, is a name even if the grammar knows it.
    fn is_name(&self, after: &str) -> bool {
        match self.last {
            None => {
                let after = after.trim_start();
                let next = &after[..name_length(after, "")];
                after.starts_with(['@', '-', '<'])
                    || ["is", "has", "ticks"].contains(&next.to_ascii_lowercase().as_str())
            }
            Some(Token::Word(word)) => {
                KINDS.contains(&word) || matches!(word, "as" | "of" | "is" | "has")
            }
            Some(Token::Arrow(_) | Token::Comma) => true,
            _ => false,
        }
    }
}

fn name_length(text: &str, more: &str) -> usize {
    let is_part = |ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '.') || more.contains(ch);
    text.find(|ch: char| !is_part(ch)).unwrap_or(text.len())
}

/// `{hidden}`, `{...}`, `{-}`, `{?}` or `{a,b}`.
fn read_special(rest: &str) -> Found<'_> {
    let length = rest.find('}')? + 1;
    let token = match rest[1..length - 1].split_once(',') {
        Some((first, second)) => Token::Pair(first.trim(), second.trim()),
        None => Token::Name(&rest[..length]),
    };
    Some((token, length))
}

/// `-->`, or `-[#red,dashed]->`.
fn read_shaft(rest: &str) -> Option<(Link<'_>, usize)> {
    let dashes = |text: &str| text.len() - text.trim_start_matches('-').len();
    let first = dashes(rest);
    let after = &rest[first..];
    let (style, used) = match after.strip_prefix('[') {
        Some(inside) => {
            let end = inside.find(']')?;
            (&inside[..end], end + 2)
        }
        None => ("", 0),
    };
    let length = first + used + dashes(&after[used..]);
    let is_shaft = first > 0 && rest[length..].starts_with('>');
    is_shaft.then(|| (read_link(style), length + 1))
}

fn read_stamp(rest: &str) -> Option<(Stamp<'_>, usize)> {
    if let Some(mark) = rest.strip_prefix(':') {
        let name = name_length(mark, "");
        let shift = &mark[name..];
        let sign = usize::from(shift.starts_with(['+', '-']));
        let digits = number_length(&shift[sign..]);
        let shift = &shift[..if digits > 0 { sign + digits } else { 0 }];
        let length = 1 + name + shift.len();
        return (name > 0).then(|| (Stamp::Mark(&mark[..name], Instant::read(shift)), length));
    }
    read_triple(rest, '/')
        .and_then(|([year, month, day], length)| {
            let year = i32::try_from(year).ok()?;
            let day = Day::of(year, month as i32, day as i32)?;
            Some((Stamp::Date(day), length))
        })
        .or_else(|| {
            let ([hours, minutes, seconds], length) = read_triple(rest, ':')?;
            let time = Instant::of_seconds(hours * 3600 + minutes * 60 + seconds);
            Some((Stamp::Clock(time), length))
        })
        .or_else(|| read_beat(rest))
        .or_else(|| {
            let plus = usize::from(rest.starts_with('+'));
            let minus = usize::from(rest[plus..].starts_with('-'));
            let digits = number_length(&rest[plus + minus..]);
            let length = plus + minus + digits;
            let time = Instant::read(&rest[plus..length]).filter(|_| digits > 0)?;
            let stamp = match plus {
                0 => Stamp::At(time),
                _ => Stamp::After(time),
            };
            Some((stamp, length))
        })
}

/// `clk*3`
fn read_beat(rest: &str) -> Option<(Stamp<'_>, usize)> {
    let name = name_length(rest, "");
    let digits = rest[name..].strip_prefix('*').map(digit_count)?;
    let length = name + 1 + digits;
    let count = rest[name + 1..length].parse().ok()?;
    (name > 0).then_some((Stamp::Beat(&rest[..name], count), length))
}

fn digit_count(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

/// Of a number that starts with a digit or a point.
fn number_length(text: &str) -> usize {
    let whole = digit_count(text);
    match text[whole..].strip_prefix('.').map(digit_count) {
        Some(fraction) if whole + fraction > 0 => whole + 1 + fraction,
        _ => whole,
    }
}

fn read_triple(rest: &str, separator: char) -> Option<([i64; 3], usize)> {
    let mut length = 0;
    let mut parts = [0; 3];
    for (index, part) in parts.iter_mut().enumerate() {
        let digits = digit_count(&rest[length..]);
        let number = &rest[length..length + digits];
        *part = number.parse().ok().filter(|_| digits <= 6)?;
        length += digits;
        if index < 2 {
            rest[length..].strip_prefix(separator)?;
            length += 1;
        }
    }
    Some((parts, length))
}
