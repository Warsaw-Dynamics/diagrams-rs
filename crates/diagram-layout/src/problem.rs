//! A checked graph with indices for ids, on the layout's axes.

use crate::axes::normal;
use crate::geometry::{Point, Rect};
use crate::graph::{ClusterRanking, EdgeOrder, EdgeStyle, Outline, RankKind, Ranking, Side};

pub(crate) const LABEL_PADDING: f64 = 4.0;

#[derive(Clone, Debug)]
pub(crate) struct Problem {
    pub(crate) spacing: Spacing,
    pub(crate) bodies: Vec<Body>,
    pub(crate) frames: Vec<Frame>,
    pub(crate) links: Vec<Link>,
    pub(crate) groups: Vec<Group>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Spacing {
    pub(crate) node: f64,
    pub(crate) rank: f64,
    pub(crate) style: EdgeStyle,
    pub(crate) label_side: Side,
    pub(crate) max_bends: usize,
    pub(crate) cluster_ranking: ClusterRanking,
}

/// A node.
#[derive(Clone, Debug)]
pub(crate) struct Body {
    pub(crate) half: Point,
    pub(crate) outline: Outline,
    pub(crate) frame: Option<usize>,
    pub(crate) order: EdgeOrder,
}

/// A cluster.
#[derive(Clone, Debug)]
pub(crate) struct Frame {
    pub(crate) parent: Option<usize>,
    pub(crate) inset: Insets,
    /// Least width and height, for the label.
    pub(crate) least: Point,
    pub(crate) label: Option<FrameLabel>,
}

/// A label along one side.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FrameLabel {
    pub(crate) side: Side,
    /// Which way it stands off the middle of the side; zero in the middle.
    pub(crate) lean: Point,
    pub(crate) size: Point,
}

impl FrameLabel {
    pub(crate) fn place(&self, frame: Rect) -> Rect {
        let half = self.size.scaled(0.5);
        let out = normal(self.side);
        let way = out + self.lean;
        let reach = Point::new(
            way.x * (frame.width / 2.0 - half.x - LABEL_PADDING),
            way.y * (frame.height / 2.0 - half.y - LABEL_PADDING),
        );
        Rect::around(frame.centre() + reach, half)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Insets {
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) top: f64,
    pub(crate) bottom: f64,
}

/// An edge.
#[derive(Clone, Debug)]
pub(crate) struct Link {
    pub(crate) tail: End,
    pub(crate) head: End,
    pub(crate) min_length: i64,
    pub(crate) weight: i64,
    pub(crate) ranking: Ranking,
    pub(crate) label: Option<Point>,
}

#[derive(Clone, Debug)]
pub(crate) struct End {
    pub(crate) body: usize,
    pub(crate) anchor: Anchor,
    pub(crate) label: Option<Point>,
    pub(crate) clip: Option<usize>,
}

/// Where an edge meets its node, as an offset from the centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Anchor {
    Aim(Point),
    Level(Point),
    Exact { at: Point, side: Side },
}

impl Anchor {
    pub(crate) fn offset(self) -> Point {
        match self {
            Self::Aim(at) | Self::Level(at) | Self::Exact { at, .. } => at,
        }
    }

    pub(crate) fn side(self) -> Option<Side> {
        match self {
            Self::Aim(_) | Self::Level(_) => None,
            Self::Exact { side, .. } => Some(side),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Group {
    pub(crate) kind: RankKind,
    pub(crate) bodies: Vec<usize>,
}

impl Problem {
    /// The frames around `frame`, itself first.
    pub(crate) fn lineage(&self, frame: Option<usize>) -> impl Iterator<Item = usize> + '_ {
        lineage(&self.frames, frame)
    }
}

pub(crate) fn lineage(frames: &[Frame], frame: Option<usize>) -> impl Iterator<Item = usize> + '_ {
    std::iter::successors(frame, |&inner| frames[inner].parent)
}
