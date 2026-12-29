//! Regular expressions, which are only drawn and never run.
//! Follows PlantUML MIT regexdiagram.RegexExpression. Copyright 2009-2024 Arnaud Roques.
use crate::{
    kit::report::describe,
    railroad::tile::{Count, Tile},
};

/// What a parenthesis opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opening<'i> {
    Plain,
    /// `(?<name>`
    Named(&'i str),
    /// `(?=`, `(?!`, `(?<=` or `(?<!`, without the parenthesis.
    Look(&'i str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Token<'i> {
    Literal(&'i str),
    /// An anchor, or a class of characters with a name.
    Class(&'i str),
    /// The items between square brackets.
    Group(Vec<String>),
    Open(Opening<'i>),
    Close,
    Pipe,
    Count(Count),
}

type Spanned<'i> = (usize, Token<'i>, usize);

/// Reads an expression; parts nested deeper than `limit` are refused.
pub(crate) fn parse(text: &str, limit: usize) -> Result<Tile, String> {
    let tokens = split(text)?;
    super::railroad::check_depth(weigh(&tokens), limit)?;
    super::generated_regex::ChoiceParser::new()
        .parse(tokens.into_iter().map(Ok::<_, String>))
        .map_err(|error| describe(text, error))
}

/// A row of counts nests like parentheses.
fn weigh<'t>(tokens: &'t [Spanned<'_>]) -> impl Iterator<Item = isize> + 't {
    let mut row = 0;
    tokens.iter().map(move |(_, token, _)| {
        let is_count = matches!(token, Token::Count(_));
        let back = if is_count {
            0
        } else {
            std::mem::take(&mut row)
        };
        let step = match token {
            Token::Open(_) => 1,
            Token::Close => -1,
            Token::Count(_) => {
                row += 1;
                1
            }
            _ => 0,
        };
        step - back
    })
}

fn split(text: &str) -> Result<Vec<Spanned<'_>>, String> {
    let mut tokens = Vec::new();
    let mut place = 0;
    while let Some(first) = text[place..].chars().next() {
        let (token, length) = read_token(first, &text[place..])?;
        tokens.extend(token.map(|token| (place, token, place + length)));
        place += length;
    }
    Ok(tokens)
}

/// The next token, if it is not a comment, and its length.
fn read_token(first: char, rest: &str) -> Result<(Option<Token<'_>>, usize), String> {
    let (token, length) = match first {
        '\\' => read_escape(rest)?,
        '^' | '$' | '.' => (Token::Class(&rest[..1]), 1),
        '|' => (Token::Pipe, 1),
        '[' => read_brackets(rest)?,
        '(' if rest.starts_with("(?#") => {
            let end = rest.find(')').ok_or("the comment has no end")?;
            return Ok((None, end + 1));
        }
        '(' => read_opening(rest),
        ')' => (Token::Close, 1),
        '*' | '+' | '?' => {
            let count = match first {
                '*' => Count::Any,
                '+' => Count::AtLeastOnce,
                _ => Count::AtMostOnce,
            };
            (Token::Count(count), 1 + measure_mode(&rest[1..]))
        }
        '{' => read_times(rest).unwrap_or((Token::Literal(&rest[..1]), 1)),
        ch => (Token::Literal(&rest[..ch.len_utf8()]), ch.len_utf8()),
    };
    Ok((Some(token), length))
}

/// `?` after a count makes it lazy, which looks the same.
fn measure_mode(rest: &str) -> usize {
    usize::from(rest.starts_with('?'))
}

fn read_escape(rest: &str) -> Result<(Token<'_>, usize), String> {
    let next = rest[1..].chars().next();
    let next = next.ok_or("nothing follows the backslash")?;
    let length = match next {
        '.' | '*' | '\\' | '?' | '^' | '$' | '|' | '(' | ')' | '[' | ']' | '{' | '}' | '<'
        | '>' | '/' | '+' | '-' => return Ok((Token::Literal(&rest[1..2]), 2)),
        'p' | 'P' | 'x' | 'k' if rest[2..].starts_with(['{', '<']) => {
            let end = rest.find(['}', '>']);
            end.ok_or("the name of a class has no end")? + 1
        }
        '0' => measure_digits(rest, 4),
        'u' => measure_digits(rest, 5),
        'x' => measure_digits(rest, 3),
        ch => 1 + ch.len_utf8(),
    };
    Ok((Token::Class(&rest[..length]), length))
}

/// The backslash and what follows it: a letter and digits, at most `most` together.
fn measure_digits(rest: &str, most: usize) -> usize {
    let after = rest[2..].bytes().take(most - 1);
    2 + after.take_while(u8::is_ascii_hexdigit).count()
}

fn read_brackets(rest: &str) -> Result<(Token<'_>, usize), String> {
    if rest.starts_with("[[:") {
        let end = rest.find(":]]").ok_or("the name of a class has no end")?;
        return Ok((Token::Class(&rest[2..=end]), end + 3));
    }
    let mut is_escaped = false;
    let end = rest.char_indices().skip(1).find(|(_, ch)| {
        let closes = *ch == ']' && !is_escaped;
        is_escaped = *ch == '\\' && !is_escaped;
        closes
    });
    let (end, _) = end.ok_or("the square bracket is not closed")?;
    let items = split_group(&rest[1..end]);
    if items.is_empty() {
        return Err("nothing is between the square brackets".into());
    }
    Ok((Token::Group(items), end + 1))
}

/// Characters, ranges such as `a-z` and escapes; those of signs lose their backslash.
fn split_group(group: &str) -> Vec<String> {
    let chars: Vec<char> = group.chars().collect();
    let mut items = Vec::new();
    let mut next = 0;
    while next < chars.len() {
        let (item, length): (String, usize) = match &chars[next..] {
            ['\\', ch, ..] if ch.is_alphanumeric() => (['\\', *ch].iter().collect(), 2),
            ['\\', ch, ..] => (ch.to_string(), 2),
            [from, '-', to, ..] if *from != '^' || next > 0 => {
                ([*from, '-', *to].iter().collect(), 3)
            }
            [ch, ..] => (ch.to_string(), 1),
            [] => break,
        };
        items.push(item);
        next += length;
    }
    items
}

fn read_opening(rest: &str) -> (Token<'_>, usize) {
    let Some(inside) = rest.strip_prefix("(?") else {
        return (Token::Open(Opening::Plain), 1);
    };
    for sign in ["?=", "?!", "?<=", "?<!"] {
        if rest[1..].starts_with(sign) {
            return (
                Token::Open(Opening::Look(&rest[1..=sign.len()])),
                sign.len() + 1,
            );
        }
    }
    let name = inside
        .strip_prefix("P<")
        .or_else(|| inside.strip_prefix('<'));
    if let Some((name, after)) = name.and_then(|name| name.split_once('>')) {
        let length = rest.len() - after.len();
        return (Token::Open(Opening::Named(name)), length);
    }
    let modes = inside.find(|ch: char| !ch.is_ascii_alphabetic() && ch != '-');
    match modes.map(|end| (end, inside.as_bytes()[end])) {
        // `(?i)` changes how the rest is read.
        Some((end, b')')) => (Token::Class(&rest[..end + 3]), end + 3),
        Some((end, b':' | b'>')) => (Token::Open(Opening::Plain), end + 3),
        _ => (Token::Open(Opening::Plain), 1),
    }
}

/// `{3}`, `{3,}`, `{,5}` or `{3,5}`.
fn read_times(rest: &str) -> Option<(Token<'_>, usize)> {
    let end = rest.find('}')?;
    let inside = &rest[1..end];
    let (least, most) = inside.split_once(',').unwrap_or((inside, inside));
    let is_number = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if inside.len() < 1 + usize::from(inside.contains(',')) || !is_number(least) || !is_number(most)
    {
        return None;
    }
    let is_zero = |text: &str| text.bytes().all(|byte| byte == b'0');
    let count = match (is_zero(least), most.trim_start_matches('0')) {
        (true, "") => Count::Any,
        (true, "1") => Count::AtMostOnce,
        (true, _) => Count::MaybeTimes(rest[..=end].to_owned()),
        (false, _) => Count::Times(rest[..=end].to_owned()),
    };
    let length = end + 1;
    Some((Token::Count(count), length + measure_mode(&rest[length..])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::railroad::tile::Frame;

    fn literal(text: &str) -> Tile {
        Tile::named(Frame::Literal, text)
    }

    fn class(text: &str) -> Tile {
        Tile::named(Frame::Name, text)
    }

    #[test]
    fn should_read_every_part_of_an_expression() {
        let boxed = |tile: Tile| Box::new(tile);
        for (text, expected) in [
            ("a\\.b", literal("a.b")),
            (
                "ab+",
                Tile::Sequence(vec![literal("a"), literal("b").repeat(Count::AtLeastOnce)]),
            ),
            (
                "a|(b|c)",
                Tile::Choice(vec![literal("a"), literal("b"), literal("c")]),
            ),
            ("a|", Tile::Choice(vec![literal("a"), Tile::Empty])),
            (
                "^\\d$",
                Tile::Sequence(vec![class("^"), class("\\d"), class("$")]),
            ),
            ("[^a-z_]", Tile::AllBut(vec!["a-z".into(), "_".into()])),
            (
                "[\\d\\]-]",
                Tile::Group(vec!["\\d".into(), "]".into(), "-".into()]),
            ),
            (
                "(?<year>x)",
                Tile::Named("year".into(), boxed(literal("x"))),
            ),
            ("(?<!x)", Tile::Look("?<!".into(), boxed(literal("x")))),
            (
                "(?:x){2,3}?",
                literal("x").repeat(Count::Times("{2,3}".into())),
            ),
            (
                "x{0,3}",
                literal("x").repeat(Count::MaybeTimes("{0,3}".into())),
            ),
            ("x{a}", literal("x{a}")),
            ("a(?#note)b", literal("ab")),
            (
                "[[:alpha:]]\\p{Lu}",
                Tile::Sequence(vec![class(":alpha:"), class("\\p{Lu}")]),
            ),
            ("(?i)é", Tile::Sequence(vec![class("(?i)"), literal("é")])),
        ] {
            // when
            let tile = parse(text, 8);
            // then
            assert_eq!(tile, Ok(expected), "{text}");
        }
    }

    #[test]
    fn should_bound_parentheses_and_rows_of_counts() {
        for text in ["((((a))))".to_owned(), format!("a{}", "*?".repeat(9))] {
            // when
            let error = parse(&text, 3).unwrap_err();
            // then
            assert!(error.contains("nesting depth"), "{error}");
        }
        assert!(parse("(a*)(b+)(c?)", 2).is_ok());
    }

    #[test]
    fn should_refuse_what_has_no_end() {
        for text in ["(a", "a)", "[a", "a\\", "*", "[]"] {
            // when
            let result = parse(text, 8);
            // then
            assert!(result.is_err(), "{text}: {result:?}");
        }
    }
}
