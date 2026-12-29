//! Finds the body of a preprocessed diagram between its `@start` and `@end` lines.
//! Based on PlantUML MIT BlockUmlBuilder, DiagramType. Copyright 2009-2024 Arnaud Roques.
use super::{
    BodySource,
    error::ParseFailure,
    ownership::{Kind, Ownership},
};
use crate::{
    RenderError,
    budget::{Budget, bound},
    origin::Document,
    preprocess::LARGEST_GROWTH,
    source::Wrapper,
};
#[cfg(test)]
use std::ops::Range;

pub(crate) struct ParsedDocument<'s> {
    pub wrapper: Wrapper,
    pub body: BodySource<'s>,
}

pub(crate) fn parse<'s>(
    document: &'s Document,
    budget: &mut Budget,
) -> Result<ParsedDocument<'s>, RenderError> {
    bound(
        "document source bytes",
        document.text.len(),
        budget.limits.source_bytes.saturating_mul(LARGEST_GROWTH),
    )?;
    budget.charge(document.text.len())?;
    scan(document, budget).map_err(|error| error.into_document(document, budget))
}

fn scan<'s>(
    document: &'s Document,
    budget: &mut Budget,
) -> Result<ParsedDocument<'s>, ParseFailure> {
    let text = document.text.as_str();
    let start = text.find('\n').map_or(text.len(), |newline| newline + 1);
    let mut ownership = Ownership::default();
    let row = ownership.classify(text[..start].trim_end(), budget)?;
    let Kind::Start(wrapper) = row.kind else {
        return Err(ParseFailure::syntax(0..start, "expected a diagram"));
    };
    ownership.advance(&row, &row.text, budget)?;
    let range = start..find_end(text, start);
    // PlantUML draws the axes of a chart that only has a style.
    let is_plain_chart = wrapper == Wrapper::Chart && !document.preamble.sheet.is_empty();
    if text[range.clone()].trim().is_empty() && !is_plain_chart {
        let reason = match document.preamble.diagnostics.first() {
            Some(problem) => format!("the diagram is empty; {problem}"),
            None => "the diagram is empty".into(),
        };
        return Err(ParseFailure::owned_syntax(0..start, reason));
    }
    Ok(ParsedDocument {
        wrapper,
        body: BodySource {
            document,
            range,
            ownership,
            adapters: std::mem::size_of::<BodySource<'_>>(),
        },
    })
}

/// Where the last `@end` line starts.
fn find_end(text: &str, start: usize) -> usize {
    text[start..]
        .rfind("@end")
        .map_or(text.len(), |end| start + end)
}

/// The bytes of `range` that are not blank at its start.
#[cfg(test)]
fn first_text(text: &str, range: Range<usize>) -> usize {
    let body = &text[range.clone()];
    range.start + body.len() - body.trim_start().len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RenderOptions;

    #[test]
    fn should_borrow_the_body_between_the_wrappers() {
        // given
        let mut budget = Budget::new(&RenderOptions::default());
        let source = "@startjson\n\n{\"a\": \"@end\"}\n@endjson";
        let document = crate::preprocess::prepare(source, &mut budget).unwrap();
        // when
        let parsed = parse(&document, &mut budget).unwrap();
        // then
        assert_eq!(parsed.wrapper, Wrapper::Json);
        let range = parsed.body.range;
        assert_eq!(&document.text[range.clone()], "\n{\"a\": \"@end\"}\n");
        assert_eq!(first_text(&document.text, range), 12);
    }

    #[test]
    fn should_refuse_a_diagram_without_text() {
        // given
        let mut budget = Budget::new(&RenderOptions::default());
        let document = crate::preprocess::prepare("@startuml\n\n@enduml", &mut budget).unwrap();
        // when
        let error = parse(&document, &mut budget).err().unwrap();
        // then
        assert!(error.to_string().contains("empty"), "{error}");
    }
}
