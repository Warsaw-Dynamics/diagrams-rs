//! Arrows as they are collected, joined and drawn.
//! Translated from PlantUML MIT activitydiagram3/ftile/Snake, Worm. Copyright 2009-2024 Arnaud Roques.
use super::{
    canvas::Mark,
    model::Stroke as Kind,
    worm::{Direction, Merge, Shift, is_same, join_points, list_directions, straighten},
};
use crate::{
    klimt::Paint,
    scene::{Color, Point, Stroke},
    style::{Alignment, Style, is_transparent},
    text::Label,
};

/// One of the lines that make up an arrow.
#[derive(Clone, Copy, Debug)]
pub(super) struct Strand {
    pub color: Color,
    pub head: Color,
    pub stroke: Kind,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum TagPlace {
    /// To the right of the first line, or on a side of the bend after it.
    Beside(Alignment),
    Middle,
    Bottom,
}

#[derive(Clone, Debug)]
pub(super) struct Tag {
    pub label: Label,
    pub place: TagPlace,
}

/// How wide arrow heads are drawn, and what all arrows share.
pub(super) struct ArrowLook {
    pub style: Style,
    pub heads: HeadShape,
    /// Between the lines of an arrow in several colours.
    pub separation: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeadShape {
    Notched,
    Triangle,
}

/// Whether the compression sees the head of an arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeadRoom {
    Kept,
    Squeezed,
}

#[derive(Clone, Debug)]
pub(super) struct Snake {
    pub points: Vec<Point>,
    pub strands: Vec<Strand>,
    pub start: Option<Direction>,
    pub end: Option<Direction>,
    pub tags: Vec<Tag>,
    pub merge: Merge,
    /// The first line in this direction has a head in its middle.
    pub emphasis: Option<Direction>,
    pub room: HeadRoom,
}

impl Snake {
    pub fn new(strands: &[Strand], points: impl IntoIterator<Item = Point>) -> Self {
        Self {
            points: join_points(points),
            strands: strands.to_vec(),
            start: None,
            end: None,
            tags: Vec::new(),
            merge: Merge::Full,
            emphasis: None,
            room: HeadRoom::Kept,
        }
    }

    /// The same arrow on another way.
    pub fn through(self, points: impl IntoIterator<Item = Point>) -> Self {
        Self {
            points: join_points(points),
            ..self
        }
    }

    pub fn to(self, end: Direction) -> Self {
        Self {
            end: Some(end),
            ..self
        }
    }

    pub fn merging(self, merge: Merge) -> Self {
        Self { merge, ..self }
    }

    pub fn emphasized(self, way: Direction) -> Self {
        Self {
            emphasis: Some(way),
            ..self
        }
    }

    pub fn squeezed(self) -> Self {
        Self {
            room: HeadRoom::Squeezed,
            ..self
        }
    }

    pub fn tagged(mut self, label: Option<&Label>, place: TagPlace) -> Self {
        self.tags.extend(label.map(|label| Tag {
            label: label.clone(),
            place,
        }));
        self
    }

    pub fn translated(mut self, by: Point) -> Self {
        for point in &mut self.points {
            *point = point.translated(by);
        }
        self
    }

    pub fn find_right(&self) -> f64 {
        let ends = self.points.iter().map(|point| point.x);
        let texts = self
            .tags
            .iter()
            .map(|tag| self.place_tag(tag).x + tag.label.width);
        ends.chain(texts).fold(f64::NEG_INFINITY, f64::max)
    }

    fn has_text(&self) -> bool {
        self.tags
            .iter()
            .any(|tag| tag.label.width != 0. || tag.label.height != 0.)
    }

    fn ends(&self) -> Option<(Point, Point)> {
        self.points
            .first()
            .copied()
            .zip(self.points.last().copied())
    }

    /// This arrow and `other` as one, where one goes on from the end of the other.
    pub fn join(&self, other: &Self) -> Option<Self> {
        let merge = self.merge.max(other.merge);
        let (own, others) = (self.ends()?, other.ends()?);
        if merge == Merge::Never || other.has_text() {
            return None;
        }
        if is_same(own.1, others.0) {
            return Some(self.followed_by(other, merge));
        }
        let is_after = is_same(own.0, others.1) && !self.has_text();
        is_after.then(|| other.followed_by(self, merge))
    }

    fn followed_by(&self, other: &Self, merge: Merge) -> Self {
        let points = join_points(self.points.iter().chain(&other.points).copied());
        Self {
            points: straighten(points, merge),
            strands: self.strands.clone(),
            start: self.start.or(other.start),
            end: other.end.or(self.end),
            tags: self.tags.iter().chain(&other.tags).cloned().collect(),
            merge,
            emphasis: self.emphasis.or(other.emphasis),
            room: HeadRoom::Kept,
        }
    }

    /// Whether `other` goes on where this one ends, so that no head is needed there.
    pub fn runs_into(&self, other: &Self) -> bool {
        let is_level = matches!(other.points[..], [from, to] if from.y == to.y);
        let can_touch = other.merge == Merge::Full && !is_level;
        let ends = self.ends().zip(other.ends());
        can_touch && ends.is_some_and(|(own, others)| is_same(own.1, others.0))
    }

    pub fn draw(&self, look: &ArrowLook) -> Vec<Mark> {
        if self.points.len() < 2 {
            return Vec::new();
        }
        if self.strands.len() > 1 {
            return self.draw_bundle(look);
        }
        let marks = self
            .strands
            .iter()
            .flat_map(|strand| self.draw_strand(&self.points, (*strand, 1.5), look));
        marks.chain(self.draw_tags(0.)).collect()
    }

