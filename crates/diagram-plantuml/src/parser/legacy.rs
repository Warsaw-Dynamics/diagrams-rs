//! Reads the old syntax of activity diagrams line by line.
pub(crate) mod lexer;
pub(crate) mod syntax;

use super::{
    BodySource,
    error::{FailureKind, ParseFailure},
    statements::{self, Reading, Row, Skipped},
};
use crate::{
    RenderError,
    budget::Budget,
    graphs::{LegacyBuilder, Model},
};
use syntax::Step;

/// How many lines a quoted text may take.
const LONGEST_TEXT: usize = 200;

pub(crate) fn read(
    body: &BodySource<'_>,
    budget: &mut Budget,
) -> Result<Reading<Model>, RenderError> {
    let rows = statements::split(body, budget)?;
    let mut builder = LegacyBuilder::default();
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
        let Some(step) = parse_line(&text, budget)? else {
            skipped.push(skip(row, "a line that is no part of an activity diagram"));
            continue;
        };
        let (step, used) = fill_note(step, &rows[index..]);
        index += used;
        let outcome = builder.apply(step);
        budget.depth(builder.depth())?;
        match outcome {
            Ok(()) => understood += 1,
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

/// `None` when no statement looks like this; an error only when the render has to stop.
fn parse_line(text: &str, budget: &mut Budget) -> Result<Option<Step>, RenderError> {
    let Some(tokens) = lexer::read(text) else {
        return Ok(None);
    };
    let tokens = statements::tokens(tokens, budget);
    match super::generated_legacy::StatementParser::new().parse(tokens) {
        Ok(step) => Ok(Some(step)),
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

/// The first statement, and the number of rows it takes: a quoted text may go on below.
fn gather(rows: &[Row]) -> (String, usize) {
    let first = &rows[0].text;
    let is_note = first.to_ascii_lowercase().starts_with("note");
    if is_note || is_quoted_whole(first) {
        return (first.clone(), 1);
    }
    let below = rows.iter().take(LONGEST_TEXT).skip(1);
    let end = below
        .map(|row| &row.text)
        .position(|text| !is_quoted_whole(text));
    match end {
        Some(place) => {
            let rest = statements::join_text(&rows[1..place + 2]);
            // The lines with nothing but a quotation mark are not part of the text.
            let first = first
                .strip_suffix('"')
                .map_or_else(|| format!("{first}\n"), |before| format!("{before}\""));
            let last = rest.rfind('"').unwrap_or(rest.len());
            let (text, end) = rest.split_at(last);
            (
                format!("{first}{}{end}", text.trim_end_matches([' ', '\n'])),
                place + 2,
            )
        }
        None => (first.clone(), 1),
    }
}

fn is_quoted_whole(text: &str) -> bool {
    text.matches('"').count().is_multiple_of(2)
}

/// Adds the lines up to `end note`, and says how many there are.
fn fill_note(step: Step, rows: &[Row]) -> (Step, usize) {
    let Step::Note {
        subject,
        looks,
        text: None,
    } = step
    else {
        return (step, 0);
    };
    let length = rows
        .iter()
        .position(|row| statements::is_end_of(&row.text, &["note"]));
    let length = length.unwrap_or(rows.len());
    let step = Step::Note {
        subject,
        looks,
        text: Some(statements::join_whole_text(&rows[..length])),
    };
    (step, (length + 1).min(rows.len()))
}

#[cfg(test)]
mod tests;
