//! From a source file to one diagram, ready for the family parsers: chosen, expanded, its styles taken out.
//! Based on PlantUML MIT EaterAffectationDefine and others. Copyright 2009-2024 Arnaud Roques.
use super::{
    blocks::{self, Block},
    budget::{Budget, bound, invalid, unsupported},
    directives::{self, Includes, Reading},
    origin::{Document, Line, Place},
    tim,
};
use crate::RenderError;

/// How many times larger than the source limit macros may make a diagram.
pub(super) const LARGEST_GROWTH: usize = 4;

/// Reads the diagram the options choose. A source without `@start` is one UML diagram.
pub(super) fn prepare(source: &str, budget: &mut Budget) -> Result<Document, RenderError> {
    bound("source bytes", source.len(), budget.limits.source_bytes)?;
    budget.checkpoint()?;
    let block = choose(source, budget.diagram())?;
    let Some(wrapper) = blocks::find_wrapper(&block.kind) else {
        let feature = format!("@start{}", block.kind);
        return Err(unsupported(block.start.line, &feature));
    };
    let expanded = tim::run(block.lines, budget)?;
    let reading = Reading {
        wrapper,
        files: &expanded.files,
        scheme: budget.color_scheme(),
        includes: if expanded.diagnostics.is_empty() {
            Includes::Complete
        } else {
            Includes::Partial
        },
        budget,
    };
    let extracted = directives::extract(expanded.lines, reading)?;
    let mut preamble = extracted.preamble;
    preamble.diagnostics.splice(0..0, expanded.diagnostics);
    let kind = blocks::canonical_kind(wrapper);
    let first = Line {
        text: format!("@start{kind}"),
        place: block.start,
    };
    let last = Line {
        text: format!("@end{kind}"),
        place: block.end,
    };
    let lines: Vec<_> = [first]
        .into_iter()
        .chain(extracted.body)
        .chain([last])
        .collect();
    let size = lines.iter().map(|line| line.text.len() + 1).sum();
    let largest = budget.limits.source_bytes.saturating_mul(LARGEST_GROWTH);
    bound("preprocessed diagram bytes", size, largest)?;
    budget.text(size)?;
    Ok(Document {
        options: block.options,
        text: lines
            .iter()
            .flat_map(|line| [line.text.as_str(), "\n"])
            .collect(),
        places: lines.iter().map(|line| line.place).collect(),
        files: expanded.files,
        preamble,
    })
}

fn choose(source: &str, index: usize) -> Result<Block, RenderError> {
    let source = blocks::split(source, 0);
    let count = source.blocks.len();
    if let Some(block) = source.blocks.into_iter().nth(index) {
        return Ok(block);
    }
    let lines = source.outside;
    let has_text = lines.iter().any(|line| !line.text.trim().is_empty());
    if count > 0 || index > 0 || !has_text {
        return Err(invalid(
            1,
            format!("there is no diagram {index}; the source holds {count}"),
        ));
    }
    let place = |line: Option<&Line>| line.map_or(Place::default(), |line| line.place);
    Ok(Block {
        kind: "uml".into(),
        name: None,
        options: String::new(),
        start: place(lines.first()),
        end: place(lines.last()),
        lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RenderOptions;

    fn prepare_with(source: &str, options: &RenderOptions) -> Result<Document, RenderError> {
        prepare(source, &mut Budget::new(options))
    }

    #[test]
    fn should_give_the_parsers_one_clean_diagram_with_origins() {
        // given
        let source = "intro\n@startuml name\n!$who = \"Bob\"\ntitle Hi\nA -> $who\nB -> C";
        // when
        let document = prepare_with(source, &RenderOptions::default()).unwrap();
        // then
        assert_eq!(document.text, "@startuml\nA -> Bob\nB -> C\n@enduml\n");
        let lines: Vec<_> = document
            .places
            .iter()
            .map(|place| (place.line, place.changed))
            .collect();
        assert_eq!(lines, [(2, false), (5, true), (6, false), (6, false)]);
        assert_eq!(document.preamble.regions[0].text, "Hi");
    }

    #[test]
    fn should_choose_a_diagram_by_its_index() {
        // given
        let source = "@startuml\nA\n@enduml\n@startjson\n{}\n@endjson";
        // when
        let texts = [0, 1].map(|diagram| {
            let options = RenderOptions {
                diagram,
                ..RenderOptions::default()
            };
            prepare_with(source, &options).unwrap().text
        });
        let missing = prepare_with(
            source,
            &RenderOptions {
                diagram: 2,
                ..RenderOptions::default()
            },
        );
        // then
        assert!(texts[0].starts_with("@startuml") && texts[1].starts_with("@startjson"));
        assert!(missing.err().unwrap().to_string().contains("no diagram 2"));
    }

    #[test]
    fn should_accept_a_source_without_wrappers_and_refuse_an_empty_one() {
        // given
        let options = RenderOptions::default();
        // when
        let bare = prepare_with("A -> B\n", &options);
        let empty = prepare_with(" \n\n", &options);
        // then
        assert_eq!(bare.unwrap().text, "@startuml\nA -> B\n@enduml\n");
        assert!(matches!(empty, Err(RenderError::InvalidSource(_))));
    }
}
