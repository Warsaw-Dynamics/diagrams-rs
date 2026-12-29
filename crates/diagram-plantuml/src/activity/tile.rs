//! Tiles that stand below and beside each other, with the arrows between them.
//! Translated from PlantUML MIT activitydiagram3/ftile/Ftile*. Copyright 2009-2024 Arnaud Roques.
use super::{
    canvas::{Mark, Picture},
    snake::{Snake, Strand},
};
use crate::scene::{Point, Stroke};
use std::{collections::BTreeSet, rc::Rc};

/// The size of a tile, and where the flow enters and leaves it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Geometry {
    pub width: f64,
    pub height: f64,
    /// From the left side to the line the flow follows.
    pub left: f64,
    pub enter: f64,
    /// `None` where the flow ends.
    pub leave: Option<f64>,
}

impl Geometry {
    /// The flow goes through the middle from top to bottom.
    pub fn centered(width: f64, height: f64) -> Self {
        Self {
            width,
            height,
            left: width / 2.,
            enter: 0.,
            leave: Some(height),
        }
    }

    pub fn right(self) -> f64 {
        self.width - self.left
    }

    pub fn entry(self) -> Point {
        Point::new(self.left, self.enter)
    }

    pub fn exit(self) -> Option<Point> {
        self.leave.map(|leave| Point::new(self.left, leave))
    }

    /// The middle of the right side.
    pub fn right_middle(self) -> Point {
        Point::new(self.width, (self.enter + self.leave.unwrap_or(0.)) / 2.)
    }

    /// The middle of the left side.
    pub fn left_middle(self) -> Point {
        Point::new(0., (self.enter + self.leave.unwrap_or(0.)) / 2.)
    }

    /// The way of the flow moves, the size stays.
    pub fn translated(self, by: Point) -> Self {
        let leave = self.leave.map(|leave| leave + by.y);
        Self {
            left: self.left + by.x,
            enter: self.enter + by.y,
            leave,
            ..self
        }
    }

    /// This one with `below` under it on the same line.
    pub fn above(self, below: Self) -> Self {
        let left = self.left.max(below.left);
        let (first, second) = (left - self.left, left - below.left);
        Self {
            width: (self.width + first).max(below.width + second),
            height: self.height + below.height,
            left,
            enter: self.enter,
            leave: below.leave.map(|leave| leave + self.height),
        }
    }
}

#[derive(Clone)]
pub(super) enum Part {
    Ink(Rc<Picture>, Point),
    /// Drawn only in this lane.
    Note(Option<usize>, Rc<Picture>, Point),
    Tile(Rc<Tile>, Point),
    Wire(Rc<Wire>, Point),
    Label(Rc<str>),
    Goto(Rc<str>, Option<Stroke>),
}

/// The look and text of an arrow, with its colours found.
#[derive(Clone, Debug, Default)]
pub(super) struct Arrow {
    pub strands: Vec<Strand>,
    pub label: Option<String>,
}

impl Arrow {
    pub fn strands_or<'s>(&'s self, others: &'s [Strand]) -> &'s [Strand] {
        if self.strands.is_empty() {
            others
        } else {
            &self.strands
        }
    }
}

/// What an arrow is drawn with.
#[derive(Clone, Debug)]
pub(super) enum Line {
    Snake(Snake),
    Ink(Mark),
}

impl From<Snake> for Line {
    fn from(snake: Snake) -> Self {
        Self::Snake(snake)
    }
}

impl From<Mark> for Line {
    fn from(mark: Mark) -> Self {
        Self::Ink(mark)
    }
}

/// The way between two lanes, from how far each of them is moved to the right.
pub(super) type Crossing = Box<dyn Fn(f64, f64) -> Vec<Line>>;

/// What of an arrow is seen in one lane.
pub(super) type LaneView = Box<dyn Fn(usize) -> Vec<Line>>;

/// An arrow between two tiles.
pub(super) struct Wire {
    pub from: Option<usize>,
    pub to: Option<usize>,
    /// As it is drawn within a lane.
    pub plain: Vec<Line>,
    pub crossing: Option<Crossing>,
    /// Used in place of the plain way when only one lane is drawn.
    pub by_lane: Option<LaneView>,
}

impl Wire {
    pub fn between((from, to): (Option<usize>, Option<usize>), plain: Vec<Line>) -> Self {
        Self {
            from,
            to,
            plain,
            crossing: None,
            by_lane: None,
        }
    }

    pub fn crossing(self, cross: impl Fn(f64, f64) -> Vec<Line> + 'static) -> Self {
        Self {
            crossing: Some(Box::new(cross)),
            ..self
        }
    }

