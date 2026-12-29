//! A resolved display list: everything a painter draws, in paint order, with nothing left to look up.
//!
//! Lengths are logical pixels with `y` pointing down. Later elements and later shapes cover earlier ones.

mod check;
mod geometry;
mod svg;

use std::sync::Arc;

/// A finished diagram, ready to paint, export or hit-test.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// The canvas, margins included; its origin may be negative.
    pub bounds: Rect,
    /// Painted over the whole of `bounds`; `None` is transparent.
    pub background: Option<Brush>,
    pub elements: Vec<Element>,
}

/// Shapes that belong to one thing in the source, such as a node, an edge or a title.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Element {
    /// Unique within the scene.
    pub id: String,
    /// What the element is, for example `sequence-message`.
    pub kind: String,
    /// The name in the source, or empty.
    pub name: String,
    /// The `id` of the element this one belongs to or starts at, or empty.
    pub owner: String,
    /// The `id` of the element an edge ends at, or empty.
    pub target: String,
    /// An address from the source, unchecked: the host decides whether to open it.
    pub link: Option<String>,
    pub tooltip: Option<String>,
    pub shapes: Vec<Shape>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Rect(RectShape),
    /// The ellipse that touches all four sides of `bounds`.
    Ellipse {
        bounds: Rect,
        style: Style,
    },
    Path(Path),
    Text(TextRun),
    Image(Image),
}

#[derive(Clone, Debug, PartialEq)]
pub struct RectShape {
    pub bounds: Rect,
    /// The radius of all four corners.
    pub radius: f64,
    pub style: Style,
}

/// One or more subpaths, each opened by `MoveTo`. Fills use the nonzero rule and close open subpaths.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    pub segments: Vec<Segment>,
    pub style: Style,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    MoveTo(Point),
    LineTo(Point),
    CubicTo {
        control1: Point,
        control2: Point,
        to: Point,
    },
    Close,
}

/// A single line of text in a single style.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    pub text: String,
    /// Where the baseline starts: its left end while the text is level. Turned text turns around it.
    pub origin: Point,
    pub font: Font,
    pub color: Color,
    pub underline: bool,
    pub strike: bool,
    /// The size the layout reserved.
    pub metrics: TextMetrics,
    pub fit: TextFit,
    pub turn: Turn,
}

/// What a painter does with a run that its font makes wider or narrower than the reserved advance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextFit {
    /// Scales it to the advance.
    #[default]
    Stretched,
    /// Leaves its size and puts its start, middle or end where that of the advance is.
    Start,
    Middle,
    End,
}

/// Which way a line of text runs, turned around its origin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    #[default]
    None,
    /// Upwards, a quarter to the left.
    Up,
    /// Downwards, a quarter to the right.
    Down,
}

/// The size of a line of text; both `ascent` and `descent` are positive distances from the baseline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextMetrics {
    pub advance: f64,
    pub ascent: f64,
    pub descent: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    /// Family names in order of preference; CSS generic names such as `sans-serif` may appear.
    pub families: Arc<[String]>,
    pub size: f64,
    /// CSS weight: 400 is regular, 700 is bold.
    pub weight: u16,
    pub italic: bool,
}

/// An encoded picture, stretched to `bounds`.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub bounds: Rect,
    pub format: ImageFormat,
    pub bytes: Arc<[u8]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Gif,
    Webp,
    Svg,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub fill: Option<Brush>,
    /// Painted over the fill, centred on the outline.
    pub stroke: Option<Stroke>,
}

/// An outline with butt caps and round joins.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub brush: Brush,
    pub width: f64,
    /// Alternating lengths of dashes and gaps; empty is a solid line.
    pub dash: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Brush {
    Solid(Color),
    Linear(LinearGradient),
}

/// A gradient along the line from `start` to `end`, given as fractions of the shape's bounds:
/// (0, 0) is the top left corner and (1, 1) the bottom right one.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    pub start: Point,
    pub end: Point,
    /// In increasing order of `offset`.
    pub stops: Vec<GradientStop>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    /// From 0 to 1.
    pub offset: f64,
    pub color: Color,
}

/// An sRGB colour with straight (not premultiplied) alpha.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Color {
    pub const BLACK: Self = Self::from_rgb(0x000000);
    pub const WHITE: Self = Self::from_rgb(0xffffff);

    /// An opaque colour from `0xRRGGBB`.
    pub const fn from_rgb(rgb: u32) -> Self {
        Self {
            red: (rgb >> 16) as u8,
            green: (rgb >> 8) as u8,
            blue: rgb as u8,
            alpha: 255,
        }
    }

    pub const fn with_alpha(self, alpha: u8) -> Self {
        Self { alpha, ..self }
    }
}

impl From<Color> for Brush {
    fn from(color: Color) -> Self {
        Self::Solid(color)
    }
}

impl Style {
    pub fn filled(brush: impl Into<Brush>) -> Self {
        Self {
            fill: Some(brush.into()),
            stroke: None,
        }
    }

    pub fn stroked(stroke: Stroke) -> Self {
        Self {
            fill: None,
            stroke: Some(stroke),
        }
    }

    /// Filled, with an edge of one pixel in the same paint.
    pub fn inked(brush: impl Into<Brush>) -> Self {
        let brush = brush.into();
        Self::filled(brush.clone()).with_stroke(Stroke::solid(brush, 1.))
    }

    pub fn with_stroke(self, stroke: Stroke) -> Self {
        Self {
            stroke: Some(stroke),
            ..self
        }
    }
}

impl Stroke {
    pub fn solid(brush: impl Into<Brush>, width: f64) -> Self {
        Self {
            brush: brush.into(),
            width,
            dash: Vec::new(),
        }
    }

    pub fn with_dash(self, dash: impl Into<Vec<f64>>) -> Self {
        Self {
            dash: dash.into(),
            ..self
        }
    }
}

impl Path {
    /// An open line through `points`.
    pub fn polyline(points: &[Point], style: Style) -> Self {
        Self {
            segments: line_segments(points).collect(),
            style,
        }
    }

    /// A closed outline through `points`.
    pub fn polygon(points: &[Point], style: Style) -> Self {
        Self {
            segments: line_segments(points).chain([Segment::Close]).collect(),
            style,
        }
    }
}

fn line_segments(points: &[Point]) -> impl Iterator<Item = Segment> + '_ {
    points.iter().enumerate().map(|(index, point)| match index {
        0 => Segment::MoveTo(*point),
        _ => Segment::LineTo(*point),
    })
}
