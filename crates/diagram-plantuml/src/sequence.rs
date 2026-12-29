//! Sequence diagrams: columns for the participants, rows for the events, and the picture of both.
//! Translated from PlantUML MIT sequencediagram/teoz/{SequenceDiagramFileMakerTeoz,PlayingSpace,PlayingSpaceWithParticipants}.
//! Copyright 2009-2024 Arnaud Roques.
mod arrow;
mod bars;
mod gauge;
mod groups;
mod heads;
mod lives;
mod loops;
pub(super) mod model;
mod parts;
mod picture;
mod real;
mod sections;
mod spaces;
mod studio;
mod tiles;

use super::{
    kit::skin::Skin,
    klimt::Drawing,
    sketch::{Element, Frame, Scene},
    text::Context,
};
use crate::RenderError;
use gauge::Gauge;
use heads::{Head, Position};
use lives::History;
use model::{EventKind, Note, Place, Sequence};
use parts::BoxPart;
use picture::{Painter, Sketch};
use real::Real;
use spaces::{Dolls, Stage};
use std::collections::HashSet;
use studio::{Studio, at, is_strict};
use tiles::{Maker, Tile};

/// Above the first row.
const START: f64 = 8.;
/// Around the whole diagram.
const MARGIN: f64 = 5.;

pub(super) fn layout(
    model: &Sequence,
    skin: Skin,
    context: &mut Context<'_>,
) -> Result<Scene, RenderError> {
    let shown = list_shown(model, context);
    let has_feet = !(model.hidden.footbox
        || context.hides("footbox")
        || is_strict(context)
        || hides_footbox(context));
    let mut studio = Studio::new(context, skin);
    let history = History::new(&model.events);
    let heads: Vec<_> = shown
        .iter()
        .map(|index| {
            let participant = &model.participants[*index];
            studio.turn_to(participant.line);
            Ok((*index, Head::set(&mut studio, participant)?))
        })
        .collect::<Result<_, RenderError>>()?;
    studio.turn_to(usize::MAX);
    studio
        .context
        .budget
        .charge(model.events.len().saturating_mul(heads.len()))?;
    let mut stage = Stage::new(history, heads, model.participants.len());
    stage.has_loose_messages = studio
        .context
        .pragma("sequencemessagespan")
        .is_some_and(|value| value.eq_ignore_ascii_case("true"));
    let dolls = make_dolls(model, &stage, &mut studio)?;
    dolls.separate(&mut stage, read_size(&studio, "boxpadding"));
    let body = Body::make((&mut stage, &dolls), &mut studio)?;
    body.draw((stage, &dolls, model), (&mut studio, has_feet))
}

fn hides_footbox(context: &Context<'_>) -> bool {
    context
        .parameter("footbox")
        .is_some_and(|value| value.eq_ignore_ascii_case("hide"))
}

fn read_size(studio: &Studio<'_, '_>, name: &str) -> f64 {
    let size = studio
        .context
        .parameter(name)
        .and_then(|size| size.parse::<f64>().ok());
    size.unwrap_or(0.).clamp(0., 1000.)
}

fn make_dolls(
    model: &Sequence,
    stage: &Stage<'_>,
    studio: &mut Studio<'_, '_>,
) -> Result<Dolls, RenderError> {
    let mut dolls = Dolls::default();
    for (place, space) in stage.spaces.iter().enumerate() {
        let parent = |group: &usize| model.boxes[*group].parent;
        let mut around: Vec<_> =
            std::iter::successors(model.participants[space.participant].group, parent).collect();
        around.reverse();
        studio.context.budget.charge(around.len())?;
        let parts = around
            .into_iter()
            .map(|group| Ok((group, BoxPart::set(studio, &model.boxes[group])?)));
        dolls.add(place, parts.collect::<Result<_, RenderError>>()?);
    }
    Ok(dolls)
}

/// The rows of a diagram at their places.
struct Body {
    tiles: Vec<Tile>,
    left: Real,
    right: Real,
}

