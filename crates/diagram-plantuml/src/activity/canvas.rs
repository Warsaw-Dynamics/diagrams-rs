//! What a diagram draws, in order: shapes at once, arrows after all others because those that meet become one.
//! Translated from PlantUML MIT svek/UGraphicForSnake, activitydiagram3/ftile/UGraphicDispatchFtile, activitydiagram3/ftile/vcompact/UGraphicInterceptorOneSwimlane. Copyright 2009-2024 Arnaud Roques.
use super::{
    snake::{ArrowLook, Snake},
    tile::{Line, Part, Tile, Wire},
};
use crate::{
    RenderError,
    budget::Budget,
    display::resolve_label,
    klimt::{Limits, Paint, drop_return, find_limits},
    scene::{self as display, Path, Point, Rect, RectShape, Segment, Stroke},
    sketch::Shape,
    text::Label,
};
use std::{collections::HashMap, rc::Rc};

/// How the compression treats a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Grip {
    /// Keeps its room.
    Firm,
    /// Gives room up from left to right, except at its ends.
    Bar,
    /// Gives room up in both directions, except at its ends.
    Backdrop,
    /// Gives room up from left to right.
    Head,
    /// Takes no room.
    Loose,
    /// Takes no room and does not count for the size either.
    Ghost,
}

#[derive(Clone, Debug)]
pub(super) enum Ink {
    Shape(display::Shape),
    /// Unlike a polygon, a path has no extra width even when it is closed and straight.
    Path(Path),
    Line([Point; 2], Option<Stroke>),
    /// Takes room without painting.
    Space(Rect),
    /// Stays in the middle of its width.
    Title(Label, f64),
}

/// A shape, and the point whose move takes it along.
#[derive(Clone, Debug)]
pub(super) struct Mark {
    pub ink: Ink,
    pub anchor: Point,
    pub grip: Grip,
}

impl Mark {
    fn shape(anchor: Point, shape: display::Shape) -> Self {
        Self {
            ink: Ink::Shape(shape),
            anchor,
            grip: Grip::Firm,
        }
    }

    /// `corner` is a diameter, as in style sheets.
    pub fn rect(bounds: Rect, corner: f64, style: Paint) -> Self {
        let largest = bounds.width.min(bounds.height).max(0.) / 2.;
        let radius = (corner / 2.).clamp(0., largest);
        Self::shape(
            Point::new(bounds.x, bounds.y),
            display::Shape::Rect(RectShape {
                bounds,
                radius,
                style,
            }),
        )
    }

    pub fn ellipse(bounds: Rect, style: Paint) -> Self {
        Self::shape(
            Point::new(bounds.x, bounds.y),
            display::Shape::Ellipse { bounds, style },
        )
    }

    pub fn polygon(anchor: Point, points: &[Point], style: Paint) -> Self {
        Self::shape(
            anchor,
            display::Shape::Path(Path::polygon(drop_return(points), style)),
        )
    }

    pub fn path(anchor: Point, segments: Vec<Segment>, style: Paint) -> Self {
        Self {
            ink: Ink::Path(Path { segments, style }),
            anchor,
            grip: Grip::Firm,
        }
    }

    pub fn line(from: Point, to: Point, stroke: Option<Stroke>) -> Self {
        Self {
            ink: Ink::Line([from, to], stroke),
            anchor: from,
            grip: Grip::Loose,
        }
    }

    pub fn space(bounds: Rect) -> Self {
        Self {
            ink: Ink::Space(bounds),
            anchor: Point::new(bounds.x, bounds.y),
            grip: Grip::Firm,
        }
    }

    pub fn title(at: Point, label: Label, width: f64) -> Self {
        Self {
            ink: Ink::Title(label, width),
            anchor: at,
            grip: Grip::Loose,
        }
    }

