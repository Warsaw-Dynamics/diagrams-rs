//! Reads sequence diagrams line by line, in the order MIT SequenceDiagramFactory tries its commands.
//! Copyright 2009-2024 Arnaud Roques.
mod builder;
pub(crate) mod lexer;
mod numbering;
pub(crate) mod syntax;

use super::{
    BodySource,
    error::{FailureKind, ParseFailure},
    statements::{self, Reading, Row, Skipped},
};
use crate::{RenderError, budget::Budget, sequence::model::Sequence};
use syntax::{Name, Statement};

pub(crate) fn read(
    body: &BodySource<'_>,
    budget: &mut Budget,
) -> Result<Reading<Sequence>, RenderError> {
    let rows = statements::split(body, budget)?;
    let mut builder = builder::Builder::default();
    let mut reading = Reading {
        model: Sequence::default(),
        understood: 0,
        skipped: Vec::new(),
    };
    let text = body.document.text.as_str();
    let mut index = 0;
    let mut start = 0;
    builder.line = 1;
    while let Some(row) = rows.get(index) {
        index += 1;
        builder.line += text
            .get(start..row.span.start)
            .map_or(0, |passed| passed.matches('\n').count());
        start = row.span.start;
        if row.text.is_empty() {
            continue;
        }
        budget.item()?;
        let statement = match parse_line(&row.text, budget)? {
            Some(statement) => statement,
            None => {
                reading
                    .skipped
                    .push(skip(row, "a line that is no part of a sequence diagram"));
                continue;
            }
        };
        let (statement, used) = fill_block(statement, &rows[index..]);
        index += used;
        let outcome = builder.apply(statement);
        budget.depth(builder.depth())?;
        match outcome {
            Ok(()) => reading.understood += 1,
            Err(reason) => reading.skipped.push(skip(row, reason)),
        }
    }
    reading.model = builder.finish();
    Ok(reading)
}

fn skip(row: &Row, reason: &'static str) -> Skipped {
    Skipped {
        span: row.span.clone(),
        text: row.text.clone(),
        reason,
    }
}

/// `None` when no statement looks like this; an error only when the render has to stop.
pub(super) fn parse_line(
    line: &str,
    budget: &mut Budget,
) -> Result<Option<Statement>, RenderError> {
    budget.charge(line.len() + 1)?;
    for tokens in [lexer::read_message(line), lexer::read_command(line)] {
        let Some(tokens) = tokens else { continue };
        budget.charge(tokens.len())?;
        let tokens = statements::tokens(tokens, budget);
        match super::generated_sequence::LineParser::new().parse(tokens) {
            Ok(statement) => return Ok(Some(statement)),
            Err(lalrpop_util::ParseError::User {
                error:
                    ParseFailure {
                        kind: FailureKind::Terminal(error),
                        ..
                    },
            }) => return Err(error),
            Err(_) => {}
        }
    }
    Ok(None)
}

/// Text lines with the spaces at their ends, in which a backslash is only that.
fn join_literally(rows: &[Row]) -> String {
    statements::join_whole_text(rows).replace('\\', "\\\\")
}

/// Adds the lines that belong to the statement, and says how many there are.
fn fill_block(statement: Statement, rows: &[Row]) -> (Statement, usize) {
    let block = |is_end: &dyn Fn(&str) -> bool| {
        let length = rows.iter().position(|row| is_end(&row.text));
        let length = length.unwrap_or(rows.len());
        let used = (length + 1).min(rows.len());
        (join_literally(&rows[..length]), used)
    };
    match statement {
        Statement::Note(mut note) if note.text.is_none() => {
            let is_end = |text: &str| statements::is_end_of(text, &["note", "hnote", "rnote"]);
            let (text, used) = block(&is_end);
            note.text = (used > 1).then_some(text);
            (Statement::Note(note), used)
        }
        Statement::Reference {
            names,
            extras,
            text: None,
        } => {
            let (text, used) = block(&|text| statements::is_end_of(text, &["", "ref"]));
            let text = Some(text);
            (
                Statement::Reference {
                    names,
                    extras,
                    text,
                },
                used,
            )
        }
        Statement::Declare {
            creates,
            kind,
            name,
            extras,
            opens: true,
        } => {
            let (text, used) = block(&|text| text.trim() == "]");
            let declared = Statement::Declare {
                creates,
                kind,
                name: Name::shown(name.code, text),
                extras,
                opens: false,
            };
            (declared, used)
        }
        statement => (statement, 0),
    }
}

#[cfg(test)]
mod tests;
