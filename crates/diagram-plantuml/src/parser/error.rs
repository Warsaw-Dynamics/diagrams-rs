use super::BodySource;
use crate::{RenderError, budget::Budget};
use std::borrow::Cow;
use std::ops::Range;

#[derive(Debug)]
pub(crate) enum FailureKind {
    Syntax(Cow<'static, str>),
    Unsupported(Cow<'static, str>),
    Terminal(RenderError),
}

#[derive(Debug)]
pub(crate) struct ParseFailure {
    pub span: Range<usize>,
    pub kind: FailureKind,
}

impl From<RenderError> for ParseFailure {
    fn from(error: RenderError) -> Self {
        Self::terminal(error)
    }
}

impl ParseFailure {
    pub fn syntax(span: Range<usize>, detail: &'static str) -> Self {
        Self {
            span,
            kind: FailureKind::Syntax(detail.into()),
        }
    }

    pub fn unsupported(span: Range<usize>, detail: &'static str) -> Self {
        Self {
            span,
            kind: FailureKind::Unsupported(detail.into()),
        }
    }

    pub fn terminal(error: RenderError) -> Self {
        Self {
            span: 0..0,
            kind: FailureKind::Terminal(error),
        }
    }

    pub fn owned_syntax(span: Range<usize>, detail: String) -> Self {
        Self {
            span,
            kind: FailureKind::Syntax(detail.into()),
        }
    }

    #[cfg(test)]
    pub fn into_line(self, line: usize) -> RenderError {
        match self.kind {
            FailureKind::Syntax(message) => super::super::budget::invalid(line, message),
            FailureKind::Unsupported(message) => super::super::budget::unsupported(line, &message),
            FailureKind::Terminal(error) => error,
        }
    }

    pub fn into_document(
        self,
        document: &super::super::origin::Document,
        budget: &mut super::super::budget::Budget,
    ) -> RenderError {
        document.map_failure(self, budget)
    }
}

pub(crate) fn generated_failure<T>(
    error: lalrpop_util::ParseError<usize, T, ParseFailure>,
    eof: usize,
    detail: &'static str,
) -> ParseFailure {
    use lalrpop_util::ParseError;
    match error {
        ParseError::User { error } => error,
        ParseError::InvalidToken { location } => ParseFailure::syntax(location..location, detail),
        ParseError::UnrecognizedEof { .. } => ParseFailure::syntax(eof..eof, detail),
        ParseError::UnrecognizedToken {
            token: (start, _, end),
            ..
        }
        | ParseError::ExtraToken {
            token: (start, _, end),
        } => ParseFailure::syntax(start..end, detail),
    }
}

/// Adds the offending line to what is said about it.
pub(crate) fn diagnose(
    mut error: ParseFailure,
    body: &BodySource<'_>,
    budget: &mut Budget,
) -> RenderError {
    if matches!(error.kind, FailureKind::Terminal(_)) {
        return error.into_document(body.document, budget);
    }
    let text = &body.document.text;
    let start = error.span.start.min(text.len());
    let head = text[..start].rfind('\n').map_or(0, |index| index + 1);
    let tail = text[start..]
        .find('\n')
        .map_or(text.len(), |index| start + index);
    let row = &text[head..tail];
    if let Err(error) = budget.charge(row.len().saturating_mul(4) + 128) {
        return error;
    }
    let kind = match error.kind {
        FailureKind::Syntax(detail) => FailureKind::Syntax(format!("{detail}: {row}").into()),
        FailureKind::Unsupported(detail) => {
            FailureKind::Unsupported(format!("{detail}: {row}").into())
        }
        FailureKind::Terminal(_) => unreachable!(),
    };
    error.kind = kind;
    error.into_document(body.document, budget)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_preserve_render_error_category_and_location_in_terminal_conversion() {
        // given
        for error in [
            RenderError::Backend("PlantUML model items value 2 exceeds limit 1".into()),
            RenderError::Cancelled("operation cancelled".into()),
            RenderError::InvalidSource("PlantUML at line 7, column 3: located primitive".into()),
        ] {
            let expected = error.to_string();
            let category = std::mem::discriminant(&error);
            let mut budget = crate::budget::Budget::new(&crate::RenderOptions::default());
            // when
            let failure = ParseFailure::from(error);
            assert!(matches!(failure.kind, FailureKind::Terminal(_)));
            let actual = failure.into_document(&crate::origin::EMPTY, &mut budget);
            // then
            assert_eq!(std::mem::discriminant(&actual), category);
            assert_eq!(actual.to_string(), expected);
        }
    }
}
