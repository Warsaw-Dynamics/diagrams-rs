//! Drawings with a size, put together like type.
//! Based on PlantUML MIT TextBlockBordered, TextBlockMarged. Copyright 2009-2024 Arnaud Roques.
use super::rules::{Outline, Rule};
use crate::{
    scene::{Path, Point, Rect, RectShape, Segment, Shape, Style},
    style::Alignment,
};

/// Shapes in a box whose top left corner is the origin.
#[derive(Clone, Debug, Default)]
pub(crate) struct Block {
    pub width: f64,
    pub height: f64,
    pub shapes: Vec<Shape>,
    /// Lines from side to side, which still need their ends.
    pub(super) rules: Vec<Rule>,
}

impl Block {
    pub fn space(width: f64, height: f64) -> Self {
        Self {
            width,
            height,
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0. && self.height == 0.
    }

    pub fn at(self, x: f64, y: f64) -> impl Iterator<Item = Shape> {
        let offset = Point::new(x, y);
        let shapes = self.ruled().shapes.into_iter();
        shapes.map(move |shape| shape.translated(offset))
    }

    /// Draws the open lines from side to side of the block.
    pub fn ruled(self) -> Self {
        let width = self.width;
        self.ruled_in(Outline::Sides(0., width))
    }

    /// Draws the open lines as far as the outline reaches.
    pub(super) fn ruled_in(self, outline: Outline) -> Self {
        let rules = self.rules.into_iter().flat_map(|rule| rule.draw(outline));
        Self {
            shapes: self.shapes.into_iter().chain(rules).collect(),
            rules: Vec::new(),
            ..self
        }
    }

    /// Moves the contents, and gives the block another size.
    fn shifted(self, offset: Point, (width, height): (f64, f64)) -> Self {
        let shapes = self
            .shapes
            .into_iter()
            .map(|shape| shape.translated(offset));
        let rules = self.rules.into_iter().map(|rule| rule.translated(offset));
        Self {
            width,
            height,
            shapes: shapes.collect(),
            rules: rules.collect(),
        }
    }

    /// The block with space around it.
    pub fn padded(self, horizontal: f64, vertical: f64) -> Self {
        self.framed([vertical, horizontal, vertical, horizontal])
    }

    /// Space beside the block, if there is anything in it.
    pub fn padded_beside(self, margin: f64) -> Self {
        if self.is_empty() {
            return self;
        }
        self.padded(margin, 0.)
    }

    /// Space above, right, below and left.
    pub fn framed(self, [top, right, bottom, left]: [f64; 4]) -> Self {
        let size = (self.width + left + right, self.height + top + bottom);
        self.shifted(Point::new(left, top), size)
    }

    pub fn aligned(self, width: f64, side: Alignment) -> Self {
        let spare = (width - self.width).max(0.);
        let left = match side {
            Alignment::Left => 0.,
            Alignment::Center => spare / 2.,
            Alignment::Right => spare,
        };
        self.framed([0., spare - left, 0., left])
    }

    /// Blocks below each other.
    pub fn stack(blocks: Vec<Self>, side: Alignment) -> Self {
        let width = blocks.iter().map(|block| block.width).fold(0., f64::max);
        blocks
            .into_iter()
            .fold(Self::space(width, 0.), |mut whole, block| {
                let top = whole.height;
                whole.height += block.height;
                let block = block.aligned(width, side);
                let size = (width, block.height);
                let block = block.shifted(Point::new(0., top), size);
                whole.shapes.extend(block.shapes);
                whole.rules.extend(block.rules);
                whole
            })
    }

    /// Blocks beside each other, centred on one line.
    pub fn row(blocks: Vec<Self>) -> Self {
        let height = blocks.iter().map(|block| block.height).fold(0., f64::max);
        blocks
            .into_iter()
            .fold(Self::space(0., height), |mut whole, block| {
                let (left, top) = (whole.width, (height - block.height) / 2.);
                whole.width += block.width;
                whole.shapes.extend(block.at(left, top));
                whole
            })
    }

    /// Counts the whole block as drawn, with the space in it.
    pub fn measured(self) -> Self {
        if self.width == 0. {
            return self;
        }
        let size = (self.width, self.height);
        self.over([reserve((0., 0.), size)])
    }

    /// Adds shapes that do not change the size.
    pub fn with(self, shapes: impl IntoIterator<Item = Shape>) -> Self {
        Self {
            shapes: self.shapes.into_iter().chain(shapes).collect(),
            ..self
        }
    }

    /// Draws `shapes` behind the block.
    pub fn over(self, shapes: impl IntoIterator<Item = Shape>) -> Self {
        Self {
            shapes: shapes.into_iter().chain(self.shapes).collect(),
            ..self
        }
    }
}

pub(super) fn rect(x: f64, y: f64, (width, height): (f64, f64), style: Style) -> Shape {
    rounded((x, y), (width, height), (0., style))
}

pub(super) fn rounded(
    (x, y): (f64, f64),
    (width, height): (f64, f64),
    (radius, style): (f64, Style),
) -> Shape {
    let radius = radius.min(width / 2.).min(height / 2.).max(0.);
    Shape::Rect(RectShape {
        bounds: Rect::new(Point::new(x, y), width.max(0.), height.max(0.)),
        radius,
        style,
    })
}

pub(super) fn ellipse(x: f64, y: f64, (width, height): (f64, f64), style: Style) -> Shape {
    Shape::Ellipse {
        bounds: Rect::new(Point::new(x, y), width, height),
        style,
    }
}

pub(super) fn circle(centre: Point, radius: f64, style: Style) -> Shape {
    ellipse(
        centre.x - radius,
        centre.y - radius,
        (2. * radius, 2. * radius),
        style,
    )
}

pub(super) fn line(from: (f64, f64), to: (f64, f64), style: Style) -> Shape {
    open(&[from, to], style)
}

pub(super) fn open(points: &[(f64, f64)], style: Style) -> Shape {
    Shape::Path(Path::polyline(
        &as_points(points),
        Style {
            fill: None,
            ..style
        },
    ))
}

pub(super) fn closed(points: &[(f64, f64)], style: Style) -> Shape {
    Shape::Path(Path::polygon(&as_points(points), style))
}

fn as_points(points: &[(f64, f64)]) -> Vec<Point> {
    points.iter().map(|(x, y)| Point::new(*x, *y)).collect()
}

pub(super) fn path(segments: Vec<Segment>, style: Style) -> Shape {
    Shape::Path(Path { segments, style })
}

/// Nothing to see, but part of the drawing for whoever measures it.
pub(super) fn reserve((x, y): (f64, f64), (width, height): (f64, f64)) -> Shape {
    line((x, y), (x + width, y + height), Style::default())
}

pub(super) fn go(x: f64, y: f64) -> Segment {
    Segment::MoveTo(Point::new(x, y))
}

pub(super) fn to(x: f64, y: f64) -> Segment {
    Segment::LineTo(Point::new(x, y))
}

/// Which way an arc bends on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bend {
    Clockwise,
    Counterclockwise,
}

