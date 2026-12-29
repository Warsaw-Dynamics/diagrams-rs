//! The parts of a line in a network diagram.
//! Based on PlantUML MIT CommandNwDiagInit and others. Copyright 2009-2024 Arnaud Roques.
use super::syntax::Key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token<'i> {
    Nwdiag,
    Network,
    Group,
    Key(Key),
    Name(&'i str),
    Value(&'i str),
    Equals,
    Comma,
    Peer,
    Open,
    Close,
    OpenBracket,
    CloseBracket,
}

pub(crate) type Spanned<'i> = (usize, Token<'i>, usize);

/// The statements of a line; they end with `;` and around braces.
pub(crate) fn split(line: &str) -> Result<Vec<Vec<Spanned<'_>>>, String> {
    let mut statements: Vec<Vec<Spanned<'_>>> = vec![Vec::new()];
    let mut cursor = 0;
    let mut in_brackets = false;
    while let Some(first) = line[cursor..].chars().next() {
        let rest = &line[cursor..];
        if rest.starts_with("//") {
            break;
        }
        let ends = !in_brackets && (first == ';' || first == '}');
        if ends {
            statements.push(Vec::new());
        }
        if first.is_whitespace() || first == ';' {
            cursor += first.len_utf8();
            continue;
        }
        let is_whole = line[..cursor].trim().is_empty() && !line.contains(';');
        let statement = statements.last_mut().expect("starts with one");
        let (length, token) =
            read_token(rest, statement, is_whole).ok_or_else(|| format!("unexpected {first:?}"))?;
        statement.push((cursor, token, cursor + length));
        cursor += length;
        match token {
            Token::OpenBracket => in_brackets = true,
            Token::CloseBracket => in_brackets = false,
            Token::Open | Token::Close => statements.push(Vec::new()),
            _ => {}
        }
    }
    statements.retain(|statement| !statement.is_empty());
    Ok(statements)
}

fn read_token<'i>(
    rest: &'i str,
    before: &[Spanned<'i>],
    is_whole: bool,
) -> Option<(usize, Token<'i>)> {
    let last = before.last().map(|(_, token, _)| *token);
    if last == Some(Token::Equals) {
        return Some(read_value(rest));
    }
    if rest.starts_with("--") {
        return Some((2, Token::Peer));
    }
    let token = match rest.chars().next()? {
        '{' => Token::Open,
        '}' => Token::Close,
        '[' => Token::OpenBracket,
        ']' => Token::CloseBracket,
        ',' => Token::Comma,
        '=' => Token::Equals,
        '"' => {
            let end = rest[1..].find('"')?;
            return Some((end + 2, Token::Name(&rest[1..=end])));
        }
        _ => {
            let length = name_length(rest);
            let word = rest.get(..length).filter(|word| !word.is_empty())?;
            let after = rest[length..].trim_start();
            let is_first = before.is_empty();
            return Some((length, read_word(word, after, is_first || is_whole)));
        }
    };
    Some((1, token))
}

fn name_length(text: &str) -> usize {
    let is_name = |ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '.' | '-' | '/' | '@');
    let end = text.find(|ch| !is_name(ch)).unwrap_or(text.len());
    text[..end].find("--").unwrap_or(end)
}

/// Words are keywords only where one may stand; elsewhere they name servers.
fn read_word<'i>(word: &'i str, after: &str, is_first: bool) -> Token<'i> {
    if after.starts_with('=') {
        return Token::Key(match word.to_ascii_lowercase().as_str() {
            "address" => Key::Address,
            "color" => Key::Color,
            "description" | "label" => Key::Description,
            "shape" => Key::Shape,
            "width" => Key::Width,
            _ => Key::Other,
        });
    }
    let opens = after.is_empty() || after.contains('{');
    match word {
        "nwdiag" if is_first && opens => Token::Nwdiag,
        "network" if is_first && after.contains('{') => Token::Network,
        "group" if is_first && after.contains('{') => Token::Group,
        _ => Token::Name(word),
    }
}

/// A quoted text, or everything up to the next separator.
fn read_value(rest: &str) -> (usize, Token<'_>) {
    if let Some(quoted) = rest.strip_prefix('"') {
        let end = quoted.find('"').unwrap_or(quoted.len());
        let closing = usize::from(end < quoted.len());
        return (end + 1 + closing, Token::Value(&quoted[..end]));
    }
    let end = rest.find([',', ']', ';', '}', '"']).unwrap_or(rest.len());
    (end, Token::Value(rest[..end].trim()))
}