    pub fn seen_by_lane(self, view: impl Fn(usize) -> Vec<Line> + 'static) -> Self {
        Self {
            by_lane: Some(Box::new(view)),
            ..self
        }
    }
}

/// Where `break` leaves the flow.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Exit {
    pub at: Point,
    pub lane: Option<usize>,
}

impl Exit {
    pub fn translated(self, by: Point) -> Self {
        Self {
            at: self.at.translated(by),
            ..self
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Tile {
    pub size: Geometry,
    pub parts: Vec<Part>,
    /// Where the parts start.
    pub at: Point,
    pub lanes: BTreeSet<usize>,
    pub lane_in: Option<usize>,
    pub lane_out: Option<usize>,
    pub link_in: Arrow,
    pub link_out: Arrow,
    pub breaks: Vec<Exit>,
}

impl Tile {
    pub fn in_lane(lane: Option<usize>, size: Geometry) -> Self {
        Self {
            size,
            lanes: lane.into_iter().collect(),
            lane_in: lane,
            lane_out: lane,
            ..Self::default()
        }
    }

    pub fn of_picture(picture: Picture, lane: Option<usize>, size: Geometry) -> Self {
        let parts = vec![Part::Ink(Rc::new(picture), Point::default())];
        Self {
            parts,
            ..Self::in_lane(lane, size)
        }
    }

    /// Everything drawn moves; the size stays.
    pub fn drawn_at(self, x: f64, y: f64) -> Self {
        Self {
            at: self.at.translated(Point::new(x, y)),
            ..self
        }
    }

    /// PlantUML forgets the places of `break` in most tiles that wrap others.
    pub fn without_breaks(self) -> Self {
        Self {
            breaks: Vec::new(),
            ..self
        }
    }

    pub fn with_wires(mut self, wires: impl IntoIterator<Item = Wire>) -> Self {
        let back = Point::new(-self.at.x, -self.at.y);
        self.parts.extend(
            wires
                .into_iter()
                .map(|wire| Part::Wire(Rc::new(wire), back)),
        );
        self
    }

    /// Room on the left and on the right.
    pub fn with_sides(self, left: f64, right: f64) -> Self {
        if left == 0. && right == 0. {
            return self;
        }
        let size = Geometry {
            width: self.size.width + left + right,
            left: self.size.left + left,
            ..self.size
        };
        let breaks = Vec::new();
        Self {
            size,
            breaks,
            ..self.drawn_at(left, 0.)
        }
    }

    /// Room above and below.
    pub fn with_space(self, above: f64, below: f64) -> Self {
        let moved = self.size.translated(Point::new(0., above));
        let size = Geometry {
            height: self.size.height + above + below,
            ..moved
        };
        Self {
            size,
            ..self.drawn_at(0., above)
        }
    }

    /// In the middle of `height`.
    pub fn with_height(self, height: f64) -> Self {
        let above = (height - self.size.height) / 2.;
        let size = Geometry {
            height,
            ..self.size.translated(Point::new(0., above))
        };
        Self {
            size,
            ..self.drawn_at(0., above)
        }
        .without_breaks()
    }

    /// In the middle of `width` if it is narrower.
    pub fn with_least_width(self, width: f64) -> Self {
        let side = (width - self.size.width).max(0.) / 2.;
        let size = Geometry {
            width: self.size.width.max(width),
            left: self.size.left + side,
            ..self.size
        };
        let breaks = self
            .breaks
            .iter()
            .map(|exit| exit.translated(Point::new(side, 0.)))
            .collect();
        Self {
            size,
            breaks,
            ..self.drawn_at(side, 0.)
        }
    }

    /// The places of `break` in `inner`, which this tile wraps and which only moved to the side.
    pub fn with_breaks_of(self, inner: &(Vec<Exit>, f64)) -> Self {
        let (places, left) = inner;
        let by = Point::new(self.size.left - left, 0.);
        let breaks = places.iter().map(|place| place.translated(by)).collect();
        Self { breaks, ..self }
    }

    /// What `with_breaks_of` needs once the tile is wrapped.
    pub fn list_breaks(&self) -> (Vec<Exit>, f64) {
        (self.breaks.clone(), self.size.left)
    }

    pub fn killed(self) -> Self {
        let size = Geometry {
            leave: None,
            ..self.size
        };
        Self {
            size,
            link_in: Arrow::default(),
            link_out: Arrow::default(),
            ..self
        }
        .without_breaks()
    }
}
