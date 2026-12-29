//! The words of a Gantt sentence, with dates, task names and resources as single tokens.
//! Based on PlantUML MIT NaturalGanttCommand, SubjectTask, SubjectGantt and others. Copyright 2009-2025 Arnaud Roques.
use super::time::{Day, Moment, Weekday, find_month};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Token<'i> {
    /// A word the grammar knows, in lower case; plurals and spelling variants are normalised.
    Word(&'static str),
    /// Any other word, such as the name of a colour.
    Other(&'i str),
    Number(f64),
    Day(Day),
    Moment(Moment),
    /// Seconds since midnight.
    Clock(i32),
    /// `D+3`, `T-1`, `E+2`: the letter in lower case, and the count.
    Relative(char, i32),
    Weekday(Weekday),
    /// `[name]`
    Task(&'i str),
    /// `{name}`
    Resource(&'i str),
    /// `<<name>>`
    Stereotype(&'i str),
    /// `[[address]]`
    Url(&'i str),
    /// `-[#blue,dashed]->`, with the text between its brackets.
    Arrow(&'i str),
    /// `#abc`, with its mark.
    Color(&'i str),
    /// `-- text --`
    Separator(&'i str),
    /// The rest of the line after `is displayed as`.
    Rest(&'i str),
    Slash,
    Possessive,
}

pub(crate) type Spanned<'i> = (usize, Token<'i>, usize);

/// Spellings and the word the grammar sees.
const WORDS: [(&str, &str); 101] = [
    ("after", "after"),
    ("aligned", "aligned"),
    ("and", "and"),
    ("are", "is"),
    ("as", "as"),
    ("at", "at"),
    ("before", "before"),
    ("between", "between"),
    ("bold", "bold"),
    ("calendar", "calendar"),
    ("close", "closed"),
    ("closed", "closed"),
    ("colored", "colored"),
    ("coloured", "colored"),
    ("column", "column"),
    ("complete", "completed"),
    ("completed", "completed"),
    ("completion", "completion"),
    ("daily", "daily"),
    ("dashed", "dashed"),
    ("date", "date"),
    ("day", "day"),
    ("days", "day"),
    ("default", "default"),
    ("deleted", "deleted"),
    ("display", "displays"),
    ("displayed", "displayed"),
    ("displays", "displays"),
    ("dotted", "dotted"),
    ("end", "end"),
    ("ends", "ends"),
    ("endgroup", "endgroup"),
    ("first", "first"),
    ("for", "for"),
    ("from", "from"),
    ("gantt", "project"),
    ("ganttscale", "printscale"),
    ("group", "group"),
    ("happens", "happens"),
    ("have", "have"),
    ("he", "they"),
    ("hour", "hour"),
    ("hours", "hour"),
    ("in", "in"),
    ("is", "is"),
    ("it", "it"),
    ("just", "just"),
    ("label", "label"),
    ("labels", "label"),
    ("language", "language"),
    ("last", "last"),
    ("lasts", "lasts"),
    ("least", "least"),
    ("left", "left"),
    ("link", "link"),
    ("links", "links"),
    ("minute", "minute"),
    ("minutes", "minute"),
    ("month", "month"),
    ("months", "month"),
    ("monthly", "monthly"),
    ("must", "must"),
    ("named", "named"),
    ("numbering", "numbering"),
    ("occurs", "occurs"),
    ("off", "off"),
    ("on", "on"),
    ("open", "opened"),
    ("opened", "opened"),
    ("pauses", "pauses"),
    ("print", "print"),
    ("printscale", "printscale"),
    ("project", "project"),
    ("projectscale", "printscale"),
    ("quarterly", "quarterly"),
    ("requires", "lasts"),
    ("right", "right"),
    ("row", "row"),
    ("same", "same"),
    ("second", "second"),
    ("seconds", "second"),
    ("separator", "separator"),
    ("she", "they"),
    ("start", "start"),
    ("starts", "starts"),
    ("task", "task"),
    ("the", "the"),
    ("then", "then"),
    ("they", "they"),
    ("to", "to"),
    ("today", "today"),
    ("week", "week"),
    ("weekly", "weekly"),
    ("weeks", "week"),
    ("with", "with"),
    ("work", "works"),
    ("working", "working"),
    ("works", "works"),
    ("yearly", "yearly"),
    ("zoom", "zoom"),
    ("ended", "ended"),
];

/// Splits `line`; an unknown character is an error that names it.
pub(crate) fn split(line: &str) -> Result<Vec<Spanned<'_>>, String> {
    let trimmed = line.trim();
    if let Some(comment) = trimmed.strip_prefix("--") {
        let comment = comment.trim().trim_end_matches('-').trim();
        return Ok(vec![(0, Token::Separator(comment), line.len())]);
    }
    let mut tokens: Vec<Spanned<'_>> = Vec::new();
    let mut at = 0;
    while let Some(ch) = line[at..].chars().next() {
        // PlantUML skips these between a number and its unit.
        if ch.is_whitespace() || matches!(ch, ',' | '%' | ';') {
            at += ch.len_utf8();
            continue;
        }
        let last = tokens.last().map(|(_, token, _)| *token);
        let (token, length) = read_token(&line[at..], last)
            .ok_or_else(|| format!("unexpected {ch:?} at column {}", at + 1))?;
        tokens.push((at, token, at + length));
        at += length;
    }
    Ok(join_words(tokens))
}

/// Tells `and 2 days` from `and is red`, and `after start` from `after [A]'s end`, which one token
/// of lookahead cannot.
fn join_words(tokens: Vec<Spanned<'_>>) -> Vec<Spanned<'_>> {
    let followers = tokens
        .iter()
        .skip(1)
        .map(|(_, token, _)| Some(*token))
        .chain([None]);
    let joined = tokens
        .iter()
        .zip(followers)
        .map(|((start, token, end), next)| {
            let token = match (*token, next) {
                (Token::Word("and"), Some(Token::Number(_))) => Token::Word("plus"),
                (Token::Word("after"), Some(Token::Word("start"))) => Token::Word("after the"),
                (token, _) => token,
            };
            (*start, token, *end)
        });
    joined.collect()
}

fn read_token<'i>(rest: &'i str, last: Option<Token<'i>>) -> Option<(Token<'i>, usize)> {
    if rest.starts_with("[[") {
        return read_between(rest, "[[", "]]", Token::Url);
    }
    if rest.starts_with("<<") {
        return read_between(rest, "<<", ">>", Token::Stereotype);
    }
    match rest.chars().next()? {
        '[' => read_between(rest, "[", "]", Token::Task),
        '{' => read_between(rest, "{", "}", Token::Resource),
        '/' => Some((Token::Slash, 1)),
        '\'' | '\u{2019}' => read_possessive(rest),
        '#' => {
            let length = 1 + word_length(&rest[1..]);
            Some((Token::Color(&rest[..length]), length))
        }
        '-' if rest[1..].starts_with(|ch: char| ch.is_ascii_digit()) => {
            let digits = digit_count(&rest[1..]);
            let value = rest[..digits + 1].parse().ok()?;
            Some((Token::Number(value), digits + 1))
        }
        '-' => read_arrow(rest),
        ch if ch.is_ascii_digit() => read_date(rest).or_else(|| read_number(rest)),
        _ => read_relative(rest)
            .or_else(|| read_month_first(rest))
            .or_else(|| read_word(rest, last)),
    }
}

fn read_between<'i>(
    rest: &'i str,
    open: &str,
    close: &str,
    token: fn(&'i str) -> Token<'i>,
) -> Option<(Token<'i>, usize)> {
    let inside = &rest[open.len()..];
    let end = inside.find(close).filter(|end| *end > 0)?;
    Some((token(&inside[..end]), open.len() + end + close.len()))
}

fn read_possessive(rest: &str) -> Option<(Token<'_>, usize)> {
    let mark = rest.chars().next()?.len_utf8();
    rest[mark..]
        .starts_with(['s', 'S'])
        .then_some((Token::Possessive, mark + 1))
}

fn read_arrow(rest: &str) -> Option<(Token<'_>, usize)> {
    let dashes = rest.len() - rest.trim_start_matches('-').len();
    let after = &rest[dashes..];
    let (style, used) = match after.strip_prefix('[') {
        Some(inside) => {
            let end = inside.find(']')?;
            (&inside[..end], end + 2)
        }
        None => ("", 0),
    };
    let tail = &after[used..];
    let more = tail.len() - tail.trim_start_matches('-').len();
    let is_arrow = tail[more..].starts_with('>');
    is_arrow.then_some((Token::Arrow(style), dashes + used + more + 1))
}

fn digit_count(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

fn word_length(text: &str) -> usize {
    text.find(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '_' | '.' | '$')))
        .unwrap_or(text.len())
}

/// `3`, `1.5`, or a time such as `09:30`.
fn read_number(rest: &str) -> Option<(Token<'_>, usize)> {
    if let Some((seconds, length)) = read_clock(rest) {
        return Some((Token::Clock(seconds), length));
    }
    let whole = digit_count(rest);
    let length = match rest[whole..].strip_prefix('.').map(digit_count) {
        Some(fraction) if fraction > 0 => whole + 1 + fraction,
        _ => whole,
    };
    Some((Token::Number(rest[..length].parse().ok()?), length))
}

/// Hours, minutes and perhaps seconds.
fn read_clock(rest: &str) -> Option<(i32, usize)> {
    let mut length = 0;
    let mut parts = [0; 3];
    for (index, part) in parts.iter_mut().enumerate() {
        let digits = digit_count(&rest[length..]);
        if !(1..=2).contains(&digits) {
            return None;
        }
        *part = rest[length..length + digits].parse::<i32>().ok()?;
        length += digits;
        let goes_on = rest[length..].starts_with(':') && digit_count(&rest[length + 1..]) > 0;
        if goes_on && index < 2 {
            length += 1;
        } else if index == 0 {
            return None;
        } else {
            break;
        }
    }
    let [hours, minutes, seconds] = parts;
    let valid = hours <= 24 && minutes < 60 && seconds < 60;
    valid.then_some((hours * 3600 + minutes * 60 + seconds, length))
}

/// `2020/7/1`, `2020-07-01T10:00` or `1st of July 2020`.
fn read_date(rest: &str) -> Option<(Token<'_>, usize)> {
    let (day, length) = read_year_first(rest).or_else(|| read_day_first(rest))?;
    let time = rest[length..]
        .strip_prefix(['T', 't', ' '])
        .and_then(read_clock);
    if let Some((seconds, used)) = time {
        return Some((Token::Moment(day.at(seconds)), length + 1 + used));
    }
    Some((Token::Day(day), length))
}

fn read_year_first(rest: &str) -> Option<(Day, usize)> {
    let mut length = 0;
    let mut parts = [0; 3];
    for (index, part) in parts.iter_mut().enumerate() {
        let digits = digit_count(&rest[length..]);
        let longest = if index == 0 { 4 } else { 2 };
        if digits == 0 || digits > longest {
            return None;
        }
        *part = rest[length..length + digits].parse::<i32>().ok()?;
        length += digits;
        if index < 2 {
            rest[length..].strip_prefix(['-', '/', '.'])?;
            length += 1;
        }
    }
    let [year, month, day] = parts;
    Some((Day::of(year, month, day)?, length))
}

fn read_day_first(rest: &str) -> Option<(Day, usize)> {
    let digits = digit_count(rest);
    let day = rest[..digits].parse::<i32>().ok().filter(|_| digits <= 2)?;
    let mut length = digits;
    // `st`, `nd`, `rd`, `th`, `of`, `the` may stand before the month.
    for _ in 0..4 {
        length += gap(&rest[length..]);
        let word = word_length(&rest[length..]);
        if let Some(month) = find_month(&rest[length..length + word]) {
            length += word;
            let (year, used) = read_year(&rest[length..])?;
            return Some((Day::of(year, month, day)?, length + used));
        }
        length += word;
    }
    None
}

/// `July 1st, 2020`.
fn read_month_first(rest: &str) -> Option<(Token<'_>, usize)> {
    let word = word_length(rest);
    let month = find_month(&rest[..word])?;
    let mut length = word + gap(&rest[word..]);
    let digits = digit_count(&rest[length..]);
    let day = rest[length..length + digits].parse::<i32>().ok()?;
    length += digits;
    let suffix = rest[length..]
        .find(|ch: char| !ch.is_ascii_alphabetic())
        .filter(|suffix| *suffix <= 2)?;
    let (year, used) = read_year(&rest[length + suffix..])?;
    let day = Day::of(year, month, day)?;
    Some((Token::Day(day), length + suffix + used))
}

fn read_year(rest: &str) -> Option<(i32, usize)> {
    let before = gap(rest);
    let digits = digit_count(&rest[before..]);
    let year = rest[before..before + digits].parse().ok()?;
    (digits == 4).then_some((year, before + digits))
}

fn gap(rest: &str) -> usize {
    rest.find(|ch: char| !matches!(ch, ' ' | '\t' | ',' | '-' | '/' | '.'))
        .unwrap_or(rest.len())
}

fn read_relative(rest: &str) -> Option<(Token<'_>, usize)> {
    let letter = rest.chars().next()?.to_ascii_lowercase();
    let signed = rest.get(1..)?;
    let sign = match signed.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    let digits = digit_count(&signed[1..]);
    let count = signed[1..=digits].parse::<i32>().ok()?;
    matches!(letter, 'd' | 't' | 'e').then_some((Token::Relative(letter, sign * count), digits + 2))
}

fn read_word<'i>(rest: &'i str, last: Option<Token<'i>>) -> Option<(Token<'i>, usize)> {
    let length = word_length(rest);
    let word = Some(&rest[..length]).filter(|word| !word.is_empty())?;
    let known = WORDS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(word));
    if let Some((_, name)) = known {
        if *name == "as" && last == Some(Token::Word("displayed")) {
            return Some((Token::Rest(rest[length..].trim()), rest.len()));
        }
        return Some((Token::Word(name), length));
    }
    let token = match Weekday::find(word) {
        Some(day) => Token::Weekday(day),
        None => Token::Other(word),
    };
    Some((token, length))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(line: &str) -> Vec<Token<'_>> {
        let tokens = split(line).unwrap();
        tokens.into_iter().map(|(_, token, _)| token).collect()
    }

    #[test]
    fn should_read_dates_in_every_order() {
        // given
        let expected = Day::of(2020, 7, 1).unwrap();
        for text in [
            "2020-07-01",
            "2020/7/1",
            "1st of july 2020",
            "1 Jul 2020",
            "July 1st, 2020",
            "the 1st of July 2020",
        ] {
            // when
            let found = tokens(text).pop();
            // then
            assert_eq!(found, Some(Token::Day(expected)), "{text}");
        }
    }

    #[test]
    fn should_read_times_offsets_and_arrows() {
        // given
        let line = "[A b] -[#red]-> D+10 2020-07-01 09:30:00 {Bob:50%} 09:00 12 #abc/Green";
        // when
        let found = tokens(line);
        // then
        let moment = Day::of(2020, 7, 1).unwrap().at(9 * 3600 + 1800);
        assert_eq!(
            found,
            [
                Token::Task("A b"),
                Token::Arrow("#red"),
                Token::Relative('d', 10),
                Token::Moment(moment),
                Token::Resource("Bob:50%"),
                Token::Clock(9 * 3600),
                Token::Number(12.),
                Token::Color("#abc"),
                Token::Slash,
                Token::Other("Green"),
            ]
        );
    }

    #[test]
    fn should_name_a_character_that_starts_no_word() {
        // given
        let line = "[A] lasts ? days";
        // when
        let error = split(line).unwrap_err();
        // then
        assert_eq!(error, "unexpected '?' at column 11");
    }
}
