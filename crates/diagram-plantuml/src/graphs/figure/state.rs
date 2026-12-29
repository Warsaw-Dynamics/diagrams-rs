//! States: a title, and a description below a line.
//! Geometry follows PlantUML MIT EntityImageState. Copyright 2009-2024 Arnaud Roques.
use super::{Artist, Drawn, Figure};
use crate::{
    graphs::{
        block::{Bend, Block, arc, go, line, path, rect, rounded, to},
        look::{Dress, paint, trace},
        model::{Entity, Form},
        typeset::Manner,
        visibility::Portion,
    },
    scene::{Brush, Segment, Shape, Style as Painted},
    style::sheet::Style,
};

const MARGIN: f64 = 5.;

/// What a state around other states is drawn on.
pub(in crate::graphs) struct Paper {
    /// Of the header and the lines.
    pub style: Style,
    /// Behind the inner states.
    pub body: Option<Brush>,
    pub description: Option<Brush>,
}

impl Artist<'_, '_> {
    pub(super) fn draw_state(&mut self, entity: &Entity) -> Drawn<Figure> {
        let style = self.state_style(entity);
        let title = self.draw_state_title(entity)?;
        let is_bare = entity.body.is_empty() && entity.form != Form::Group;
        if is_bare && !self.visibility.shows(entity, Portion::Description, true) {
            let (width, height) = (
                (title.width + 2. * MARGIN).max(50.),
                (title.height + 2. * MARGIN).max(40.),
            );
            return Ok(Figure::boxed(frame_centred(title, (width, height), &style)));
        }
        let body = self.draw_description(entity)?;
        let width = (title.width.max(body.width) + 4. * MARGIN).max(50.);
        let head = title.height + 2. * MARGIN;
        let height = (head + body.height + 2. * MARGIN).max(50.);
        let left = (width - title.width) / 2.;
        let block = Block::space(width, height)
            .with([
                rounded(
                    (0., 0.),
                    (width, height),
                    (style.round_corner / 2., paint(&style)),
                ),
                line((0., head), (width, head), trace(&style)),
            ])
            .with(title.at(left, MARGIN))
            .with(body.at(MARGIN, head + MARGIN));
        Ok(Figure::boxed(block))
    }

    pub fn state_style(&self, entity: &Entity) -> Style {
        Dress::read(&entity.colors, &entity.outlines).wear(self.style(&["state"], entity))
    }

    pub fn state_paper(&self, entity: &Entity) -> Paper {
        let dress = Dress::read(&entity.colors, &entity.outlines);
        let fill =
            |part: &str| paint(&dress.clone().wear(self.style(&["state", part], entity))).fill;
        Paper {
            style: self.state_style(entity),
            body: fill("body"),
            description: fill("description"),
        }
    }

    fn draw_state_title(&mut self, entity: &Entity) -> Drawn<Block> {
        let dress = Dress::read(&entity.colors, &entity.outlines);
        let style = dress.wear(self.style(&["state", "name"], entity));
        // The lines of a name stand as the state says, not as the name does.
        let side = self.style(&["state"], entity).align;
        self.typesetter
            .set(&entity.title, &Manner::of(&style).aligned(side))
    }

    fn draw_description(&mut self, entity: &Entity) -> Drawn<Block> {
        if entity.body.is_empty() {
            return Ok(Block::default());
        }
        let style = self.style(&["state", "description"], entity);
        self.typesetter
            .set(&entity.body.join("\n"), &Manner::of(&style))
    }

    /// The width and height of the head of a state with states inside, in whole pixels.
    pub fn measure_state_head(&mut self, entity: &Entity) -> Drawn<(i64, i64)> {
        let title = self.draw_state_title(entity)?;
        if title.width <= 0. {
            return Ok((0, 0));
        }
        let body = self.draw_description(entity)?;
        let margin = if body.height > 0. { MARGIN } else { 0. };
        Ok((
            title.width.max(body.width) as i64,
            (title.height + body.height + margin) as i64,
        ))
    }

    /// The title and the description of a state with states inside.
    pub fn draw_state_head(&mut self, entity: &Entity) -> Drawn<(Block, Block)> {
        Ok((
            self.draw_state_title(entity)?,
            self.draw_description(entity)?,
        ))
    }
}

