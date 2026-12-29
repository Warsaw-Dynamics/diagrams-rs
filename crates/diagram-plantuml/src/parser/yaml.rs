//! One line of YAML.
use crate::{
    data::yaml::{Joint, Line},
    kit::report::describe,
};

/// The parts that open a line know their column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Token<'i> {
    Dash(usize),
    Key(usize, &'i str),
    Text(usize, &'i str),
    Value(&'i str),
    Block(Joint),
    Open,
    Item(String),
    Comma,
    Close,
}

type Spanned<'i> = (usize, Token<'i>, usize);

pub(crate) fn parse(line: &str) -> Result<Line<'_>, String> {
    super::generated_yaml::LineParser::new()
        .parse(split(line).into_iter().map(Ok::<_, String>))
        .map_err(|error| describe(line, error))
}

fn split(line: &str) -> Vec<Spanned<'_>> {
    let text = remove_comment(line).trim_end();
    if matches!(text, "---" | "...") || text.starts_with('%') {
        return Vec::new();
    }
    let mut tokens = Vec::new();
    let mut rest = text;
    let mut column = 0;
    loop {
        let blank = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        let wide = rest[..blank].matches('\t').count();
        column += blank + 3 * wide;
        rest = &rest[blank..];
        let start = text.len() - rest.len();
        if rest != "-" && !rest.starts_with("- ") {
            break;
        }
        tokens.push((start, Token::Dash(column), start + 1));
        rest = &rest[1..];
        column += 1;
    }
    let start = text.len() - rest.len();
    match find_colon(rest, tokens.is_empty()) {
        _ if rest.is_empty() => {}
        Some(colon) => {
            let key = Token::Key(column, unquote(rest[..colon].trim()));
            tokens.push((start, key, start + colon));
            let value = rest[colon + 1..].trim_start();
            tokens.extend(split_value(value, text.len() - value.len()));
        }
        None => tokens.push((start, Token::Text(column, unquote(rest)), text.len())),
    }
    tokens
}

fn split_value(value: &str, start: usize) -> Vec<Spanned<'_>> {
    let end = start + value.len();
    let inside = value
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'));
    let token = match value {
        "" => return Vec::new(),
        "|" | "|-" | "|+" => Token::Block(Joint::Lines),
        ">" | ">-" | ">+" => Token::Block(Joint::Words),
        value => match inside {
            Some(inside) => return split_items(inside, start),
            None => Token::Value(unquote(value)),
        },
    };
    vec![(start, token, end)]
}

fn split_items(inside: &str, start: usize) -> Vec<Spanned<'_>> {
    let end = start + inside.len() + 2;
    let items = if inside.trim().is_empty() {
        Vec::new()
    } else {
        read_items(inside)
    };
    let items = items.into_iter().enumerate().flat_map(|(index, item)| {
        let comma = (index > 0).then_some((start, Token::Comma, end));
        comma.into_iter().chain([(start, Token::Item(item), end)])
    });
    [(start, Token::Open, start + 1)]
        .into_iter()
        .chain(items)
        .chain([(end - 1, Token::Close, end)])
        .collect()
}

/// The items between commas, without quotes and escapes.
fn read_items(text: &str) -> Vec<String> {
    let mut items = vec![String::new()];
    let mut quote = None;
    let mut is_quoted = false;
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        let item = items.last_mut().expect("starts with one");
        match (quote, ch) {
            (_, '\\') => item.extend(chars.next()),
            (Some(open), ch) if ch == open => quote = None,
            (Some(_), ch) => item.push(ch),
            (None, '"' | '\'') if !is_quoted && item.trim().is_empty() => {
                item.clear();
                (quote, is_quoted) = (Some(ch), true);
            }
            (None, ',') => {
                if !is_quoted {
                    *item = item.trim().to_owned();
                }
                is_quoted = false;
                items.push(String::new());
            }
            (None, ch) if is_quoted && ch.is_whitespace() => {}
            (None, ch) => item.push(ch),
        }
    }
    if let Some(last) = items.last_mut().filter(|_| !is_quoted) {
        *last = last.trim().to_owned();
    }
    items
}

/// The bytes outside quotes, with their places.
fn list_unquoted(text: &str) -> impl Iterator<Item = (usize, u8)> {
    text.bytes()
        .enumerate()
        .scan(None, |quote, (index, byte)| {
            let was_open = quote.is_some();
            match (*quote, byte) {
                (Some(open), byte) if byte == open => *quote = None,
                (None, b'"' | b'\'') => *quote = Some(byte),
                _ => {}
            }
            Some((!was_open && quote.is_none()).then_some((index, byte)))
        })
        .flatten()
}

fn remove_comment(line: &str) -> &str {
    if line.trim_start().starts_with('#') {
        return "";
    }
    let bytes = line.as_bytes();
    let mark = list_unquoted(line)
        .find(|(index, byte)| *byte == b' ' && bytes.get(index + 1) == Some(&b'#'));
    mark.map_or(line, |(index, _)| &line[..index])
}

/// The colon after a key; without a space behind it, only where the line can be nothing else.
fn find_colon(text: &str, is_entry: bool) -> Option<usize> {
    let bytes = text.as_bytes();
    let is_clear = |index: usize| matches!(bytes.get(index + 1), None | Some(b' ' | b'\t'));
    let colons = || list_unquoted(text).filter(|(_, byte)| *byte == b':');
    let clear = colons().find(|(index, _)| is_clear(*index));
    let any = || colons().next().filter(|_| is_entry);
    clear.or_else(any).map(|(index, _)| index)
}

fn unquote(text: &str) -> &str {
    let inside = |quote: char| text.strip_prefix(quote)?.strip_suffix(quote);
    inside('"').or_else(|| inside('\'')).unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::yaml::Content;

    #[test]
    fn should_read_every_form_of_a_line() {
        for (text, dashes, content) in [
            ("", vec![], None),
            ("  # comment: x", vec![], None),
            ("---", vec![], None),
            ("a: b # c", vec![], Some((0, Content::Entry("a", "b")))),
            (
                "  'a: b': \"c # d\"",
                vec![],
                Some((2, Content::Entry("a: b", "c # d"))),
            ),
            ("a:b", vec![], Some((0, Content::Entry("a", "b")))),
            ("- a:b", vec![0], Some((2, Content::Text("a:b")))),
            ("\ta:", vec![], Some((4, Content::Key("a")))),
            ("  -", vec![2], None),
            ("- -  a: 1", vec![0, 2], Some((5, Content::Entry("a", "1")))),
            ("a: |", vec![], Some((0, Content::Block("a", Joint::Lines)))),
            (
                "a: >-",
                vec![],
                Some((0, Content::Block("a", Joint::Words))),
            ),
            ("a: {}", vec![], Some((0, Content::Entry("a", "{}")))),
            ("a: []", vec![], Some((0, Content::List("a", vec![])))),
            (
                r#"a: [x y, "b, \"c", 'd']"#,
                vec![],
                Some((
                    0,
                    Content::List("a", vec!["x y".into(), "b, \"c".into(), "d".into()]),
                )),
            ),
            ("&a❤: b", vec![], Some((0, Content::Entry("&a❤", "b")))),
        ] {
            // when
            let line = parse(text);
            // then
            assert_eq!(line, Ok(Line { dashes, content }), "{text}");
        }
    }
}
