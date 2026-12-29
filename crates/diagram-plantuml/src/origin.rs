//! Where the lines of the preprocessed text were written.
use super::{budget::Budget, style::Preamble};
use crate::RenderError;
use std::sync::LazyLock;

/// A line of a source file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Place {
    /// An index into [`Document::files`]; 0 is the main source.
    pub file: usize,
    /// One-based.
    pub line: usize,
    /// The preprocessor wrote this text; it does not stand like this in the file.
    pub changed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub text: String,
    pub place: Place,
}

impl Line {
    #[cfg(test)]
    pub fn first(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            place: Place {
                line: 1,
                ..Place::default()
            },
        }
    }
}

/// One diagram after preprocessing, wrapped in plain `@start` and `@end` lines.
#[derive(Default)]
pub(super) struct Document {
    pub text: String,
    /// What follows the `@start` word.
    pub options: String,
    /// The origin of each line of `text`.
    pub places: Vec<Place>,
    /// Names of the files the text came from, the main source first.
    pub files: Vec<String>,
    /// Styles, titles and settings, taken out of the text.
    pub preamble: Preamble,
}

pub(super) static EMPTY: LazyLock<Document> = LazyLock::new(Document::default);

impl Document {
    /// An error at the line and column of `text` where parsing failed.
    pub fn map_failure(
        &self,
        failure: super::parser::error::ParseFailure,
        budget: &mut Budget,
    ) -> RenderError {
        use super::parser::error::FailureKind;
        let (line, column) = match budget.charge(self.text.len()) {
            Ok(()) => self.locate(failure.span.start),
            Err(error) => return error,
        };
        let place = format!("PlantUML at line {line}, column {column}");
        match failure.kind {
            FailureKind::Terminal(error) => error,
            FailureKind::Syntax(detail) => RenderError::InvalidSource(format!("{place}: {detail}")),
            FailureKind::Unsupported(detail) => {
                RenderError::UnsupportedFeature(format!("{place}: {detail}"))
            }
        }
    }

    /// The one-based line and byte column of `byte` in `text`.
    fn locate(&self, byte: usize) -> (usize, usize) {
        let before = &self.text.as_bytes()[..byte.min(self.text.len())];
        let line = before.iter().filter(|&&byte| byte == b'\n').count() + 1;
        let column = match before.iter().rposition(|&byte| byte == b'\n') {
            Some(newline) => before.len() - newline,
            None => before.len() + 1,
        };
        (line, column)
    }

    /// Moves the line number of a message about `text` to the file it came from.
    pub fn map_error(&self, error: RenderError) -> RenderError {
        match error {
            RenderError::InvalidSource(message) => {
                RenderError::InvalidSource(self.map_message(message))
            }
            RenderError::UnsupportedFeature(message) => {
                RenderError::UnsupportedFeature(self.map_message(message))
            }
            other => other,
        }
    }

    fn map_message(&self, message: String) -> String {
        let Some(rest) = message.strip_prefix("PlantUML at line ") else {
            return message;
        };
        let digits = rest
            .find(|ch: char| !ch.is_ascii_digit())
            .unwrap_or(rest.len());
        let line = rest[..digits].parse::<usize>().unwrap_or(0);
        let Some(place) = line.checked_sub(1).and_then(|index| self.places.get(index)) else {
            return message;
        };
        let mapped = format!("PlantUML at {}{}", self.describe(*place), &rest[digits..]);
        if !place.changed {
            return mapped;
        }
        let text: String = self
            .text
            .lines()
            .nth(line - 1)
            .unwrap_or("")
            .trim()
            .chars()
            .take(120)
            .collect();
        format!("{mapped} (preprocessed to {text:?})")
    }

    /// `line 3`, or `line 3 of common.puml` outside the main source.
    pub fn describe(&self, place: Place) -> String {
        describe(place, &self.files)
    }

    /// Adds the place of the label `text` to an error found while reading it.
    pub fn label_error(&self, text: &str, error: RenderError) -> RenderError {
        let place = |message: String| {
            let detail = message
                .strip_prefix("PlantUML at line ")
                .and_then(|rest| rest.split_once(": "))
                .map_or(message.as_str(), |(_, detail)| detail);
            match self.find_label(text) {
                Some((line, column)) => {
                    format!("PlantUML at line {line}, column {column}: {detail}")
                }
                None => format!("PlantUML label {text:?}: {detail}"),
            }
        };
        match error {
            RenderError::UnsupportedFeature(message) => {
                RenderError::UnsupportedFeature(place(message))
            }
            RenderError::InvalidSource(message) => RenderError::InvalidSource(place(message)),
            other => other,
        }
    }

    // Family models carry no label positions; the first occurrence is the best guess.
    fn find_label(&self, text: &str) -> Option<(usize, usize)> {
        let first = text.lines().next().filter(|line| !line.is_empty())?;
        self.text.find(first).map(|byte| self.locate(byte))
    }
}

pub(super) fn describe(place: Place, files: &[String]) -> String {
    match (place.file, files.get(place.file)) {
        (0, _) | (_, None) => format!("line {}", place.line),
        (_, Some(name)) => format!("line {} of {name}", place.line),
    }
}

#[cfg(test)]
mod tests {
    use super::{super::parser::error::ParseFailure, *};
    use crate::RenderOptions;

    fn document() -> Document {
        let place = |file, line, changed| Place {
            file,
            line,
            changed,
        };
        Document {
            options: String::new(),
            text: "@startuml\nA -> Ω\nB -> C : x\n@enduml\n".into(),
            places: vec![
                place(0, 4, false),
                place(0, 7, false),
                place(1, 2, true),
                place(0, 9, false),
            ],
            files: vec!["main.puml".into(), "common.puml".into()],
            preamble: Preamble::default(),
        }
    }

    #[test]
    fn should_name_the_line_the_file_and_the_generated_text() {
        let document = document();
        for (start, expected) in [
            (15, "line 7, column 6: bad"),
            (
                18,
                "line 2 of common.puml, column 1: bad (preprocessed to \"B -> C : x\")",
            ),
        ] {
            // given
            let mut budget = Budget::new(&RenderOptions::default());
            let failure = ParseFailure::syntax(start..start + 1, "bad");
            // when
            let error = document.map_error(document.map_failure(failure, &mut budget));
            // then
            assert_eq!(
                error,
                RenderError::InvalidSource(format!("PlantUML at {expected}"))
            );
        }
    }

    #[test]
    fn should_point_label_errors_at_the_label() {
        // given
        let document = document();
        let error = RenderError::UnsupportedFeature("PlantUML at line 1, column 1: tag".into());
        // when
        let error = document.map_error(document.label_error("Ω", error));
        // then
        assert_eq!(
            error,
            RenderError::UnsupportedFeature("PlantUML at line 7, column 6: tag".into())
        );
    }
}
