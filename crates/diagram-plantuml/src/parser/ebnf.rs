//! Rules of the extended Backus-Naur form, as ISO 14977 writes them.
//! Based on PlantUML MIT EbnfExpression, PSystemEbnf, Symbol and others. Copyright 2009-2024 Arnaud Roques.
use crate::{
    kit::report::describe,
    railroad::tile::{Notes, Tile},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Rule {
    pub name: String,
    pub notes: Notes,
    pub tile: Tile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token<'i> {
    Word(&'i str),
    Text(&'i str),
    Special(&'i str),
    Comment(&'i str),
    Equals,
    End,
    Comma,
    Pipe,
    Minus,
    Times,
    Open,
    Close,
    OpenOptional,
    CloseOptional,
    OpenRepeat,
    CloseRepeat,
    CloseRepeatOnce,
}

type Spanned<'i> = (usize, Token<'i>, usize);

/// The rules of `text`; parts nested deeper than `limit` are refused.
pub(crate) fn parse(text: &str, limit: usize) -> Result<Vec<Rule>, String> {
    let tokens = split(text)?;
    super::railroad::check_depth(tokens.iter().map(|(_, token, _)| weigh(token)), limit)?;
    super::generated_ebnf::RulesParser::new()
        .parse(tokens.into_iter().map(Ok::<_, String>))
        .map_err(|error| describe(text, error))
}

/// The name of a rule that is only wrong because nothing stands between two of its parts.
pub(crate) fn find_unjoined(text: &str) -> Option<&str> {
    let tokens: Vec<_> = split(text)
        .ok()?
        .into_iter()
        .map(|(_, token, _)| token)
        .collect();
    let [Token::Word(name), Token::Equals, parts @ ..] = tokens.as_slice() else {
        return None;
    };
    let is_level = parts.iter().map(weigh).sum::<isize>() == 0;
    let is_unjoined = parts
        .windows(2)
        .any(|pair| ends_part(&pair[0]) && starts_part(&pair[1]));
    (is_level && is_unjoined).then_some(name)
}

fn starts_part(token: &Token<'_>) -> bool {
    matches!(token, Token::Word(_) | Token::Text(_) | Token::Special(_)) || weigh(token) > 0
}

fn ends_part(token: &Token<'_>) -> bool {
    matches!(token, Token::Word(_) | Token::Text(_) | Token::Special(_)) || weigh(token) < 0
}

fn weigh(token: &Token<'_>) -> isize {
    match token {
        Token::Open | Token::OpenOptional | Token::OpenRepeat => 1,
        Token::Close | Token::CloseOptional | Token::CloseRepeat | Token::CloseRepeatOnce => -1,
        _ => 0,
    }
}

fn split(text: &str) -> Result<Vec<Spanned<'_>>, String> {
    let mut tokens = Vec::new();
    let mut place = 0;
    while let Some(first) = text[place..].chars().next() {
        let rest = &text[place..];
        if first.is_whitespace() {
            place += first.len_utf8();
            continue;
        }
        let (token, length) = read_token(first, rest)?;
        let is_blank = matches!(token, Token::Comment(text) if text.trim().is_empty());
        if !is_blank {
            tokens.push((place, token, place + length));
        }
        place += length;
    }
    Ok(tokens)
}

fn read_token(first: char, rest: &str) -> Result<(Token<'_>, usize), String> {
    let quoted = || {
        let inside = &rest[1..];
        let end = inside.find(first);
        let end = end.ok_or_else(|| format!("the text after {first} has no end"))?;
        Ok::<_, String>((&inside[..end], end + 2))
    };
    let one = |token| Ok((token, 1));
    match first {
        '"' | '\'' => quoted().map(|(text, length)| (Token::Text(text), length)),
        '?' => quoted().map(|(text, length)| (Token::Special(text), length)),
        '(' if rest.starts_with("(*") => {
            let end = rest[2..].find("*)").ok_or("the comment has no end")?;
            // `(** … *)` is a comment too.
            let text = rest[2..2 + end].trim_matches('*');
            Ok((Token::Comment(text), end + 4))
        }
        '=' => one(Token::Equals),
        ';' => one(Token::End),
        ',' => one(Token::Comma),
        '|' => one(Token::Pipe),
        '-' => one(Token::Minus),
        '*' => one(Token::Times),
        '(' => one(Token::Open),
        ')' => one(Token::Close),
        '[' => one(Token::OpenOptional),
        ']' => one(Token::CloseOptional),
        '{' => one(Token::OpenRepeat),
        '}' if rest.starts_with("}-") => Ok((Token::CloseRepeatOnce, 2)),
        '}' => one(Token::CloseRepeat),
        ch if is_word(ch) => {
            let end = rest.find(|ch| !is_word(ch)).unwrap_or(rest.len());
            Ok((Token::Word(&rest[..end]), end))
        }
        ch => Err(format!("{ch:?} means nothing here")),
    }
}

fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '-' | '_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::railroad::tile::{Count, Frame};

    fn name(text: &str) -> Tile {
        Tile::named(Frame::Name, text)
    }

    #[test]
    fn should_read_rules_with_all_operators() {
        // given
        let text = "a = b, 'x' | [c] | {d}, {e}- ; f = 3 * g - ? any ?;";
        // when
        let rules = parse(text, 8).unwrap();
        // then
        let expected = Tile::Choice(vec![
            Tile::Sequence(vec![name("b"), Tile::named(Frame::Literal, "x")]),
            name("c").repeat(Count::AtMostOnce),
            Tile::Sequence(vec![
                name("d").repeat(Count::Any),
                name("e").repeat(Count::AtLeastOnce),
            ]),
        ]);
        assert_eq!(rules[0].tile, expected);
        let expected = Tile::Sequence(vec![
            name("g").repeat(Count::Times("3\u{d7}".into())),
            Tile::Not(Box::new(Tile::named(Frame::Special, " any "))),
        ]);
        assert_eq!(rules[1].tile, expected);
    }

    #[test]
    fn should_put_comments_above_and_below() {
        // given
        let text = "(* one *) a (* two *) = (* three *) b (* four *), c;";
        // when
        let rules = parse(text, 8).unwrap();
        // then
        let notes = |above: &str, below: &str| Notes {
            above: Some(above.into()),
            below: Some(below.into()),
        };
        assert_eq!(rules[0].notes, notes(" one ", " two "));
        let first = name("b").annotate(notes(" three ", " four "));
        assert_eq!(rules[0].tile, Tile::Sequence(vec![first, name("c")]));
    }

    #[test]
    fn should_name_rules_that_only_lack_a_comma() {
        for (text, expected) in [
            ("a = 'b' [c];", Some("a")),
            ("a = b, c;", None),
            ("a = (b c;", None),
            ("a = b | ;", None),
        ] {
            // when
            let name = find_unjoined(text);
            // then
            assert_eq!(name, expected, "{text}");
        }
    }

    #[test]
    fn should_say_what_is_wrong() {
        for (text, reason) in [
            ("a = b", "not finished"),
            ("a = 'b;", "has no end"),
            ("a = b c;", "\"c\" is not expected"),
            ("a = ((b));", "nesting depth value 2 exceeds limit 1"),
            ("a = b % c;", "'%' means nothing"),
        ] {
            // when
            let error = parse(text, 1).unwrap_err();
            // then
            assert!(error.contains(reason), "{text}: {error}");
        }
    }
}
