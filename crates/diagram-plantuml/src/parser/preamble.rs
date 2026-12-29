//! Hands over the styles and titles the preprocessor took out of a diagram.
//! Based on PlantUML MIT CommandTitle, CommandLegend, CommandHeader and others. Copyright 2009-2024 Arnaud Roques.
use super::document::ParsedDocument;
use crate::{RenderError, budget::Budget, style::Preamble};

/// The preamble and the start of the diagram's own text.
pub(crate) fn parse(
    prepared: &mut ParsedDocument<'_>,
    budget: &mut Budget,
) -> Result<(Preamble, usize), RenderError> {
    budget.checkpoint()?;
    let body = &prepared.body;
    Ok((body.document.preamble.clone(), body.range.start))
}
