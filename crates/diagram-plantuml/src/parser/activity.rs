//! Reads the new syntax of activity diagrams line by line.
//! Based on PlantUML MIT CommandActivity3 and others. Copyright 2009-2024 Arnaud Roques.
mod builder;
pub(crate) mod lexer;
pub(crate) mod syntax;

use super::{
    BodySource,
    error::{FailureKind, ParseFailure},
    statements::{self, Reading, Row, Skipped},
};
use crate::{RenderError, activity::model::Activity, budget::Budget};
use syntax::{Core, Line};

pub(crate) fn read(
    body: &BodySource<'_>,
    budget: &mut Budget,
) -> Result<Reading<Activity>, RenderError> {
    let rows = statements::split(body, budget)?;
    let mut builder = builder::Builder::default();
    let mut understood = 0;
    let mut skipped = Vec::new();
    let mut index = 0;
    while let Some(row) = rows.get(index) {
        if row.text.is_empty() {
            index += 1;
            continue;
        }
        budget.item()?;
        let (text, used) = gather(&rows[index..]);
        index += used;
        budget.charge(text.len() + 1)?;
        let Some(line) = parse_line(&text, budget)? else {
            skipped.push(skip(row, "a line that is no part of an activity diagram"));
            continue;
        };
        let (line, used) = fill_note(line, &rows[index..]);
        index += used;
        let outcome = builder.apply(line);
        budget.depth(builder.depth())?;
        match outcome {
            Ok(()) => {
                understood += 1;
                builder.warn_of_end(&text);
            }
            Err(reason) => skipped.push(skip(row, reason)),
        }
    }
    Ok(Reading {
        model: builder.finish(),
        understood,
        skipped,
    })
}

fn skip(row: &Row, reason: &'static str) -> Skipped {
    Skipped {
        span: row.span.clone(),
        text: row.text.clone(),
        reason,
    }
}

/// How many lines a statement may take.
const LONGEST_TEXT: usize = 500;

/// `None` when no statement looks like this; an error only when the render has to stop.
fn parse_line(text: &str, budget: &mut Budget) -> Result<Option<Line>, RenderError> {
    let Some(tokens) = lexer::read(text) else {
        return Ok(None);
    };
    let tokens = statements::tokens(tokens, budget);
    match super::generated_activity::StatementParser::new().parse(tokens) {
        Ok(line) => Ok(Some(line)),
        Err(lalrpop_util::ParseError::User {
            error:
                ParseFailure {
                    kind: FailureKind::Terminal(error),
                    ..
                },
        }) => Err(error),
        Err(_) => Ok(None),
    }
}

/// What ends a statement that may run over several lines.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ending {
    Line,
    /// A semicolon, with looks after it.
    Action,
    Semicolon,
    /// As many closing brackets as opening ones.
    Brackets,
}

/// The first statement, and the number of rows it takes: only one when its end is missing.
fn gather(rows: &[Row]) -> (String, usize) {
    let first = &rows[0].text;
    let ending = find_ending(first);
    if is_ended(first, ending) {
        return (first.clone(), 1);
    }
    let mut depth = count_brackets(first);
    for (place, row) in rows.iter().enumerate().take(LONGEST_TEXT).skip(1) {
        depth += count_brackets(&row.text);
        let ends = match ending {
            Ending::Brackets => depth <= 0,
            ending => is_ended(&row.text, ending),
        };
        if ends {
            return (join(&rows[..=place], ending), place + 1);
        }
    }
    (first.clone(), 1)
}

/// Actions and arrows keep the indentation that their lines do not share.
fn join(rows: &[Row], ending: Ending) -> String {
    if ending == Ending::Brackets {
        let indents = std::iter::once("").chain(rows.iter().skip(1).map(|row| row.indent.as_str()));
        let lines = indents
            .zip(rows)
            .map(|(indent, row)| format!("{indent}{}{}", row.text, row.tail));
        let text = lines.collect::<Vec<_>>().join("\n");
        return text
            .strip_suffix("\n)")
            .map_or(text.clone(), |text| format!("{text})"));
    }
    let text = statements::join_text(rows);
    match text.split_once(':') {
        Some((word, text)) if word.trim() == "backward" => {
            format!("backward:{}", text.trim_start_matches(' '))
        }
        _ => text.trim_start().to_owned(),
    }
}

fn find_ending(text: &str) -> Ending {
    let lower = text.to_ascii_lowercase();
    if let Some((_, used)) = lexer::read_arrow(text) {
        return match text[used..].trim().is_empty() {
            true => Ending::Line,
            false => Ending::Semicolon,
        };
    }
    let start = lower.find(':').map_or("", |end| lower[..end].trim());
    let has_colon = lower.contains(':');
    let is_test = lower
        .split_once(':')
        .is_some_and(|(_, rest)| lexer::is_condition(rest));
    let is_spot = text
        .split_once(':')
        .is_some_and(|(_, rest)| lexer::find_spot(rest).is_some());
    if start.starts_with('#') && is_spot {
        return Ending::Line;
    }
    if start.starts_with('#') && is_test {
        return Ending::Brackets;
    }
    let is_action = start.is_empty() || start.starts_with('#') && !start.contains(' ');
    if has_colon && (is_action || start.ends_with("backward") || start == "repeat") {
        return Ending::Action;
    }
    let words = [
        "if", "elseif", "else", "while", "repeat", "switch", "(", "#",
    ];
    match words.iter().any(|word| lower.starts_with(word)) {
        true => Ending::Brackets,
        false => Ending::Line,
    }
}

fn is_ended(text: &str, ending: Ending) -> bool {
    match ending {
        Ending::Line => true,
        Ending::Action => lexer::find_action_end(text).is_some(),
        Ending::Semicolon => text.trim_end().ends_with(';'),
        Ending::Brackets => count_brackets(text) <= 0,
    }
}

fn count_brackets(text: &str) -> i64 {
    text.chars().fold(0, |depth, ch| match ch {
        '(' => depth + 1,
        ')' => depth - 1,
        _ => depth,
    })
}

/// Adds the lines up to `end note`, and says how many there are.
fn fill_note(line: Line, rows: &[Row]) -> (Line, usize) {
    let Core::Note {
        is_floating,
        side,
        text: None,
    } = line.core
    else {
        return (line, 0);
    };
    let length = rows
        .iter()
        .position(|row| statements::is_end_of(&row.text, &["note"]));
    let length = length.unwrap_or(rows.len());
    let core = Core::Note {
        is_floating,
        side,
        text: Some(statements::join_whole_text(&rows[..length])),
    };
    (Line { core, ..line }, (length + 1).min(rows.len()))
}

#[cfg(test)]
mod tests;