    fn draw_bundle(&self, look: &ArrowLook) -> Vec<Mark> {
        let count = self.strands.len();
        let shift = Shift::new(&self.points, 2. + look.separation);
        let mut strands = self.strands.clone();
        if shift.is_leftward() {
            strands.reverse();
        }
        let mut points = shift.start(&self.points, count);
        let mut marks = Vec::new();
        for (index, strand) in strands.into_iter().enumerate() {
            let width = match (look.separation == 0., index + 1 == count) {
                (true, true) => 2.,
                (true, false) => 3.,
                _ => 1.5,
            };
            marks.extend(self.draw_strand(&points, (strand, width), look));
            points = shift.apply(&points);
        }
        marks.extend(self.draw_tags(shift.find_text_offset(count)));
        marks
    }

    fn draw_strand(
        &self,
        points: &[Point],
        (strand, width): (Strand, f64),
        look: &ArrowLook,
    ) -> Vec<Mark> {
        if strand.stroke == Kind::Hidden {
            return Vec::new();
        }
        let stroke = find_stroke(strand, width, &look.style);
        let mut emphasis = self.emphasis;
        let mut marks = Vec::new();
        for ends in points.windows(2) {
            let way = Direction::between(ends[0], ends[1]);
            if let Some(way) = emphasis.filter(|_| emphasis == way) {
                let middle = Point::new((ends[0].x + ends[1].x) / 2., (ends[0].y + ends[1].y) / 2.);
                let paint = Paint {
                    fill: show(strand.color).map(Into::into),
                    stroke: stroke.clone(),
                };
                marks.push(draw_head(middle, way, (look.heads, paint)));
                emphasis = None;
            }
            marks.push(Mark::line(ends[0], ends[1], stroke.clone()));
        }
        marks.extend(self.draw_ends(points, strand.head, look.heads));
        marks
    }

    fn draw_ends(&self, points: &[Point], color: Color, heads: HeadShape) -> Vec<Mark> {
        let stroke = show(color).map(|color| Stroke::solid(color, 1.));
        let paint = Paint {
            fill: show(color).map(Into::into),
            stroke,
        };
        let ends = [(self.start, points.first()), (self.end, points.last())];
        let ends = ends.into_iter().filter_map(|(way, at)| way.zip(at));
        let marks = ends.map(|(way, at)| draw_head(*at, way, (heads, paint.clone())));
        marks
            .map(|mark| match self.room {
                HeadRoom::Kept => mark,
                HeadRoom::Squeezed => mark.squeezed(),
            })
            .collect()
    }

    fn draw_tags(&self, offset: f64) -> Vec<Mark> {
        let place = |tag: &Tag| {
            let at = self.place_tag(tag);
            Mark::list_text(Point::new(at.x + offset, at.y), &tag.label)
        };
        self.tags.iter().flat_map(place).collect()
    }

    fn place_tag(&self, tag: &Tag) -> Point {
        let [first, second, rest @ ..] = &self.points[..] else {
            return Point::default();
        };
        let (width, height) = (tag.label.width, tag.label.height);
        let ways = list_directions(&self.points);
        let left = self
            .points
            .iter()
            .map(|point| point.x)
            .fold(f64::INFINITY, f64::min);
        let bottom = self
            .points
            .iter()
            .map(|point| point.y)
            .fold(f64::NEG_INFINITY, f64::max);
        let last = rest.last().unwrap_or(second);
        let beside = |x: f64, to: f64| Point::new(x, (first.y + to) / 2. - height / 2.);
        use Direction::{Down, Left, Right};
        match (tag.place, &ways[..], rest) {
            (TagPlace::Bottom, ..) => Point::new(left, bottom),
            (TagPlace::Middle, ..) => Point::new(left, (first.y + last.y - 10.) / 2. - height / 2.),
            (TagPlace::Beside(Alignment::Center), [Down, Left | Right, Down, ..], [third, ..]) => {
                beside((second.x + third.x) / 2. - width / 2., second.y)
            }
            (TagPlace::Beside(Alignment::Right), [Down, Left | Right, Down, ..], _) => {
                beside(first.x.max(second.x) - width - 4., second.y)
            }
            (_, [Right, Down], [third, ..]) => beside(first.x.max(second.x), third.y),
            (_, [Left, Down], [third, ..]) => beside(first.x.min(second.x), third.y),
            _ => beside(first.x.max(second.x) + 4., second.y),
        }
    }
}

fn show(color: Color) -> Option<Color> {
    Some(color).filter(|color| !is_transparent(*color))
}

fn find_stroke(strand: Strand, width: f64, style: &Style) -> Option<Stroke> {
    let (width, dash) = match strand.stroke {
        Kind::Bold => (2., Vec::new()),
        Kind::Dashed => (width, vec![7., 7.]),
        Kind::Dotted => (width, vec![1., 3.]),
        Kind::Normal | Kind::Hidden => (style.line_thickness, style.line_style.to_vec()),
    };
    show(strand.color).map(|color| Stroke::solid(color, width).with_dash(dash))
}

pub(super) fn draw_head(at: Point, way: Direction, (shape, paint): (HeadShape, Paint)) -> Mark {
    const LENGTH: f64 = 10.;
    const HALF: f64 = 4.;
    const NOTCH: f64 = 4.;
    let notch = (shape == HeadShape::Notched).then_some((LENGTH - NOTCH, 0.));
    let corners = [(LENGTH, -HALF), (0., 0.), (LENGTH, HALF)]
        .into_iter()
        .chain(notch);
    let points = corners.map(|(back, side)| match way {
        Direction::Up => Point::new(at.x + side, at.y + back),
        Direction::Down => Point::new(at.x + side, at.y - back),
        Direction::Left => Point::new(at.x + back, at.y + side),
        Direction::Right => Point::new(at.x - back, at.y + side),
    });
    Mark::polygon(at, &points.collect::<Vec<_>>(), paint)
}