impl Body {
    fn make(
        (stage, dolls): (&mut Stage<'_>, &Dolls),
        studio: &mut Studio<'_, '_>,
    ) -> Result<Self, RenderError> {
        let origin = stage.y.origin();
        let top = stage.y.shifted(origin, START);
        let start = Gauge::of_height(&mut stage.y, top, 0.);
        let reaches = dolls.reaches(stage);
        let tiles = Maker {
            stage,
            studio,
            next: 0,
            depth: 0,
        }
        .make_all(start)?;
        studio.turn_to(usize::MAX);
        let (mut left, mut right) = (vec![stage.origin], vec![stage.origin]);
        for (start, end) in reaches {
            left.push(start);
            right.push(end);
        }
        for tile in &tiles {
            let reach = tile.reach(stage);
            left.push(reach.0);
            right.push(reach.1);
        }
        for space in 0..stage.spaces.len() {
            right.push(stage.spaces[space].right);
            right.push(stage.active_edge(space));
        }
        let (left, right) = (stage.x.least(left), stage.x.most(right));
        stage.separate_columns();
        separate(&tiles, stage, studio)?;
        stage.x.settle(studio.context.budget)?;
        stage.y.settle(studio.context.budget)?;
        Ok(Self { tiles, left, right })
    }

    fn draw(
        &self,
        (mut stage, dolls, model): (Stage<'_>, &Dolls, &Sequence),
        (studio, has_feet): (&mut Studio<'_, '_>, bool),
    ) -> Result<Scene, RenderError> {
        // The original goes over all rows three times before it draws the lifelines.
        for _ in 0..3 {
            self.tiles.iter().for_each(|tile| tile.resolve(&mut stage));
            studio.context.budget.charge(stage.history.take_work())?;
        }
        let borders = (stage.x.value(self.left), stage.x.value(self.right));
        let last = self
            .tiles
            .last()
            .map_or(START, |tile| stage.y.value(tile.gauge.max));
        let mut painter = Painter::new(&mut stage, studio);
        painter.borders = borders;
        painter.draw(&self.tiles, None);
        painter.draw_spans((&self.tiles, &model.spans), studio)?;
        let height = painter.height().max(last) + 10.;
        let picture = Picture::of(painter);
        let page = Page {
            model,
            height,
            has_feet,
            borders,
        };
        page.assemble((stage, dolls, picture), studio)
    }
}

fn separate(
    tiles: &[Tile],
    stage: &mut Stage<'_>,
    studio: &mut Studio<'_, '_>,
) -> Result<(), RenderError> {
    for tile in tiles {
        tile.separate(stage);
    }
    let mut row: Vec<&Tile> = Vec::new();
    for tile in tiles {
        if tile.is_parallel {
            studio.context.budget.charge(row.len())?;
            row.iter()
                .for_each(|other| tiles::keep_apart((other, tile), stage));
        } else {
            row.clear();
        }
        row.push(tile);
    }
    studio.context.budget.charge(stage.history.take_work())
}

/// What the rows look like.
struct Picture {
    backgrounds: Vec<Sketch>,
    foreground: Vec<Sketch>,
    heads: Vec<(usize, Drawing)>,
    delays: Vec<(f64, f64)>,
}

impl Picture {
    fn of(painter: Painter<'_, '_>) -> Self {
        let Painter {
            backgrounds,
            foreground,
            heads,
            delays,
            ..
        } = painter;
        Self {
            backgrounds,
            foreground,
            heads,
            delays,
        }
    }
}

/// The body with the heads and feet of its lifelines.
struct Page<'m> {
    model: &'m Sequence,
    /// Of the rows alone.
    height: f64,
    has_feet: bool,
    borders: (f64, f64),
}

impl Page<'_> {
    fn assemble(
        &self,
        (mut stage, dolls, picture): (Stage<'_>, &Dolls, Picture),
        studio: &mut Studio<'_, '_>,
    ) -> Result<Scene, RenderError> {
        let head_height = stage
            .spaces
            .iter()
            .map(|space| space.head.height)
            .fold(0., f64::max);
        let rows = if self.has_feet { 2. } else { 1. };
        let height = self.height + rows * head_height;
        let above = dolls.title_room();
        let below = if above == 0. { 0. } else { 10. };
        let left = MARGIN - self.borders.0;
        let mut scene = Scene::new();
        let boxes = dolls.draw(&mut stage, height + above + below / 2.);
        let boxes = boxes
            .into_iter()
            .map(|(group, drawing)| (self.name_box(group), drawing))
            .collect();
        self.push(&mut scene, (boxes, at(left, MARGIN)), studio)?;
        let body = at(left, MARGIN + above + head_height);
        self.push(&mut scene, (picture.backgrounds, body), studio)?;
        let (lines, ends) = self.draw_lives(&stage, &picture.delays, studio)?;
        self.push(&mut scene, (lines, body), studio)?;
        let heads = self.draw_heads(&stage, picture.heads);
        self.push(&mut scene, (heads, body), studio)?;
        self.push(&mut scene, (picture.foreground, body), studio)?;
        self.push(&mut scene, (ends, body), studio)?;
        let size = (
            self.borders.1 - self.borders.0 + 2. * MARGIN,
            height + above + below + 2. * MARGIN,
        );
        scene.frame = Some(Frame::new(size.0, size.1, MARGIN));
        scene.warnings = self.model.warnings.clone();
        Ok(scene)
    }

    fn push(
        &self,
        scene: &mut Scene,
        (sketches, place): (Vec<Sketch>, super::sketch::Point),
        studio: &mut Studio<'_, '_>,
    ) -> Result<(), RenderError> {
        for (mut element, drawing) in sketches
            .into_iter()
            .filter(|(_, drawing)| !drawing.shapes.is_empty())
        {
            let mut moved = Drawing::default();
            moved.add(drawing, place);
            element.shapes = moved.shapes;
            scene.push(element, studio.context.budget)?;
        }
        Ok(())
    }

    fn name_box(&self, group: usize) -> Element {
        let mut element = Element::new(format!("box-{group}"), "sequence-box");
        element.name = self.model.boxes[group].title.clone();
        element
    }

    /// The lifelines with their activations, and the crosses at their ends.
    fn draw_lives(
        &self,
        stage: &Stage<'_>,
        delays: &[(f64, f64)],
        studio: &mut Studio<'_, '_>,
    ) -> Result<(Vec<Sketch>, Vec<Sketch>), RenderError> {
        let (mut lines, mut ends) = (Vec::new(), Vec::new());
        let mut bars = 0;
        for space in &stage.spaces {
            let marks = &self.model.participants[space.participant].stereotype.names;
            let life = bars::draw_life((studio, marks), (stage, space), (delays, self.height));
            studio
                .context
                .budget
                .charge(stage.history.take_work() + delays.len())?;
            let x = stage.x.value(space.center);
            let sketch = |id: String, kind: &'static str, drawing: Drawing| {
                let mut moved = Drawing::default();
                moved.add(drawing, at(x, 0.));
                let mut element = Element::new(id, kind);
                element.owner = format!("p{}", space.participant);
                (element, moved)
            };
            lines.push(sketch(
                format!("lane-{}", space.participant),
                "lifeline",
                life.line,
            ));
            for bar in life.bars.into_iter().filter(|bar| !bar.shapes.is_empty()) {
                lines.push(sketch(format!("activation-{bars}"), "activation", bar));
                bars += 1;
            }
            for (index, end) in life.ends.into_iter().enumerate() {
                let id = format!("destroy-p{}-{index}", space.participant);
                ends.push(sketch(id, "destroy", end));
            }
        }
        Ok((lines, ends))
    }

