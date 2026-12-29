//! Frames around the members of packages, containers and states.
//! Follows PlantUML MIT ClusterDecoration, InnerStateAutonom and ConcurrentStates. Copyright 2009-2024 Arnaud Roques.
use super::{
    block::{Block, line},
    figure::{Artist, Bands, Figure, frame_state, symbol_names},
    look::{Dress, trace},
    model::{Entity, Family, Kind},
    picture::Picture,
    symbols::{self, Variant},
    syntax::{Keyword, Stacking},
    typeset::Manner,
};
use crate::{
    RenderError,
    scene::{Point, Rect, Shape},
    style::{setting::Alignment, sheet::Style},
};

/// Around the inside of a state.
const STATE_MARGIN: f64 = 5.;

/// A container's head, before its size is known.
#[derive(Clone, Debug, Default)]
pub(super) struct Head {
    pub block: Block,
    /// Stereotypes below the tab that holds the title, or the description of a state.
    pub below: Block,
    /// Where the title of a state starts, from the top.
    pub title_top: f64,
    /// The width and height of the title in whole pixels, as the layout gets it.
    pub room: (i64, i64),
    pub sides: Sides,
}

/// Where the texts at the top of a rectangle stand.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sides {
    pub title: Alignment,
    pub stereotypes: Alignment,
}

impl Default for Sides {
    fn default() -> Self {
        Self {
            title: Alignment::Center,
            stereotypes: Alignment::Center,
        }
    }
}

impl Artist<'_, '_> {
    /// The title of a container that is drawn around its members.
    pub fn draw_group_head(&mut self, entity: &Entity) -> Result<Head, RenderError> {
        match entity.kind {
            Kind::Together => Ok(Head::default()),
            Kind::Symbol(symbol) => self.draw_symbol_head(entity, symbol),
            _ => {
                let (block, below) = self.draw_state_head(entity)?;
                Ok(Head {
                    room: self.measure_state_head(entity)?,
                    block,
                    below,
                    ..Head::default()
                })
            }
        }
    }

    fn draw_symbol_head(&mut self, entity: &Entity, symbol: Keyword) -> Result<Head, RenderError> {
        let outline = self.outline_of(symbol);
        let stereotypes = self.draw_group_stereotypes(entity, symbol)?;
        let title = self.draw_group_title(entity, symbol)?;
        let width = title.width.max(stereotypes.width);
        let minimum = self
            .group_style(entity, symbol)
            .minimum_width
            .unwrap_or(0.)
            .ceil() as i64;
        let extra = symbols::title_room(symbol);
        let room = match width > 0. {
            true => (
                (width as i64 + extra.0).max(minimum),
                (title.height + stereotypes.height) as i64 + extra.1,
            ),
            false => (minimum, 0),
        };
        if symbols::has_tab(outline) {
            return Ok(Head {
                block: title,
                below: stereotypes,
                room,
                ..Head::default()
            });
        }
        if outline == Keyword::Rectangle {
            let sides = self.find_sides(entity, symbol);
            return Ok(Head {
                block: title,
                below: stereotypes,
                room,
                sides,
                ..Head::default()
            });
        }
        let block = Block::stack(vec![stereotypes, title], Alignment::Center);
        Ok(Head {
            block,
            room,
            ..Head::default()
        })
    }

    fn group_title_style(&self, entity: &Entity, symbol: Keyword) -> Style {
        let names = [
            &[self.diagram_name(), "composite"],
            symbol_names(symbol),
            &["title"],
        ]
        .concat();
        self.typesetter
            .look
            .style(&names, &entity.style_stereotypes())
    }

    /// Where the title and the stereotypes of a rectangle stand.
    fn find_sides(&self, entity: &Entity, symbol: Keyword) -> Sides {
        let is_right = |side: &str| side.eq_ignore_ascii_case("right");
        let stereotypes = self
            .typesetter
            .look
            .parameter("stereotypealignment")
            .is_some_and(is_right);
        Sides {
            title: self.group_title_style(entity, symbol).align,
            stereotypes: if stereotypes {
                Alignment::Right
            } else {
                Alignment::Center
            },
        }
    }

