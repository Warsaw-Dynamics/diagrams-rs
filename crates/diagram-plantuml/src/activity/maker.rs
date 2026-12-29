//! Turns steps into tiles, and blocks into columns of them.
//! Translated from PlantUML MIT activitydiagram3/InstructionList, activitydiagram3/ftile/vcompact/VCompactFactory, FtileFactoryDelegatorAssembly, ConnectionVerticalDown. Copyright 2009-2024 Arnaud Roques.
use super::{
    canvas::Made,
    model::*,
    notes::{Level, Pointing},
    snake::{ArrowLook, HeadShape, Snake, Strand, TagPlace},
    tile::{Arrow, Exit, Geometry, Part, Tile, Wire},
    worm::Direction,
};
use crate::{
    kit::draw::stroke_of,
    klimt::as_java_does,
    scene::Point,
    style::{Alignment, Query, Style},
    text::{Context, Label, Look, MeasuredLine},
};
use std::rc::Rc;

pub(super) struct Maker<'m, 'c> {
    pub context: &'m mut Context<'c>,
    pub arrow: Style,
    /// What an arrow is drawn with when nothing else is said.
    pub strands: Vec<Strand>,
    pub tests: TestLook,
    pub meeting: Meeting,
    /// Where the text of an arrow stands.
    pub side: Alignment,
}

/// Where the text of a condition stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TestLook {
    Hexagon,
    Diamond,
    TextOutside,
}

/// How the branches of a condition come together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Meeting {
    Diamond,
    Line,
}

/// Which rules the text of an arrow follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Creole {
    Full,
    /// Without lists and the like.
    Simple,
    /// Simple, and broken into lines.
    Wrapped,
}

fn find_test_look(context: &Context<'_>) -> TestLook {
    let name = context.parameter("conditionstyle").unwrap_or_default();
    match name.to_ascii_lowercase().as_str() {
        "insidediamond" | "inside_diamond" | "foo1" => TestLook::Diamond,
        "diamond" | "empty_diamond" => TestLook::TextOutside,
        _ => TestLook::Hexagon,
    }
}

fn find_meeting(context: &Context<'_>) -> Meeting {
    let name = context.parameter("conditionendstyle").unwrap_or_default();
    match name.eq_ignore_ascii_case("hline") {
        true => Meeting::Line,
        false => Meeting::Diamond,
    }
}

pub(super) fn find_style(context: &Context<'_>, names: &[&str], marks: &[String]) -> Style {
    let names: Vec<_> = ["activitydiagram"].iter().chain(names).copied().collect();
    context.style(&Query::new(&names).with_stereotypes(marks))
}

fn find_padding(context: &Context<'_>) -> f64 {
    const MOST: f64 = 1000.;
    let room = context
        .parameter("padding")
        .and_then(|room| room.trim().parse::<f64>().ok());
    room.filter(|room| (0.0..=MOST).contains(room))
        .unwrap_or(0.)
}

/// A text with the room that `skinparam padding` keeps around it.
pub(super) fn set_padded(context: &mut Context<'_>, text: &str, look: &Look) -> Made<Label> {
    let label = context.text(text, look)?;
    let room = find_padding(context);
    if room == 0. {
        return Ok(label);
    }
    let lines = label.lines.iter().enumerate().map(|(index, line)| {
        let above = if index == 0 { room } else { 0. };
        MeasuredLine {
            x: line.x + room,
            height: line.height + above,
            baseline: line.baseline + above,
            ..line.clone()
        }
    });
    Ok(Label {
        lines: lines.collect(),
        width: label.width + 2. * room,
        height: label.height + 2. * room,
    })
}

/// The style with what the element sets for itself.
pub(super) fn dress(style: Style, looks: &Looks) -> Style {
    let mut font = style.font.clone();
    font.color = looks.text.unwrap_or(font.color);
    Style {
        background: looks.fill.clone().unwrap_or(style.background),
        line_color: looks.line.map_or(style.line_color, Into::into),
        font,
        ..style
    }
}

/// An arrow in the colours of a style.
pub(super) fn strand_of(style: &Style) -> Strand {
    let color = style.line_color;
    Strand {
        color,
        head: style.head_color,
        stroke: Stroke::Normal,
    }
}

impl<'m, 'c> Maker<'m, 'c> {
    pub fn new(context: &'m mut Context<'c>) -> Self {
        let arrow = find_style(context, &["arrow"], &[]);
        let mut maker = Self {
            tests: find_test_look(context),
            meeting: find_meeting(context),
            context,
            strands: vec![strand_of(&arrow)],
            arrow,
            side: Alignment::Left,
        };
        maker.side = maker.find_side("arrowmessagealignment", Alignment::Left);
        maker
    }