/// Part of a circle of this radius, at most half of it.
pub(super) fn arc(from: (f64, f64), end: (f64, f64), (radius, bend): (f64, Bend)) -> Segment {
    let chord = (end.0 - from.0, end.1 - from.1);
    let half = chord.0.hypot(chord.1) / 2.;
    let radius = radius.max(half);
    if half == 0. {
        return to(end.0, end.1);
    }
    let turn = if bend == Bend::Clockwise { 1. } else { -1. };
    let depth = (radius * radius - half * half).sqrt() / (2. * half) * turn;
    let centre = (
        (from.0 + end.0) / 2. - chord.1 * depth,
        (from.1 + end.1) / 2. + chord.0 * depth,
    );
    let pull = 4. / 3. * ((half / radius).asin() / 2.).tan() * turn;
    let along = |(x, y): (f64, f64)| (-(y - centre.1) * pull, (x - centre.0) * pull);
    let (out, back) = (along(from), along(end));
    curve(
        (from.0 + out.0, from.1 + out.1),
        (end.0 - back.0, end.1 - back.1),
        end,
    )
}

pub(super) fn curve(control1: (f64, f64), control2: (f64, f64), end: (f64, f64)) -> Segment {
    Segment::CubicTo {
        control1: Point::new(control1.0, control1.1),
        control2: Point::new(control2.0, control2.1),
        to: Point::new(end.0, end.1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_centre_blocks_in_a_stack() {
        // given
        let wide = Block::space(30., 10.);
        let narrow = Block::space(10., 5.).with([rect(0., 0., (10., 5.), Style::default())]);
        // when
        let stack = Block::stack(vec![wide, narrow], Alignment::Center);
        // then
        assert_eq!((stack.width, stack.height), (30., 15.));
        assert_eq!(
            stack.shapes[0].bounds().map(|bounds| (bounds.x, bounds.y)),
            Some((10., 10.))
        );
    }
}
