//! The parts of a line in a tree diagram.
//! Based on PlantUML MIT CommandMindMapPlus and others. Copyright 2009-2024 Arnaud Roques.
use super::syntax::{Family, Mark, Side};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token<'i> {
    Marker(&'i str),
    Mark(Mark<'i>),
    Text(&'i str),
    /// The text in `"text" as name`.
    Quoted(&'i str),
    As,
    Stereotype(&'i str),
    /// A word in a line without a marker.
    Word(&'i str),
    /// `side` or `direction`
    Direction,
    Color(&'i str),
    Arrow,
}

pub(crate) type Spanned<'i> = (usize, Token<'i>, usize);

/// Splits a statement, whose text may go on for several lines.
pub(crate) fn split(statement: &str, family: Family) -> Vec<Spanned<'_>> {
    let tokens = match read_marker(statement) {
        Some(marker) => split_node(marker, &statement[marker.len()..], family),
        None => split_words(statement),
    };
    let place = |part: &str| part.as_ptr() as usize - statement.as_ptr() as usize;
    tokens
        .into_iter()
        .map(|(part, token)| (place(part), token, place(part) + part.len()))
        .collect()
}

/// Whether `line` begins a node whose text goes on until a line that ends with `;`.
pub(super) fn opens_block(line: &str, family: Family) -> bool {
    let rest = read_marker(line).map(|marker| read_marks(&line[marker.len()..], family).1);
    rest.is_some_and(|rest| rest.starts_with(':')) && !closes_block(line)
}

pub(super) fn closes_block(line: &str) -> bool {
    split_stereotypes(line).0.trim_end().ends_with(';')
}

/// The marker with the spaces before it.
fn read_marker(line: &str) -> Option<&str> {
    let start = line.len() - line.trim_start().len();
    let marks = &line[start..];
    if marks.starts_with('0') && !marks[1..].starts_with(|ch: char| ch.is_alphanumeric()) {
        return Some(&line[..start + 1]);
    }
    let kinds: [&[char]; 2] = [&['*', '#'], &['+', '-']];
    let length = kinds
        .iter()
        .map(|kind| marks.len() - marks.trim_start_matches(*kind).len())
        .find(|length| *length > 0)?;
    Some(&line[..start + length])
}

fn read_mark(rest: &str) -> Option<(&str, Mark<'_>)> {
    let after = rest.get(1..).unwrap_or_default();
    let ends = after.is_empty() || after.starts_with([' ', '\t', '_', '[', '(', ':']);
    match rest.chars().next()? {
        '_' => Some((&rest[..1], Mark::Bare)),
        '<' if ends => Some((&rest[..1], Mark::Side(Side::Left))),
        '>' if ends => Some((&rest[..1], Mark::Side(Side::Right))),
        '[' if after.starts_with('#') => {
            let end = after.find(']')?;
            Some((&rest[..end + 2], Mark::Color(&after[..end])))
        }
        '(' => {
            let end = after.find(')')?;
            let code = &after[..end];
            is_name(code).then_some((&rest[..end + 2], Mark::Code(code)))
        }
        _ => None,
    }
}

/// The marks that `rest` begins with, and what follows. A mind map knows a color and then `_`; anything else belongs
/// to the text.
fn read_marks(rest: &str, family: Family) -> (Vec<(&str, Mark<'_>)>, &str) {
    let mut marks: Vec<(&str, Mark<'_>)> = Vec::new();
    let mut rest = rest;
    while let Some((part, mark)) = read_mark(rest) {
        let is_known = match (family, mark) {
            (Family::Wbs, _) => true,
            (Family::Mindmap, Mark::Color(_)) => marks.is_empty(),
            (Family::Mindmap, Mark::Bare) => marks.iter().all(|(_, mark)| *mark != Mark::Bare),
            (Family::Mindmap, Mark::Side(_) | Mark::Code(_)) => false,
        };
        if !is_known {
            break;
        }
        marks.push((part, mark));
        rest = &rest[part.len()..];
    }
    (marks, rest)
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
}

type Parts<'i> = Vec<(&'i str, Token<'i>)>;

fn split_node<'i>(marker: &'i str, rest: &'i str, family: Family) -> Parts<'i> {
    let (marks, rest) = read_marks(rest, family);
    let mut parts = vec![(marker, Token::Marker(marker))];
    parts.extend(
        marks
            .into_iter()
            .map(|(part, mark)| (part, Token::Mark(mark))),
    );
    let (text, stereotypes) = split_stereotypes(rest);
    let block = text
        .trim_end()
        .strip_prefix(':')
        .and_then(|text| text.strip_suffix(';'));
    if let Some(block) = block {
        parts.push((block, Token::Text(block)));
    } else if let Some((quoted, name)) = split_name(text.trim()) {
        parts.push((quoted, Token::Quoted(quoted)));
        parts.push((&name[..0], Token::As));
        parts.push((name, Token::Word(name)));
    } else if !text.trim().is_empty() {
        parts.push((text, Token::Text(text.trim_start())));
    }
    parts.extend(stereotypes);
    parts
}

/// The two names in `"text" as code`.
fn split_name(text: &str) -> Option<(&str, &str)> {
    let (quoted, name) = text.strip_prefix('"')?.rsplit_once('"')?;
    let name = name.trim_start().strip_prefix("as")?;
    let is_separate = name.starts_with(char::is_whitespace);
    (is_separate && is_name(name.trim())).then_some((quoted, name.trim()))
}

/// Takes the `<<names>>` from the end of `text`; the spaces before them stay.
fn split_stereotypes(text: &str) -> (&str, Parts<'_>) {
    let mut rest = text;
    let mut stereotypes = Vec::new();
    let find = |rest: &str| {
        rest.trim_end()
            .strip_suffix(">>")
            .and_then(|rest| rest.rfind("<<"))
    };
    while let Some(start) = find(rest) {
        let name = &rest[start + 2..rest.trim_end().len() - 2];
        stereotypes.push((name, Token::Stereotype(name.trim())));
        rest = &rest[..start];
    }
    stereotypes.reverse();
    (rest, stereotypes)
}

fn split_words(line: &str) -> Parts<'_> {
    let mut parts = Vec::new();
    let mut rest = line.trim();
    while !rest.is_empty() {
        let (part, token) = read_word(rest);
        parts.push((part, token));
        rest = rest[part.len()..].trim_start();
    }
    parts
}

/// The word `rest` begins with.
fn read_word(rest: &str) -> (&str, Token<'_>) {
    if let Some(text) = rest.strip_prefix(':') {
        return (rest, Token::Text(text.trim()));
    }
    let arrow = rest.trim_start_matches(['-', '.']);
    let length = rest.len() - arrow.len();
    if length > 0 && arrow.starts_with('>') {
        return (&rest[..=length], Token::Arrow);
    }
    if let Some(end) = rest.strip_prefix("<<").and_then(|rest| rest.find(">>")) {
        return (&rest[..end + 4], Token::Stereotype(rest[2..end + 2].trim()));
    }
    let first = rest.chars().next().map_or(0, char::len_utf8);
    let breaks = |ch: char| ch.is_whitespace() || ":<-.".contains(ch);
    let length = rest[first..]
        .find(breaks)
        .map_or(rest.len(), |end| end + first);
    let word = &rest[..length];
    let token = match word {
        "side" | "direction" => Token::Direction,
        _ if word.starts_with('#') => Token::Color(word),
        _ => Token::Word(word),
    };
    (word, token)
}