/// Where the parts of the head of a state with states inside are, from its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::graphs) struct Bands {
    title: f64,
    /// The line below the title.
    rule: f64,
    description: f64,
    /// The lower end of the head.
    pub below: f64,
}

impl Bands {
    /// Of a state whose inside has a layout of its own.
    pub fn around(title: &Block, description: &Block) -> Self {
        let rule = title.height + 2. * MARGIN;
        Self::with_rule((MARGIN, rule, rule), description)
    }

    /// Of a state in the same layout as its members, which gives the top of the title.
    pub fn in_layout(top: f64, title: &Block, description: &Block) -> Self {
        let rule = title.height + MARGIN;
        Self::with_rule((top, rule, rule + MARGIN / 2.), description)
    }

    fn with_rule((title, rule, top): (f64, f64, f64), description: &Block) -> Self {
        let space = if description.is_empty() { 0. } else { MARGIN };
        Self {
            title,
            rule,
            description: top,
            below: rule + description.height + space,
        }
    }
}

fn frame_centred(title: Block, size: (f64, f64), style: &Style) -> Block {
    let (left, top) = ((size.0 - title.width) / 2., (size.1 - title.height) / 2.);
    let frame = rounded((0., 0.), size, (style.round_corner / 2., paint(style)));
    Block::space(size.0, size.1)
        .with([frame])
        .with(title.at(left, top))
}

/// The frame of a state around its inner states, with its title and description.
pub(in crate::graphs) fn frame_state(
    (title, description): (Block, Block),
    (size, bands): ((f64, f64), Bands),
    paper: &Paper,
) -> Block {
    let (width, height) = size;
    let style = &paper.style;
    let radius = style.round_corner / 2.;
    let count = if description.is_empty() { 1 } else { 2 };
    let rules = [bands.rule, bands.below].into_iter().take(count);
    let rules = rules.map(|rule| line((0., rule), (width, rule), trace(style)));
    let left = (width - title.width) / 2.;
    Block::space(width, height)
        .with(fill_state((size, bands), paper))
        .with([rounded((0., 0.), size, (radius, trace(style)))])
        .with(rules)
        .with(title.at(left, bands.title))
        .with(description.at(MARGIN, bands.description))
}

/// The colours of the head, of the description and of the rest, as far as there are any.
fn fill_state(
    ((width, height), bands): ((f64, f64), Bands),
    paper: &Paper,
) -> impl Iterator<Item = Shape> {
    let radius = paper.style.round_corner / 2.;
    let (rule, below) = (bands.rule, bands.below);
    let bend = |from, end| arc(from, end, (radius, Bend::Clockwise));
    let filled = |fill: &Option<Brush>| fill.clone().filter(is_visible).map(Painted::filled);
    let top = filled(&paint(&paper.style).fill).map(|head| match radius == 0. {
        true => rect(0., 0., (width, rule), head),
        false => path(
            vec![
                go(radius, 0.),
                to(width - radius, 0.),
                bend((width - radius, 0.), (width, radius)),
                to(width, rule),
                to(0., rule),
                to(0., radius),
                bend((0., radius), (radius, 0.)),
                Segment::Close,
            ],
            head,
        ),
    });
    let centre = paper
        .description
        .clone()
        .filter(is_visible)
        .filter(|_| below > rule)
        .map(Painted::inked);
    let centre = centre.map(|centre| rect(0., rule, (width, below - rule), centre));
    let bottom = filled(&paper.body).map(|body| match radius == 0. {
        true => rect(0., below, (width, height - below), body),
        false => path(
            vec![
                go(0., below),
                to(width, below),
                to(width, height - radius),
                bend((width, height - radius), (width - radius, height)),
                to(radius, height),
                bend((radius, height), (0., height - radius)),
                Segment::Close,
            ],
            body,
        ),
    });
    [top, centre, bottom].into_iter().flatten()
}

fn is_visible(brush: &Brush) -> bool {
    !matches!(brush, Brush::Solid(color) if color.alpha == 0)
}
