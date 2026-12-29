//! The parts of a line in a Chen diagram.
//! Based on PlantUML MIT ChenEerDiagram and others. Copyright 2009-2024 Arnaud Roques.
use super::syntax::{Flow, Kind, Middle, Tie, Weight};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token<'i> {
    Flow(Flow),
    Kind(Kind),
    As,
    Word(&'i str),
    Quoted(&'i str),
    Stereotypes(&'i str),
    Color(&'i str),
    Tie(Tie<'i>),
    Open,
    Close,
    Comma,
}

pub(crate) type Spanned<'i> = (usize, Token<'i>, usize);

pub(crate) fn read_tokens(line: &str) -> Result<Vec<Spanned<'_>>, String> {
    if let Some(flow) = read_flow(line) {
        return Ok(vec![(0, Token::Flow(flow), line.len())]);
    }
    let mut tokens: Vec<Spanned<'_>> = Vec::new();
    let mut cursor = 0;
    while let Some(first) = line[cursor..].chars().next() {
        if first.is_whitespace() {
            cursor += first.len_utf8();
            continue;
        }
        let last = tokens.last().map(|(_, token, _)| *token);
        let (length, token) =
            read_token(&line[cursor..], last).ok_or_else(|| format!("unexpected {first:?}"))?;
        tokens.push((cursor, token, cursor + length));
        cursor += length;
    }
    Ok(tokens)
}

fn read_flow(line: &str) -> Option<Flow> {
    let words: Vec<_> = line.split_whitespace().collect();
    match words.as_slice() {
        ["left", "to", "right", "direction"] => Some(Flow::Right),
        ["top", "to", "bottom", "direction"] => Some(Flow::Down),
        _ => None,
    }
}

fn read_token<'i>(rest: &'i str, last: Option<Token<'i>>) -> Option<(usize, Token<'i>)> {
    let first = rest.chars().next()?;
    let one = |token| Some((1, token));
    match first {
        '{' => one(Token::Open),
        '}' => one(Token::Close),
        ',' => one(Token::Comma),
        '"' => {
            let end = rest[1..].find('"')?;
            Some((end + 2, Token::Quoted(&rest[1..=end])))
        }
        '<' => {
            let end = rest.rfind(">>").filter(|_| rest.starts_with("<<"))? + 2;
            Some((end, Token::Stereotypes(&rest[..end])))
        }
        '#' => {
            let is_end = |ch: char| ch.is_whitespace() || ch == '{';
            let end = rest.find(is_end).unwrap_or(rest.len());
            Some((end, Token::Color(&rest[..end])))
        }
        '-' | '=' => read_tie(rest, first).map(|(length, tie)| (length, Token::Tie(tie))),
        _ => {
            let is_word = |ch: char| ch.is_alphanumeric() || "_.:".contains(ch);
            let end = rest.find(|ch| !is_word(ch)).unwrap_or(rest.len());
            let word = Some(&rest[..end]).filter(|word| !word.is_empty())?;
            Some((end, read_word(word, &rest[end..], last)))
        }
    }
}

/// Words are keywords only where they are needed; elsewhere they are names.
fn read_word<'i>(word: &'i str, after: &str, last: Option<Token<'i>>) -> Token<'i> {
    let is_named = after
        .trim_start()
        .starts_with(|ch: char| ch.is_alphanumeric() || ch == '_' || ch == '"');
    let declares = last.is_none() && is_named && after.trim_end().ends_with('{');
    match word {
        "entity" if declares => Token::Kind(Kind::Entity),
        "relationship" if declares => Token::Kind(Kind::Relationship),
        "as" if matches!(last, Some(Token::Quoted(_))) => Token::As,
        _ => Token::Word(word),
    }
}

/// Reads `--`, `-N-`, `=(0,N)=`, `->-` or `=<=`.
fn read_tie(rest: &str, dash: char) -> Option<(usize, Tie<'_>)> {
    let inner = &rest[1..rest[1..].find(dash)? + 1];
    let is_plain = |text: &str| text.chars().all(char::is_alphanumeric);
    let is_range = |text: &str| {
        let range = text
            .strip_prefix('(')
            .and_then(|text| text.strip_suffix(')'));
        let ends = range.and_then(|range| range.split_once(','));
        ends.is_some_and(|(from, to)| is_plain(from.trim()) && is_plain(to.trim()))
    };
    let middle = match inner {
        "" => Middle::Nothing,
        ">" => Middle::Superset,
        "<" => Middle::Subset,
        _ if is_plain(inner) || is_range(inner) => Middle::Cardinality(inner),
        _ => return None,
    };
    let weight = if dash == '=' {
        Weight::Bold
    } else {
        Weight::Plain
    };
    Some((inner.len() + 2, Tie { weight, middle }))
}