    /// Everything a label shows with its top left corner at `at`.
    pub fn list_text(at: Point, label: &Label) -> Vec<Self> {
        resolve_label(at, label)
            .into_iter()
            .map(Self::of_text)
            .collect()
    }

    fn of_text(shape: display::Shape) -> Self {
        let anchor = match &shape {
            display::Shape::Text(run) => run.origin,
            other => other
                .bounds()
                .map_or(Point::default(), |bounds| Point::new(bounds.x, bounds.y)),
        };
        let grip = match &shape {
            display::Shape::Image(_) => Grip::Loose,
            _ => Grip::Firm,
        };
        match &shape {
            display::Shape::Path(Path { segments, style }) => match segments[..] {
                [Segment::MoveTo(from), Segment::LineTo(to)] => {
                    Self::line(from, to, style.stroke.clone())
                }
                _ => Self {
                    ink: Ink::Shape(shape),
                    anchor,
                    grip,
                },
            },
            _ => Self {
                ink: Ink::Shape(shape),
                anchor,
                grip,
            },
        }
    }

    pub fn gripped(self, grip: Grip) -> Self {
        Self { grip, ..self }
    }

    pub fn squeezed(self) -> Self {
        self.gripped(Grip::Head)
    }

    pub fn translated(&self, by: Point) -> Self {
        let ink = match &self.ink {
            Ink::Shape(shape) => Ink::Shape(shape.translated(by)),
            Ink::Path(path) => Ink::Path(move_path(path, by)),
            Ink::Line([from, to], stroke) => {
                Ink::Line([from.translated(by), to.translated(by)], stroke.clone())
            }
            Ink::Space(bounds) => Ink::Space(bounds.translated(by)),
            Ink::Title(label, width) => Ink::Title(label.clone(), *width),
        };
        Self {
            ink,
            anchor: self.anchor.translated(by),
            grip: self.grip,
        }
    }

    pub fn find_limits(&self) -> Limits {
        match &self.ink {
            _ if self.grip == Grip::Ghost => Limits::NONE,
            Ink::Shape(shape) => find_limits(&Shape::Drawn(shape.clone())),
            Ink::Path(path) => path.bounds().map_or(Limits::NONE, limit_rect),
            Ink::Line([from, to], _) => Limits::NONE
                .with_point(from.x, from.y)
                .with_point(to.x, to.y),
            Ink::Space(bounds) => limit_rect(*bounds),
            Ink::Title(..) => Limits::NONE,
        }
    }

    /// The shape to paint, if there is one.
    pub fn into_shape(self) -> Option<display::Shape> {
        match self.ink {
            Ink::Shape(shape) => Some(shape),
            Ink::Path(path) => Some(display::Shape::Path(path)),
            Ink::Line(ends, Some(stroke)) => Some(display::Shape::Path(Path::polyline(
                &ends,
                Paint::stroked(stroke),
            ))),
            Ink::Line(..) | Ink::Space(_) | Ink::Title(..) => None,
        }
    }
}

fn move_path(path: &Path, by: Point) -> Path {
    match display::Shape::Path(path.clone()).translated(by) {
        display::Shape::Path(path) => path,
        _ => path.clone(),
    }
}

fn limit_rect(bounds: Rect) -> Limits {
    Limits::NONE
        .with_point(bounds.x, bounds.y)
        .with_point(bounds.right(), bounds.bottom())
}

/// What a group of marks stands for.
#[derive(Clone, Debug, Default)]
pub(super) struct Owner {
    pub kind: &'static str,
    pub name: String,
    pub link: Option<String>,
}

impl Owner {
    pub fn of_kind(kind: &'static str) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }
}

/// The marks of one element.
#[derive(Clone, Debug, Default)]
pub(super) struct Picture {
    pub owner: Rc<Owner>,
    pub marks: Vec<Mark>,
}

impl Picture {
    pub fn new(owner: Owner) -> Self {
        Self {
            owner: Rc::new(owner),
            marks: Vec::new(),
        }
    }