    /// The participants with both of their drawings; places are relative to the first row.
    fn draw_heads(&self, stage: &Stage<'_>, created: Vec<(usize, Drawing)>) -> Vec<Sketch> {
        let mut created = created;
        let draw = |space: &spaces::Space| {
            let participant = &self.model.participants[space.participant];
            let mut element =
                Element::new(format!("p{}", space.participant), participant.kind.name());
            element.name = participant.code.clone();
            element.link = participant.link.clone();
            let x = stage.x.value(space.left);
            let mut drawing = Drawing::default();
            if !space.is_created {
                drawing.add(
                    space.head.drawing(Position::Top).clone(),
                    at(x, -space.head.height),
                );
            }
            for (_, head) in
                created.extract_if(.., |(participant, _)| *participant == space.participant)
            {
                drawing.add(head, at(0., 0.));
            }
            if self.has_feet {
                drawing.add(
                    space.head.drawing(Position::Bottom).clone(),
                    at(x, self.height),
                );
            }
            (element, drawing)
        };
        stage.spaces.iter().map(draw).collect()
    }
}

/// The participants to draw, from left to right.
fn list_shown(model: &Sequence, context: &Context<'_>) -> Vec<usize> {
    if model.hidden.unlinked || context.hides("unlinked") {
        let linked = list_linked(model);
        return model
            .order
            .iter()
            .copied()
            .filter(|participant| linked.contains(participant))
            .collect();
    }
    model.order.clone()
}

fn list_linked(model: &Sequence) -> HashSet<usize> {
    let mut linked = HashSet::new();
    for event in &model.events {
        match &event.kind {
            EventKind::Message(message) => {
                linked.extend(
                    [message.from, message.to]
                        .iter()
                        .filter_map(|end| end.participant()),
                );
            }
            EventKind::Note(note) => linked.extend(list_noted(note)),
            EventKind::Notes(notes) => linked.extend(notes.iter().flat_map(list_noted)),
            EventKind::Reference(reference) => linked.extend(reference.over.iter().copied()),
            _ => {}
        }
    }
    linked
}

fn list_noted(note: &Note) -> Vec<usize> {
    match note.place {
        Place::LeftOf(participant) | Place::RightOf(participant) | Place::Over(participant) => {
            vec![participant]
        }
        Place::OverSeveral(first, last) => vec![first, last],
        Place::Across | Place::Beside(_) => Vec::new(),
    }
}
