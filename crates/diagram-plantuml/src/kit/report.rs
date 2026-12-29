//! The statements of a diagram, and the account of those that were not understood.
use crate::{RenderError, budget::invalid, origin::Document, parser::BodySource};
use lalrpop_util::ParseError;

/// Most diagnostics a diagram gives; the rest are only counted.
const MOST_MESSAGES: usize = 40;

/// One line of the preprocessed diagram.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Statement<'d> {
    pub text: &'d str,
    /// One-based, in the preprocessed text.
    pub line: usize,
}

/// The lines between `@start` and `@end`, blank ones included.
pub(crate) fn list_statements<'d>(body: &BodySource<'d>) -> Vec<Statement<'d>> {
    let text = body.document.text.as_str();
    let first = text[..body.range.start].matches('\n').count() + 1;
    text[body.range.clone()]
        .lines()
        .enumerate()
        .map(|(index, text)| Statement {
            text,
            line: first + index,
        })
        .collect()
}

/// Collects the lines that were left out, and refuses a diagram that is mostly foreign.
#[derive(Default)]
pub(crate) struct Report {
    understood: usize,
    left_out: Vec<(usize, String)>,
    remarks: Vec<(usize, String)>,
}

impl Report {
    pub fn understand(&mut self) {
        self.understood += 1;
    }

    pub fn leave_out(&mut self, statement: Statement<'_>, reason: impl std::fmt::Display) {
        let text: String = statement.text.trim().chars().take(120).collect();
        self.left_out
            .push((statement.line, format!("left out {text:?}: {reason}")));
    }

    /// Notes something about a line that is drawn all the same.
    pub fn remark(&mut self, line: usize, message: impl Into<String>) {
        self.remarks.push((line, message.into()));
    }

    /// The messages, or an error naming the first foreign line when most lines are foreign.
    pub fn finish(self, document: &Document) -> Result<Vec<String>, RenderError> {
        if self.left_out.len() > self.understood {
            let (line, message) = &self.left_out[0];
            return Err(invalid(*line, message));
        }
        let all: Vec<_> = self.left_out.into_iter().chain(self.remarks).collect();
        let hidden = all.len().saturating_sub(MOST_MESSAGES);
        let more = (hidden > 0).then(|| format!("PlantUML: {hidden} more lines were left out"));
        let place = |line: usize| match document.places.get(line - 1) {
            Some(place) => document.describe(*place),
            None => format!("line {line}"),
        };
        Ok(all
            .into_iter()
            .take(MOST_MESSAGES)
            .map(|(line, message)| format!("PlantUML at {}: {message}", place(line)))
            .chain(more)
            .collect())
    }
}

/// Says what a grammar did not expect in `line`.
pub(crate) fn describe<T>(line: &str, error: ParseError<usize, T, String>) -> String {
    match error {
        ParseError::UnrecognizedToken {
            token: (start, _, end),
            ..
        }
        | ParseError::ExtraToken {
            token: (start, _, end),
        } => match line.get(start..end).filter(|part| !part.is_empty()) {
            Some(part) => format!("{part:?} is not expected there"),
            None => "something is missing".into(),
        },
        ParseError::UnrecognizedEof { .. } => "it is not finished".into(),
        ParseError::InvalidToken { .. } => "unknown word".into(),
        ParseError::User { error } => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn statement(line: usize) -> Statement<'static> {
        Statement { text: "what", line }
    }

    #[test]
    fn should_name_the_lines_left_out_of_an_understood_diagram() {
        // given
        let mut report = Report::default();
        report.understand();
        report.leave_out(statement(3), "no such command");
        // when
        let messages = report.finish(&Document::default()).unwrap();
        // then
        assert_eq!(
            messages,
            ["PlantUML at line 3: left out \"what\": no such command"]
        );
    }

    #[test]
    fn should_refuse_a_diagram_that_is_mostly_foreign() {
        // given
        let mut report = Report::default();
        report.understand();
        report.leave_out(statement(3), "bad");
        report.leave_out(statement(4), "bad");
        // when
        let error = report.finish(&Document::default()).unwrap_err();
        // then
        assert!(error.to_string().contains("line 3"), "{error}");
    }
}