    fn draw_group_title(&mut self, entity: &Entity, symbol: Keyword) -> Result<Block, RenderError> {
        let dress = Dress::read(&entity.colors, &entity.outlines);
        let style = dress.wear(self.group_title_style(entity, symbol));
        let manner = Manner {
            width: None,
            ..Manner::of(&style).aligned(Alignment::Center)
        };
        if entity.title.is_empty() {
            return Ok(Block::default());
        }
        self.typesetter.set(&entity.title, &manner)
    }

    /// The shape of a container after `skinparam packageStyle`.
    fn outline_of(&self, symbol: Keyword) -> Keyword {
        let chosen = self
            .typesetter
            .look
            .parameter("packagestyle")
            .map(str::to_ascii_lowercase);
        match (symbol, chosen.as_deref()) {
            (Keyword::Component, _) if self.variant(symbol) == Variant::Plain => Keyword::Rectangle,
            (Keyword::Package | Keyword::Namespace, Some("rect" | "rectangle")) => {
                Keyword::Rectangle
            }
            (Keyword::Package | Keyword::Namespace, Some(chosen)) => {
                Keyword::find(chosen).unwrap_or(symbol)
            }
            _ => symbol,
        }
    }

    pub fn group_style(&self, entity: &Entity, symbol: Keyword) -> Style {
        // Only a class diagram keeps the name when `skinparam packageStyle` changes the outline.
        let symbol = match self.family {
            Family::Description => self.outline_of(symbol),
            _ => symbol,
        };
        let names = [&[self.diagram_name(), "group"], symbol_names(symbol)].concat();
        let style = self
            .typesetter
            .look
            .style(&names, &entity.style_stereotypes());
        let style = Dress::read(&entity.colors, &entity.outlines).wear(style);
        match self.is_strict() {
            true => Style {
                round_corner: 0.,
                ..style
            },
            false => style,
        }
    }

    /// The tab of a container that is drawn as a folder of this `width`.
    pub fn find_tab(&self, entity: &Entity, head: &Head, width: f64) -> Option<symbols::Tab> {
        match entity.kind {
            Kind::Symbol(symbol) => symbols::find_tab(self.outline_of(symbol), &head.block, width),
            _ => None,
        }
    }

    /// The outline of a frame, where PlantUML leaves its title out of what it counts as drawn.
    pub fn count_group(&self, entity: &Entity, head: &Head, frame: Rect) -> Option<Rect> {
        const FREE: f64 = 25.;
        let Kind::Symbol(symbol) = entity.kind else {
            return None;
        };
        let is_apart =
            self.outline_of(symbol) == Keyword::Frame && frame.width - head.block.width >= FREE;
        is_apart.then(|| frame.translated(Point::new(-1., -1.)))
    }

    pub fn draw_group(&self, entity: &Entity, head: Head, size: (f64, f64)) -> Vec<Shape> {
        match entity.kind {
            Kind::Together => Vec::new(),
            Kind::Symbol(symbol) => {
                let style = self.group_style(entity, symbol);
                symbols::draw_group(
                    self.outline_of(symbol),
                    (head.block, head.below, head.sides),
                    (size, &style),
                )
            }
            _ => {
                let bands = Bands::in_layout(head.title_top, &head.block, &head.below);
                let paper = self.state_paper(entity);
                frame_state((head.block, head.below), (size, bands), &paper).shapes
            }
        }
    }

    /// A container without members: only packages of class diagrams keep their look.
    pub fn draw_empty_group(&mut self, entity: &Entity) -> Result<Figure, RenderError> {
        let symbol = match entity.kind {
            Kind::Symbol(symbol @ (Keyword::Package | Keyword::Namespace))
                if self.family == Family::Class && !entity.is_shaped =>
            {
                symbol
            }
            _ => return self.draw(entity),
        };
        const MARGIN: f64 = 10.;
        let head = self.draw_symbol_head(entity, symbol)?;
        let width = head.block.width.max(head.below.width) + 2. * MARGIN;
        let height =
            (head.block.height + head.below.height).max(2. * head.block.height) + 2. * MARGIN;
        let plain = self.typesetter.look.style(
            &[self.diagram_name(), "package"],
            &entity.style_stereotypes(),
        );
        let style = Dress::read(&entity.colors, &entity.outlines).wear(plain);
        let shapes = symbols::draw_group(
            self.outline_of(symbol),
            (head.block, head.below, head.sides),
            ((width, height), &style),
        );
        Ok(Figure::boxed(Block::space(width, height).with(shapes)))
    }