    pub fn push(&mut self, mark: Mark) {
        self.marks.push(mark);
    }

    /// Counts the shadows of rectangles and circles, which the original casts, for the size.
    pub fn shade(&mut self, shadow: f64) {
        if shadow <= 0. {
            return;
        }
        let bounds = self.marks.iter().filter_map(|mark| match &mark.ink {
            Ink::Shape(
                display::Shape::Rect(RectShape { bounds, .. })
                | display::Shape::Ellipse { bounds, .. },
            ) => Some(*bounds),
            _ => None,
        });
        let reach = 2. * shadow - 1.;
        let mark = |bounds: Rect| {
            let corner = Point::new(bounds.right(), bounds.bottom());
            let space = Rect {
                width: 0.,
                height: 0.,
                x: corner.x + reach,
                y: corner.y + reach,
            };
            Mark {
                anchor: corner,
                grip: Grip::Loose,
                ..Mark::space(space)
            }
        };
        let shades: Vec<Mark> = bounds.map(mark).collect();
        self.marks.extend(shades);
    }

    pub fn write(&mut self, at: Point, label: &Label) {
        self.marks.extend(Mark::list_text(at, label));
    }
}

/// Which parts of the tiles are drawn.
#[derive(Clone, Copy, Debug)]
pub(super) enum Pass<'a> {
    Everything,
    /// What decides on the width of one lane.
    Measure(usize),
    /// What stands in one lane.
    Lane(usize),
    /// The arrows between lanes, which start at these places.
    Crossings(&'a [f64]),
}

pub(super) struct Canvas<'a> {
    pub drawn: Vec<Drawn>,
    look: &'a ArrowLook,
    snakes: Vec<Snake>,
    flow: Rc<Owner>,
    /// Where the labels for `goto` are.
    labels: HashMap<Rc<str>, Point>,
}

impl<'a> Canvas<'a> {
    pub fn new(look: &'a ArrowLook) -> Self {
        Self {
            drawn: Vec::new(),
            look,
            snakes: Vec::new(),
            flow: Rc::new(Owner::of_kind("activity-flow")),
            labels: HashMap::new(),
        }
    }

    pub fn draw(&mut self, picture: &Picture, at: Point) {
        let marks = picture
            .marks
            .iter()
            .map(|mark| (picture.owner.clone(), mark.translated(at)));
        self.drawn.extend(marks);
    }

    /// The depth of tiles is bounded by that of the blocks they are made of.
    pub fn draw_tile(
        &mut self,
        (tile, at): (&Tile, Point),
        pass: Pass<'_>,
        budget: &mut Budget,
    ) -> Made<()> {
        budget.checkpoint()?;
        budget.charge(tile.parts.len() + 1)?;
        let at = at.translated(tile.at);
        for part in &tile.parts {
            match part {
                Part::Ink(picture, by) => {
                    self.draw_ink((picture, at.translated(*by)), None, (pass, budget))?
                }
                Part::Note(lane, picture, by) => {
                    self.draw_ink((picture, at.translated(*by)), *lane, (pass, budget))?;
                }
                Part::Tile(tile, by) => {
                    if is_shown(tile, pass) {
                        self.draw_tile((tile, at.translated(*by)), pass, budget)?;
                    }
                }
                Part::Wire(wire, by) => {
                    self.draw_wire((wire, at.translated(*by)), (pass, budget))?
                }
                Part::Label(name) => {
                    self.labels.insert(name.clone(), at);
                }
                Part::Goto(name, stroke) => self.draw_jump((name, at), stroke, pass),
            }
        }
        Ok(())
    }

