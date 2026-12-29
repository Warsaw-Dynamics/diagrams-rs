use super::BodySource;
use crate::{
    RenderError,
    budget::Budget,
    origin::{Document, Place},
    style::Preamble,
};

pub(crate) fn parse<T>(
    source: &str,
    budget: &mut Budget,
    parse: impl FnOnce(BodySource<'_>, &mut Budget) -> Result<T, RenderError>,
) -> Result<T, RenderError> {
    styled(source, budget, parse).map(|(_, model)| model)
}

pub(crate) fn body<T>(
    input: (&str, &str),
    budget: &mut Budget,
    parse: impl FnOnce(BodySource<'_>, &mut Budget) -> Result<T, RenderError>,
) -> Result<T, RenderError> {
    let (body, wrapper) = input;
    self::parse(
        &format!("@start{wrapper}\n{body}\n@end{wrapper}"),
        budget,
        parse,
    )
}

pub(crate) fn styled<T>(
    source: &str,
    budget: &mut Budget,
    parse: impl FnOnce(BodySource<'_>, &mut Budget) -> Result<T, RenderError>,
) -> Result<(Preamble, T), RenderError> {
    let document = crate::preprocess::prepare(source, budget)?;
    let mut prepared = super::document::parse(&document, budget)?;
    let (preamble, _) = super::preamble::parse(&mut prepared, budget)?;
    parse(prepared.body, budget).map(|model| (preamble, model))
}

pub(crate) fn document(source: &str, budget: &mut Budget) -> Result<Document, RenderError> {
    budget.text(source.len())?;
    let place = |line| Place {
        line,
        ..Place::default()
    };
    Ok(Document {
        text: source.to_owned(),
        places: (1..=source.lines().count()).map(place).collect(),
        ..Document::default()
    })
}