    pub fn find_side(&self, name: &str, otherwise: Alignment) -> Alignment {
        match self
            .context
            .parameter(name)
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "left" => Alignment::Left,
            "center" => Alignment::Center,
            "right" => Alignment::Right,
            _ => otherwise,
        }
    }

    pub fn find_arrow_look(&self) -> ArrowLook {
        const WIDEST: f64 = 100.;
        let separation = self.context.parameter("colorarrowseparationspace");
        let separation = separation.and_then(|space| space.parse::<f64>().ok());
        let is_strict = self
            .context
            .parameter("style")
            .is_some_and(|name| name.eq_ignore_ascii_case("strictuml"));
        ArrowLook {
            style: self.arrow.clone(),
            heads: if is_strict {
                HeadShape::Triangle
            } else {
                HeadShape::Notched
            },
            separation: separation.unwrap_or(0.).clamp(0., WIDEST),
        }
    }

    pub fn resolve(&self, link: &Link) -> Arrow {
        let strands = link.strands.iter().map(|strand| {
            let color = strand.color.map_or(self.arrow.line_color, Into::into);
            Strand {
                color,
                head: color,
                stroke: strand.stroke,
            }
        });
        Arrow {
            strands: strands.collect(),
            label: link.label.clone(),
        }
    }

    pub fn set_label(&mut self, text: Option<&str>, creole: Creole) -> Made<Option<Label>> {
        let Some(text) = text else {
            return Ok(None);
        };
        let look = Look::tight(as_java_does(&self.arrow.font));
        let look = match creole {
            Creole::Full => look,
            Creole::Simple => look.without_lists(),
            Creole::Wrapped => look.without_lists().wrapped(self.arrow.maximum_width),
        };
        set_padded(self.context, text, &look).map(Some)
    }

    /// Beside a diamond, where a missing text keeps its padding.
    pub fn set_side_label(&mut self, text: Option<&str>, creole: Creole) -> Made<Option<Label>> {
        let room = 2. * find_padding(self.context);
        if text.is_none() && room > 0. {
            return Ok(Some(Label {
                lines: Vec::new().into(),
                width: room,
                height: room,
            }));
        }
        self.set_label(text, creole)
    }

    /// The words of a test.
    pub fn set_words(&mut self, text: &str, (style, side): (&Style, Alignment)) -> Made<Label> {
        let look = Look::tight(as_java_does(&style.font))
            .on(side)
            .wrapped(style.maximum_width);
        set_padded(self.context, text, &look)
    }

    /// The words of a test that may be missing and is not broken into lines.
    pub fn set_question(&mut self, text: Option<&str>, style: &Style) -> Made<Option<Label>> {
        let Some(text) = text.filter(|text| !text.trim().is_empty()) else {
            return Ok(None);
        };
        let side = self.find_side("defaulttextalignment", Alignment::Left);
        self.set_words(text, (style, side)).map(Some)
    }

    pub fn make_block(&mut self, block: &Block) -> Made<Tile> {
        let mut column = Column::default();
        if let (Some(note), false) = (block.notes.first(), block.steps.is_empty()) {
            let tile = self.make_lone_note(note, block.lane)?;
            column.add(tile, None, self);
        }
        for step in &block.steps {
            let tile = self.make_step(step)?;
            self.context
                .budget
                .charge(tile.lanes.len() + tile.breaks.len() + 1)?;
            let label = self.set_label(tile.link_in.label.as_deref(), Creole::Simple)?;
            column.add(tile, label, self);
        }
        let out = block.out.as_ref().map(|link| self.resolve(link));
        if column.tiles.is_empty() {
            let link_in = out.unwrap_or_default();
            let size = Geometry {
                leave: Some(0.),
                ..Geometry::default()
            };
            return Ok(Tile {
                link_in,
                ..Tile::in_lane(block.lane, size)
            });
        }
        let tile = column.finish();
        Ok(match out {
            Some(link_out) => Tile { link_out, ..tile },
            None => tile,
        })
    }

    pub fn make_step(&mut self, step: &Step) -> Made<Tile> {
        self.context.budget.item()?;
        let tile = self.make_body(step)?;
        if step.link.is_none() {
            return Ok(tile);
        }
        Ok(Tile {
            link_in: self.resolve(&step.link),
            ..tile
        })
    }

    fn make_body(&mut self, step: &Step) -> Made<Tile> {
        let empty = Tile::in_lane(
            step.lane,
            Geometry {
                leave: Some(0.),
                ..Geometry::default()
            },
        );
        let beside = (Pointing::Tip, Level::Middle);
        let tile = match &step.what {
            What::Action { shape, text } => {
                let tile = self.make_action((*shape, text), &step.looks, step.lane)?;
                self.add_notes(tile, &step.notes, beside)?
            }
            What::Start => {
                let tile = self.make_start(step);
                self.add_notes(tile, &step.notes, beside)?
            }
            What::Stop => {
                let tile = self.make_stop(step);
                self.add_notes(tile, &step.notes, beside)?
            }
            What::End => {
                let tile = self.make_end(step);
                self.add_notes(tile, &step.notes, beside)?
            }
            What::Spot(letter) => {
                let tile = self.make_spot(letter, step)?;
                self.add_notes(tile, &step.notes, beside)?
            }
            What::Break => Tile {
                size: Geometry::default(),
                breaks: vec![Exit {
                    lane: step.lane,
                    ..Exit::default()
                }],
                ..empty
            },
            What::Label(name) => Tile {
                parts: vec![Part::Label(Rc::from(name.as_str()))],
                ..empty
            },
            What::Goto(name) => {
                let stroke = stroke_of(&find_style(self.context, &["goto"], &[]));
                let parts = vec![Part::Goto(Rc::from(name.as_str()), stroke)];
                Tile {
                    size: Geometry::default(),
                    parts,
                    ..empty
                }
            }
            What::Group(group) => self.make_group(group, step)?,
            What::Parallel(parallel) => {
                let tile = self.make_parallel(parallel, step)?;
                self.add_notes(tile, &step.notes, (Pointing::Never, Level::Middle))?
            }
            What::If(condition) => self.make_condition(condition, step)?,
            What::Switch(switch) => {
                let tile = self.make_switch(switch, step)?;
                self.add_notes(tile, &step.notes, (Pointing::Tip, Level::Top))?
            }
            What::While(repeated) => {
                let tile = self.make_while(repeated, step)?;
                let tile = self.add_notes(tile, &step.notes, (Pointing::Never, Level::Middle))?;
                if repeated.finish.is_some() {
                    tile.killed()
                } else {
                    tile
                }
            }
            What::Repeat(repeated) => self.make_repeat(repeated, step)?,
        };
        Ok(match step.fate {
            Fate::Detached => tile.killed(),
            Fate::Flows => tile,
        })
    }
}

