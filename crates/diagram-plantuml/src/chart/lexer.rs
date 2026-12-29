//! The parts of a line in a chart.
//! Based on PlantUML MIT ChartDiagramFactory, ChartDiagram, ChartAxis and others. Copyright 2009-2024 Arnaud Roques.
use super::syntax::{AxisName, Grouping, Kind, Number, Orientation, Side};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Token<'i> {
    Axis(AxisName),
    Series(Kind),
    StackMode,
    Grouping(Grouping),
    Legend,
    Side(Side),
    OrientationWord,
    Orientation(Orientation),
    Annotation,
    At,
    Ticks,
    Spacing,
    TitleAtEnd,
    Grid,
    Labels,
    SecondAxis,
    Number(Number<'i>),
    Quoted(&'i str),
    Text(&'i str),
    /// Without `<<` and `>>`.
    Stereotype(&'i str),
    Color(&'i str),
    Arrow,
    Comma,
    Colon,
    OpenList,
    CloseList,
    OpenPair,
    ClosePair,
}

pub(crate) type Spanned<'i> = (usize, Token<'i>, usize);

/// Beyond this, the digits of a value say nothing.
const LARGEST: f64 = 1e15;

const WORDS: [(&str, Token<'static>); 31] = [
    ("h-axis", Token::Axis(AxisName::Horizontal)),
    ("x-axis", Token::Axis(AxisName::Horizontal)),
    ("v-axis", Token::Axis(AxisName::Vertical)),
    ("y-axis", Token::Axis(AxisName::Vertical)),
    ("v2-axis", Token::Axis(AxisName::Second)),
    ("y2-axis", Token::Axis(AxisName::Second)),
    ("bar", Token::Series(Kind::Bar)),
    ("line", Token::Series(Kind::Line)),
    ("area", Token::Series(Kind::Area)),
    ("scatter", Token::Series(Kind::Scatter)),
    ("stackmode", Token::StackMode),
    ("grouped", Token::Grouping(Grouping::Grouped)),
    ("stacked", Token::Grouping(Grouping::Stacked)),
    ("legend", Token::Legend),
    ("left", Token::Side(Side::Left)),
    ("right", Token::Side(Side::Right)),
    ("top", Token::Side(Side::Top)),
    ("bottom", Token::Side(Side::Bottom)),
    ("orientation", Token::OrientationWord),
    ("vertical", Token::Orientation(Orientation::Vertical)),
    ("horizontal", Token::Orientation(Orientation::Horizontal)),
    ("annotation", Token::Annotation),
    ("at", Token::At),
    ("ticks", Token::Ticks),
    ("spacing", Token::Spacing),
    ("label-top", Token::TitleAtEnd),
    ("label-right", Token::TitleAtEnd),
    ("grid", Token::Grid),
    ("labels", Token::Labels),
    ("v2", Token::SecondAxis),
    ("y2", Token::SecondAxis),
];

pub(crate) fn read_tokens(line: &str) -> Result<Vec<Spanned<'_>>, String> {
    let mut tokens = Vec::new();
    let mut cursor = 0;
    // What ends the free text being read, if any.
    let mut closing = None;
    while let Some(first) = line[cursor..].chars().next() {
        if first.is_whitespace() {
            cursor += first.len_utf8();
            continue;
        }
        let rest = &line[cursor..];
        let found = match closing {
            Some(closing) => read_item(rest, closing),
            None => read_word(rest),
        };
        let (length, token) = found.ok_or_else(|| format!("unexpected {first:?}"))?;
        closing = match (token, closing) {
            (Token::OpenList, _) => Some(']'),
            (Token::OpenPair, None) => Some(')'),
            (Token::CloseList, _) | (Token::ClosePair, Some(')')) => None,
            _ => closing,
        };
        tokens.push((cursor, token, cursor + length));
        cursor += length;
    }
    Ok(tokens)
}

/// Reads outside brackets.
fn read_word(rest: &str) -> Option<(usize, Token<'_>)> {
    let first = rest.chars().next()?;
    match first {
        '"' => return read_quoted(rest),
        '[' => return Some((1, Token::OpenList)),
        '(' => return Some((1, Token::OpenPair)),
        '<' => {
            let end = rest.find(">>").filter(|_| rest.starts_with("<<"))?;
            return Some((end + 2, Token::Stereotype(rest[2..end].trim())));
        }
        '#' => {
            let is_name = |ch: char| ch.is_alphanumeric() || ch == '_';
            let end = rest[1..]
                .find(|ch| !is_name(ch))
                .map_or(rest.len(), |end| end + 1);
            return Some((end, Token::Color(&rest[1..end])));
        }
        _ => {}
    }
    if rest.starts_with("-->") {
        return Some((3, Token::Arrow));
    }
    if rest.starts_with("->") {
        return Some((2, Token::Arrow));
    }
    if first.is_ascii_digit() || "-.".contains(first) {
        let is_part = |ch: char| ch.is_ascii_digit() || ch == '.';
        let end = rest[1..]
            .find(|ch| !is_part(ch))
            .map_or(rest.len(), |end| end + 1);
        return Some((end, Token::Number(read_number(&rest[..end])?)));
    }
    let is_end = |ch: char| ch.is_whitespace() || "\"[(<#".contains(ch);
    let end = rest.find(is_end).unwrap_or(rest.len());
    let word = rest[..end].to_ascii_lowercase();
    let (_, token) = WORDS.iter().find(|(name, _)| *name == word)?;
    Some((end, *token))
}

/// Reads in a list or a place; text goes on up to the next comma.
fn read_item(rest: &str, closing: char) -> Option<(usize, Token<'_>)> {
    match rest.chars().next()? {
        '"' => return read_quoted(rest),
        ',' => return Some((1, Token::Comma)),
        ':' => return Some((1, Token::Colon)),
        '(' => return Some((1, Token::OpenPair)),
        ')' => return Some((1, Token::ClosePair)),
        ']' => return Some((1, Token::CloseList)),
        _ => {}
    }
    let is_part = |ch: char| ch.is_ascii_digit() || "+-.eE".contains(ch);
    let digits = rest.find(|ch| !is_part(ch)).unwrap_or(rest.len());
    let after = rest[digits..].trim_start();
    let is_tick = after
        .strip_prefix(':')
        .is_some_and(|after| after.trim_start().starts_with('"'));
    if (after.starts_with([',', ')', ']']) || is_tick)
        && let Some(number) = read_number(&rest[..digits])
    {
        return Some((digits, Token::Number(number)));
    }
    let end = rest.find([',', closing]).unwrap_or(rest.len());
    let text = rest[..end].trim_end();
    Some((text.len(), Token::Text(text)))
}

fn read_quoted(rest: &str) -> Option<(usize, Token<'_>)> {
    let end = rest[1..].find('"')?;
    Some((end + 2, Token::Quoted(&rest[1..=end])))
}

fn read_number(text: &str) -> Option<Number<'_>> {
    let value = text
        .parse()
        .ok()
        .filter(|value: &f64| value.abs() <= LARGEST)?;
    Some(Number { value, text })
}
