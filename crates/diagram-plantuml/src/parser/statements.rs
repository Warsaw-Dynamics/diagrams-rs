//! Families that PlantUML reads line by line: each line is a statement, and a bad one costs only itself.
use super::{BodySource, context};
use crate::{
    RenderError,
    budget::{Budget, bound},
};
use std::ops::Range;

/// Most lost lines a diagram names; the rest are only counted.
const MOST_MESSAGES: usize = 20;

#[derive(Clone, Debug)]
pub(crate) struct Row {
    /// Without the spaces around it.
    pub text: String,
    /// The spaces before the text.
    pub indent: String,
    /// The spaces behind the text.
    pub tail: String,
    pub span: Range<usize>,
}

/// A line nothing understood.
#[derive(Clone, Debug)]
pub(crate) struct Skipped {
    pub span: Range<usize>,
    pub text: String,
    pub reason: &'static str,
}

/// A model and how well its text was understood.
pub(crate) struct Reading<T> {
    pub model: T,
    pub understood: usize,
    pub skipped: Vec<Skipped>,
}

impl<T> Reading<T> {
    /// The model and a message for each lost line, or an error when most lines are lost.
    /// The error names a line of the preprocessed text, as those of all parsers do.
    pub fn accept(
        self,
        document: &crate::origin::Document,
    ) -> Result<(T, Vec<String>), RenderError> {
        let Some(first) = self.skipped.first() else {
            return Ok((self.model, Vec::new()));
        };
        let describe = |skipped: &Skipped| {
            let line = document.text[..skipped.span.start].matches('\n').count();
            let place = document.places.get(line).copied().unwrap_or_default();
            let text: String = skipped.text.chars().take(120).collect();
            let place = document.describe(place);
            format!(
                "PlantUML at {place}: {} is left out: {text:?}",
                skipped.reason
            )
        };
        if self.understood <= self.skipped.len() {
            let line = document.text[..first.span.start].matches('\n').count() + 1;
            let text: String = first.text.chars().take(120).collect();
            let message = format!(
                "PlantUML at line {line}, column 1: {}: {text:?}",
                first.reason
            );
            return Err(RenderError::InvalidSource(message));
        }
        let hidden = self.skipped.len().saturating_sub(MOST_MESSAGES);
        let more = (hidden > 0).then(|| format!("PlantUML: {hidden} more lines were left out"));
        let messages = self.skipped.iter().take(MOST_MESSAGES).map(describe);
        Ok((self.model, messages.chain(more).collect()))
    }
}

/// The lines of the diagram without comments. Blank lines stay: blocks of text keep them.
pub(crate) fn split(body: &BodySource<'_>, budget: &mut Budget) -> Result<Vec<Row>, RenderError> {
    bound(
        "diagram bytes",
        body.range.len(),
        budget.limits.source_bytes,
    )?;
    let mut rows = Vec::new();
    let mut start = body.range.start;
    let mut in_comment = false;
    for physical in body.document.text[body.range.clone()].split_inclusive('\n') {
        budget.charge(physical.len())?;
        let span = start..start + physical.len();
        start = span.end;
        let raw = physical.trim_end();
        let text = raw.trim_start();
        in_comment |= text.starts_with("/'");
        if in_comment {
            in_comment = !raw.contains("'/");
            continue;
        }
        if text.starts_with('\'') {
            continue;
        }
        bound("diagram lines", rows.len() + 1, budget.limits.model_items)?;
        rows.push(Row {
            indent: raw[..raw.len() - text.len()].to_owned(),
            text: text.to_owned(),
            tail: physical[raw.len()..]
                .trim_end_matches(['\r', '\n'])
                .to_owned(),
            span,
        });
    }
    Ok(rows)
}

/// The words that end a block, such as `end note`, written with or without the space.
pub(crate) fn is_end_of(text: &str, names: &[&str]) -> bool {
    let word = text.trim().to_ascii_lowercase();
    word.strip_prefix("end")
        .is_some_and(|rest| names.contains(&rest.trim_start()))
}

/// Text lines joined, without the indentation they share.
pub(crate) fn join_text(rows: &[Row]) -> String {
    let filled = rows.iter().filter(|row| !row.text.is_empty());
    let shared = filled.map(|row| row.indent.len()).min().unwrap_or(0);
    let lines = rows.iter().map(|row| {
        let indent = row.indent.get(shared..).unwrap_or("");
        format!("{indent}{}", row.text)
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The same with the spaces at the ends of the lines.
pub(crate) fn join_whole_text(rows: &[Row]) -> String {
    let whole = rows.iter().map(|row| Row {
        text: format!("{}{}", row.text, row.tail),
        ..row.clone()
    });
    join_text(&whole.collect::<Vec<_>>())
}

/// Runs a generated parser over the tokens of one line.
pub(crate) fn tokens<T>(
    tokens: Vec<T>,
    budget: &Budget,
) -> impl Iterator<Item = Result<(usize, T, usize), super::error::ParseFailure>> {
    let control = budget.control.clone();
    let tokens = tokens
        .into_iter()
        .enumerate()
        .map(|(place, token)| (place, token, place + 1))
        .collect();
    context::Checked::new(tokens, control)
}