/// Tiles below each other. Everything is placed relative to the line that the flow follows.
#[derive(Default)]
pub(super) struct Column {
    tiles: Vec<(Rc<Tile>, f64)>,
    wires: Vec<Wire>,
    left: f64,
    right: f64,
    height: f64,
    leave: Option<f64>,
}

impl Column {
    /// `label` is that of the arrow into `tile`.
    pub fn add(&mut self, tile: Tile, label: Option<Label>, maker: &Maker<'_, '_>) {
        const GAP: f64 = 35.;
        let gap = match self.tiles.is_empty() {
            true => 0.,
            false => GAP + label.as_ref().map_or(0., |label| label.height),
        };
        let top = self.height + gap;
        let before = self.tiles.last().map(|(tile, _)| tile.lane_out);
        self.left = self.left.max(tile.size.left);
        self.right = self.right.max(tile.size.right());
        self.height = top + tile.size.height;
        let leave = std::mem::replace(&mut self.leave, tile.size.leave.map(|leave| top + leave));
        if let (Some(lane), Some(leave)) = (before, leave) {
            let ends = (Point::new(0., leave), Point::new(0., top + tile.size.enter));
            let strands = tile.link_in.strands_or(&maker.strands);
            let snake = |points: Vec<Point>| {
                let snake = Snake::new(strands, points).to(Direction::Down);
                snake.tagged(label.as_ref(), TagPlace::Beside(maker.side))
            };
            let plain = snake(vec![ends.0, ends.1]);
            if label.is_some() {
                self.right = self.right.max(plain.find_right());
            }
            let model = snake(Vec::new());
            let wire = Wire::between((lane, tile.lane_in), vec![plain.into()]);
            self.wires.push(
                wire.crossing(move |from, to| vec![cross_halfway(&model, ends, (from, to)).into()]),
            );
        }
        self.tiles.push((Rc::new(tile), top));
    }

    pub fn finish(self) -> Tile {
        let first = self
            .tiles
            .first()
            .map(|(tile, _)| tile.clone())
            .unwrap_or_default();
        let size = Geometry {
            width: self.left + self.right,
            height: self.height,
            left: self.left,
            enter: first.size.enter,
            leave: self.leave,
        };
        let place = |tile: &Tile, top: f64| Point::new(self.left - tile.size.left, top);
        let breaks = self.tiles.iter().flat_map(|(tile, top)| {
            let at = place(tile, *top);
            tile.breaks.iter().map(move |point| point.translated(at))
        });
        let tiles = self
            .tiles
            .iter()
            .map(|(tile, top)| Part::Tile(tile.clone(), place(tile, *top)));
        let breaks = breaks.collect();
        let mut parts: Vec<Part> = tiles.collect();
        parts.extend(
            self.wires
                .into_iter()
                .map(|wire| Part::Wire(Rc::new(wire), Point::new(self.left, 0.))),
        );
        Tile {
            size,
            breaks,
            parts,
            lanes: self
                .tiles
                .iter()
                .flat_map(|(tile, _)| tile.lanes.iter().copied())
                .collect(),
            lane_in: first.lane_in,
            lane_out: self.tiles.last().and_then(|(tile, _)| tile.lane_out),
            link_in: first.link_in.clone(),
            ..Tile::default()
        }
    }
}

/// From one lane to another, across in the middle of the height.
fn cross_halfway(model: &Snake, (from, to): (Point, Point), (left, right): (f64, f64)) -> Snake {
    let (from, to) = (
        Point::new(from.x + left, from.y),
        Point::new(to.x + right, to.y),
    );
    let middle = (from.y + to.y) / 2.;
    model.clone().through([
        from,
        Point::new(from.x, middle),
        Point::new(to.x, middle),
        to,
    ])
}