    fn draw_ink(
        &mut self,
        (picture, at): (&Picture, Point),
        lane: Option<usize>,
        (pass, budget): (Pass<'_>, &mut Budget),
    ) -> Made<()> {
        let is_elsewhere = match pass {
            Pass::Everything | Pass::Measure(_) => false,
            Pass::Lane(shown) => lane.is_some_and(|lane| lane != shown),
            Pass::Crossings(_) => true,
        };
        if is_elsewhere {
            return Ok(());
        }
        budget.charge(picture.marks.len())?;
        self.draw(picture, at);
        Ok(())
    }

    fn draw_wire(
        &mut self,
        (wire, at): (&Wire, Point),
        (pass, budget): (Pass<'_>, &mut Budget),
    ) -> Made<()> {
        for line in list_lines(wire, pass) {
            match line {
                Line::Snake(snake) => {
                    budget.charge(1 + snake.points.len() + self.snakes.len() / 64)?;
                    self.add_snake(snake.translated(at));
                }
                Line::Ink(mark) => self.drawn.push((self.flow.clone(), mark.translated(at))),
            }
        }
        Ok(())
    }

    fn add_snake(&mut self, snake: Snake) {
        if snake.points.len() < 2 {
            return;
        }
        for waiting in &mut self.snakes {
            if let Some(joined) = waiting.join(&snake) {
                *waiting = joined;
                return;
            }
        }
        self.snakes.push(snake);
    }

    fn draw_jump(&mut self, (name, at): (&str, Point), stroke: &Option<Stroke>, pass: Pass<'_>) {
        let (Pass::Everything, Some(to)) = (pass, self.labels.get(name).copied()) else {
            return;
        };
        let corner = Point::new(to.x, at.y);
        for (from, to) in [(at, corner), (corner, to)] {
            self.drawn
                .push((self.flow.clone(), Mark::line(from, to, stroke.clone())));
        }
    }

    /// Draws the arrows that wait to be joined.
    pub fn flush(&mut self, budget: &mut Budget) -> Made<()> {
        let snakes = std::mem::take(&mut self.snakes);
        for snake in &snakes {
            budget.charge(1 + snakes.len() / 64)?;
            let goes_on = snakes.iter().any(|other| snake.runs_into(other));
            let marks = match goes_on {
                true => Snake {
                    end: None,
                    ..snake.clone()
                }
                .draw(self.look),
                false => snake.draw(self.look),
            };
            let owner = Rc::new(Owner::of_kind("activity-flow"));
            self.drawn
                .extend(marks.into_iter().map(|mark| (owner.clone(), mark)));
        }
        Ok(())
    }

    pub fn find_limits(&self) -> Limits {
        self.drawn.iter().fold(Limits::NONE, |limits, (_, mark)| {
            limits.union(mark.find_limits())
        })
    }
}

/// A mark and what it is a part of.
pub(super) type Drawn = (Rc<Owner>, Mark);

pub(super) type Made<T> = Result<T, RenderError>;

fn is_shown(tile: &Tile, pass: Pass<'_>) -> bool {
    match pass {
        Pass::Lane(lane) | Pass::Measure(lane) => tile.lanes.contains(&lane),
        Pass::Everything | Pass::Crossings(_) => true,
    }
}

fn list_lines(wire: &Wire, pass: Pass<'_>) -> Vec<Line> {
    match pass {
        Pass::Everything => wire.plain.clone(),
        Pass::Lane(lane) | Pass::Measure(lane) => {
            let is_here = [wire.from, wire.to]
                .into_iter()
                .flatten()
                .all(|end| end == lane);
            match (is_here, pass, &wire.by_lane) {
                (false, ..) => Vec::new(),
                (true, Pass::Lane(_), Some(view)) => view(lane),
                _ => wire.plain.clone(),
            }
        }
        Pass::Crossings(places) => {
            let (Some(from), Some(to), Some(cross)) = (wire.from, wire.to, &wire.crossing) else {
                return Vec::new();
            };
            let place = |lane: usize| places.get(lane).copied().unwrap_or_default();
            if from == to {
                Vec::new()
            } else {
                cross(place(from), place(to))
            }
        }
    }
}