    /// A state around the drawings of its regions; the second value is where each of them goes.
    pub fn draw_composite(
        &mut self,
        entity: &Entity,
        regions: &[Picture],
    ) -> Result<(Figure, Vec<(f64, f64)>), RenderError> {
        let paper = self.state_paper(entity);
        let (title, description) = self.draw_state_head(entity)?;
        let bands = Bands::around(&title, &description);
        let inside = stack_regions(regions, &entity.regions);
        let widest = inside.width.max(title.width).max(description.width);
        let space = if description.is_empty() {
            0.
        } else {
            STATE_MARGIN
        };
        let corner = (STATE_MARGIN, bands.below + STATE_MARGIN);
        let size = (
            widest + 4. * STATE_MARGIN + space,
            corner.1 + inside.height + STATE_MARGIN,
        );
        let dashed = Style {
            line_thickness: 1.5,
            line_style: [8., 10.].into(),
            ..paper.style.clone()
        };
        let place = |(x, y): (f64, f64)| (x + corner.0, y + corner.1);
        let rules = inside.rules.iter();
        let rules = rules.map(|(from, to)| line(place(*from), place(*to), trace(&dashed)));
        let frame = frame_state((title, description), (size, bands), &paper).with(rules);
        Ok((
            Figure::boxed(frame),
            inside.places.iter().copied().map(place).collect(),
        ))
    }
}

struct Stacked {
    width: f64,
    height: f64,
    places: Vec<(f64, f64)>,
    rules: Vec<((f64, f64), (f64, f64))>,
}

/// Puts regions below or beside each other; mixed separators follow the first one.
fn stack_regions(regions: &[Picture], stackings: &[Stacking]) -> Stacked {
    const DASH: f64 = 8.;
    let is_row = stackings.first() == Some(&Stacking::Beside);
    let widest = regions.iter().map(|region| region.width).fold(0., f64::max);
    let highest = regions
        .iter()
        .map(|region| region.height)
        .fold(0., f64::max);
    let mut offset = 0.;
    let ends = regions.iter().map(|region| {
        offset += if is_row { region.width } else { region.height };
        offset
    });
    let ends: Vec<f64> = ends.collect();
    let starts = [0.]
        .into_iter()
        .chain(ends.iter().copied())
        .take(regions.len());
    let borders = ends.iter().copied().take(regions.len().saturating_sub(1));
    let total = ends.last().copied().unwrap_or(0.);
    if is_row {
        return Stacked {
            width: total,
            height: highest,
            places: starts.map(|x| (x, 0.)).collect(),
            rules: borders.map(|x| ((x, 0.), (x, highest + DASH))).collect(),
        };
    }
    Stacked {
        width: widest,
        height: total,
        places: starts.map(|y| (0., y)).collect(),
        rules: borders.map(|y| ((0., y), (widest + DASH, y))).collect(),
    }
}

/// Regions of the whole diagram, with their separators left out.
pub(super) fn join_regions(regions: Vec<Picture>, stackings: &[Stacking]) -> Picture {
    let stacked = stack_regions(&regions, stackings);
    let corner = regions
        .first()
        .map_or(Point::new(0., 0.), |region| region.corner);
    let margin = regions.first().and_then(|region| region.margin);
    let drawings = regions
        .into_iter()
        .zip(stacked.places)
        .flat_map(|(region, (x, y))| region.at(x, y))
        .collect();
    Picture {
        width: stacked.width,
        height: stacked.height,
        corner,
        margin,
        drawings,
    }
}
