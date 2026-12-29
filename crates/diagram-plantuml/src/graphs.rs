//! Class, object, component, deployment, use case and state diagrams.
//! Behaviour follows PlantUML MIT 1.2026.9 (classdiagram, objectdiagram, descdiagram, statediagram, cucadiagram,
//! decoration, svek for looks). Copyright 2009-2024 Arnaud Roques.
mod arrange;
mod arrow;
pub(super) mod block;
mod body;
mod build;
mod claim;
mod cloud;
mod compose;
mod extent;
mod figure;
mod groups;
mod heads;
mod hyperlink;
mod legacy;
mod letter;
mod lexer;
mod links;
mod look;
mod members;
mod model;
mod names;
mod nudge;
mod picture;
pub(super) mod reader;
mod roles;
pub(super) mod route;
mod rules;
mod scopes;
pub(super) mod sprites;
pub(super) mod svek;
pub(super) mod symbols;
pub(super) mod syntax;
pub(super) mod token;
mod typeset;
mod visibility;

pub(super) use claim::{Hint, read_kind};
pub(super) use figure::enclose_text;
pub(super) use legacy::LegacyBuilder;
pub(super) use look::Look;
pub(super) use picture::{Settled, settle_scene};
pub(super) use reader::{Problem, SourceLine};
pub(super) use syntax::Side;
pub(super) use visibility::Command;

use super::{
    budget::{Budget, invalid},
    text::Context,
};
use crate::RenderError;
use compose::compose;
use figure::Artist;
use model::{Diagram, Family, Kind};
use reader::Item;
use syntax::{Keyword, Statement};
use typeset::Typesetter;
use visibility::Visibility;

/// A diagram as read, before it is drawn.
#[derive(Debug)]
pub(super) struct Model {
    diagram: Diagram,
    visibility: Visibility,
    pub family: &'static str,
    /// The lines that were left out.
    pub problems: Vec<Problem>,
}

/// Whether `a.b.c` is three packages or one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Packing {
    #[default]
    Nested,
    Joined,
}

/// Where the texts of transitions stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Labels {
    #[default]
    BesideLines,
    /// In elements of their own between the states.
    AsNodes,
}

/// What a document says about a diagram outside its lines.
#[derive(Clone, Debug, Default)]
pub(super) struct Rules {
    /// The `hide` and `remove` commands.
    pub commands: Vec<Command>,
    pub packing: Packing,
    pub labels: Labels,
}

/// Reads a diagram.
pub(super) fn parse(
    lines: &[SourceLine<'_>],
    rules: &Rules,
    budget: &mut Budget,
) -> Result<Model, RenderError> {
    let script = reader::read(lines, budget)?;
    let (diagram, lost) = build::build((&script, rules.labels), budget)?;
    let problems: Vec<_> = script.problems.into_iter().chain(lost).collect();
    refuse_nonsense(&diagram, &problems)?;
    let own = script.items.iter().filter_map(read_command);
    let commands: Vec<_> = rules.commands.iter().cloned().chain(own).collect();
    let (visibility, unknown) = Visibility::read(&commands);
    let diagram = match rules.packing {
        Packing::Nested => diagram,
        Packing::Joined => build::pack_groups(diagram),
    };
    let unknown = unknown
        .into_iter()
        .map(|message| Problem { line: 0, message });
    Ok(Model {
        family: name_family(&diagram),
        diagram: visibility.apply(diagram, budget)?,
        visibility,
        problems: problems.into_iter().chain(unknown).collect(),
    })
}

fn read_command(item: &Item<'_>) -> Option<Command> {
    match &item.statement {
        Statement::Visibility(verb, words) => Some(Command {
            verb: *verb,
            words: words.iter().map(ToString::to_string).collect(),
        }),
        _ => None,
    }
}

/// A picture of the few lines that happen to make sense would mislead.
fn refuse_nonsense(diagram: &Diagram, problems: &[Problem]) -> Result<(), RenderError> {
    let Some(first) = problems.first() else {
        return Ok(());
    };
    let understood = diagram.entities.len() + diagram.links.len();
    if problems.len() <= understood {
        return Ok(());
    }
    let count = problems.len();
    Err(invalid(
        first.line,
        format!(
            "most of the diagram makes no sense: {count} lines; the first: {}",
            first.message
        ),
    ))
}

fn name_family(diagram: &Diagram) -> &'static str {
    let has = |kinds: &[Kind]| {
        diagram
            .entities
            .iter()
            .any(|entity| kinds.contains(&entity.kind))
    };
    let has_class = diagram
        .entities
        .iter()
        .any(|entity| matches!(entity.kind, Kind::Class(_)));
    match diagram.family {
        Family::State => "state",
        Family::Activity => "activity",
        Family::Class if !has_class && has(&[Kind::Object, Kind::Map, Kind::Json]) => "object",
        Family::Class => "class",
        Family::Description
            if has(&[Kind::Symbol(Keyword::Usecase), Kind::Symbol(Keyword::Actor)]) =>
        {
            "usecase"
        }
        Family::Description if has(&[Kind::Symbol(Keyword::Component)]) => "component",
        Family::Description => "deployment",
    }
}

/// Lays out and draws a diagram.
pub(super) fn draw(
    model: &Model,
    look: &Look,
    context: &mut Context<'_>,
) -> Result<Settled, RenderError> {
    let mut artist = Artist {
        typesetter: Typesetter { context, look },
        visibility: &model.visibility,
        family: model.diagram.family,
        flow: model.diagram.flow,
    };
    let picture = compose(&model.diagram, &mut artist)?;
    picture.into_scene(context.budget)
}
