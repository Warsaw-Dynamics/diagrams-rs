//! Drawings with the bounds PlantUML gives them, from which it derives the size of a page and of nested parts.
//! Translated from PlantUML MIT klimt/drawing/LimitFinder, klimt/geom/MinMax and klimt/shape/TextBlock*.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    budget::Budget,
    creole::MONOSPACED,
    display::visit_label,
    sketch::{Element, Point, Rect, Shape},
    style::{Alignment, Font, Style, setting::Edges},
    text::{Context, Label, Look, MeasuredLine},
};
use crate::{
    RenderError,
    scene::{self as display, Path, RectShape, Segment, Stroke},
};

/// The fill and outline of a shape.
pub(super) type Paint = display::Style;

/// What Java's SansSerif is on most systems without the fonts of Microsoft comes first: all sizes follow from it.
const SANS: &str = "Noto Sans, Arial, Liberation Sans, DejaVu Sans, sans-serif";

pub(super) const SERIF: &str = "Noto Serif, Times New Roman, Liberation Serif, DejaVu Serif, serif";

/// The names that Java has a monospaced font for on every system.
const MONOSPACED_NAMES: [&str; 4] = ["monospaced", "courier", "dialoginput", "dejavu sans mono"];
/// These have shapes of their own on most systems.
const KNOWN_NAMES: [&str; 4] = [
    "dejavu sans",
    "liberation sans",
    "liberation mono",
    "ubuntu",
];

/// The font whose sizes PlantUML would use for `font`: Java takes its usual one for names that it does not know,
/// `monospace` among them, and the first of several names.
pub(super) fn as_java_does(font: &Font) -> Font {
    if [SANS, SERIF, MONOSPACED].contains(&font.family.as_ref()) {
        return font.clone();
    }
    let wished = font
        .family
        .split(',')
        .next()
        .unwrap_or_default()
        .trim_matches([' ', '"', '\'']);
    let name = wished.to_ascii_lowercase();
    let family = match name.as_str() {
        "" | "sansserif" | "sans-serif" | "monospace" => SANS.to_owned(),
        name if MONOSPACED_NAMES.contains(&name) => MONOSPACED.to_owned(),
        "serif" => SERIF.to_owned(),
        name if KNOWN_NAMES.contains(&name) => wished.to_owned(),
        _ => format!("{wished}, {SANS}"),
    };
    Font {
        family: family.into(),
        ..font.clone()
    }
}

/// PlantUML's `MinMax`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Limits {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Limits {
    pub const NONE: Self = Self {
        min_x: f64::INFINITY,
        min_y: f64::INFINITY,
        max_x: f64::NEG_INFINITY,
        max_y: f64::NEG_INFINITY,
    };
    pub const ZERO: Self = Self {
        min_x: 0.,
        min_y: 0.,
        max_x: 0.,
        max_y: 0.,
    };

    pub const fn of_size(width: f64, height: f64) -> Self {
        Self {
            min_x: 0.,
            min_y: 0.,
            max_x: width,
            max_y: height,
        }
    }

    pub fn with_point(self, x: f64, y: f64) -> Self {
        Self {
            min_x: self.min_x.min(x),
            min_y: self.min_y.min(y),
            max_x: self.max_x.max(x),
            max_y: self.max_y.max(y),
        }
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    pub fn translated(self, by: Point) -> Self {
        Self {
            min_x: self.min_x + by.x,
            min_y: self.min_y + by.y,
            max_x: self.max_x + by.x,
            max_y: self.max_y + by.y,
        }
    }

    pub fn is_none(self) -> bool {
        self.min_x > self.max_x
    }

    pub fn or_zero(self) -> Self {
        if self.is_none() { Self::ZERO } else { self }
    }

    pub fn width(self) -> f64 {
        self.max_x - self.min_x
    }

    pub fn height(self) -> f64 {
        self.max_y - self.min_y
    }
}

/// The bounds PlantUML takes for a shape of ours. Rectangles count without their last pixel, polygons with ten more
/// on both sides.
pub(super) fn find_limits(shape: &Shape) -> Limits {
    match shape {
        Shape::Rect(bounds, _, _) => limit_rect(*bounds),
        Shape::Ellipse(bounds, _) => limit_ellipse(*bounds),
        Shape::Line(points, _) => limit_points(points),
        Shape::Polygon(points, _) => limit_polygon(points),
        Shape::Text(at, label) => limit_label(*at, label),
        Shape::Drawn(shape) => limit_drawn(shape),
    }
}

fn limit_drawn(shape: &display::Shape) -> Limits {
    match shape {
        display::Shape::Rect(rect) => limit_rect(rect.bounds),
        display::Shape::Ellipse { bounds, .. } => limit_ellipse(*bounds),
        display::Shape::Image(image) => limit_ellipse(image.bounds),
        display::Shape::Text(run) => {
            let height = run.metrics.ascent + run.metrics.descent;
            let bottom = run.origin.y + 1.5;
            Limits::NONE
                .with_point(run.origin.x, bottom - height)
                .with_point(run.origin.x + run.metrics.advance, bottom)
        }
        display::Shape::Path(path) => match read_polygon(&path.segments) {
            Some(points) => limit_polygon(&points),
            None => path.bounds().map_or(Limits::NONE, |bounds| {
                Limits::NONE
                    .with_point(bounds.x, bounds.y)
                    .with_point(bounds.right(), bounds.bottom())
            }),
        },
    }
}

fn limit_rect(bounds: Rect) -> Limits {
    Limits::NONE
        .with_point(bounds.x - 1., bounds.y - 1.)
        .with_point(bounds.right() - 1., bounds.bottom() - 1.)
}

fn limit_ellipse(bounds: Rect) -> Limits {
    Limits::NONE
        .with_point(bounds.x, bounds.y)
        .with_point(bounds.right() - 1., bounds.bottom() - 1.)
}

fn limit_points(points: &[Point]) -> Limits {
    points.iter().fold(Limits::NONE, |limits, point| {
        limits.with_point(point.x, point.y)
    })
}

/// The corners of a polygon without its first one again at the end: a hand draws those that have it as paths.
pub(super) fn drop_return(points: &[Point]) -> &[Point] {
    match points {
        [first, corners @ .., last] if first == last => &points[..=corners.len()],
        _ => points,
    }
}

fn limit_polygon(points: &[Point]) -> Limits {
    const HACK_X_FOR_POLYGON: f64 = 10.;
    let limits = limit_points(points);
    Limits {
        min_x: limits.min_x - HACK_X_FOR_POLYGON,
        max_x: limits.max_x + HACK_X_FOR_POLYGON,
        ..limits
    }
}

fn limit_label(at: Point, label: &Label) -> Limits {
    let mut limits = Limits::NONE;
    visit_label(at, label, &mut |shape, by| {
        limits = limits.union(limit_drawn(shape).translated(by))
    });
    let icons = label
        .lines
        .iter()
        .map(|line| limit_icons(at.x + line.x, line, limits));
    icons.fold(limits, Limits::union)
}

/// The room that icons keep at both sides counts, as far up and down as `limits`.
fn limit_icons(left: f64, line: &MeasuredLine, limits: Limits) -> Limits {
    let mut icons = Limits::NONE;
    let mut x = left;
    for run in &line.runs {
        let end = x + run.metrics.advance;
        if let Some([display::Shape::Path(_)]) = run.art.as_deref() {
            icons = icons
                .with_point(x, limits.min_y)
                .with_point(end, limits.max_y);
        }
        x = end;
    }
    icons
}

/// The corners of a closed outline of straight lines.
fn read_polygon(segments: &[Segment]) -> Option<Vec<Point>> {
    let [corners @ .., Segment::Close] = segments else {
        return None;
    };
    let corner = |segment: &Segment| match segment {
        Segment::MoveTo(point) | Segment::LineTo(point) => Some(*point),
        _ => None,
    };
    corners.iter().map(corner).collect()
}

/// Shapes and the bounds PlantUML would find for them.
#[derive(Clone, Debug)]
pub(super) struct Drawing {
    pub shapes: Vec<Shape>,
    pub limits: Limits,
}

impl Default for Drawing {
    fn default() -> Self {
        Self {
            shapes: Vec::new(),
            limits: Limits::NONE,
        }
    }
}

impl Drawing {
    /// Adds any shape with the bounds of [`find_limits`].
    pub fn push(&mut self, shape: Shape) {
        self.limits = self.limits.union(find_limits(&shape));
        self.shapes.push(shape);
    }

    /// `corner` is a diameter, as in style sheets.
    pub fn rect(&mut self, bounds: Rect, corner: f64, style: Paint) {
        let largest = bounds.width.min(bounds.height).max(0.) / 2.;
        let bounds = Rect {
            width: bounds.width.max(0.),
            height: bounds.height.max(0.),
            ..bounds
        };
        let radius = (corner / 2.).clamp(0., largest);
        self.push(Shape::Drawn(display::Shape::Rect(RectShape {
            bounds,
            radius,
            style,
        })));
    }

    pub fn ellipse(&mut self, bounds: Rect, style: Paint) {
        self.push(Shape::Drawn(display::Shape::Ellipse { bounds, style }));
    }

    pub fn circle(&mut self, center: Point, radius: f64, style: Paint) {
        let corner = Point::new(center.x - radius, center.y - radius);
        self.ellipse(Rect::new(corner, 2. * radius, 2. * radius), style);
    }

    /// A line, or several that follow each other.
    pub fn line(&mut self, points: &[Point], stroke: Option<Stroke>) {
        let style = Paint { fill: None, stroke };
        self.push(Shape::Drawn(display::Shape::Path(Path::polyline(
            points, style,
        ))));
    }

    pub fn polygon(&mut self, points: &[Point], style: Paint) {
        self.push(Shape::Drawn(display::Shape::Path(Path::polygon(
            drop_return(points),
            style,
        ))));
    }

    /// Unlike a polygon, a path has no extra width in PlantUML even when it is closed and straight.
    pub fn path(&mut self, segments: Vec<Segment>, style: Paint) {
        let path = Path { segments, style };
        let limits = path.bounds().map_or(Limits::NONE, |bounds| {
            Limits::NONE
                .with_point(bounds.x, bounds.y)
                .with_point(bounds.right(), bounds.bottom())
        });
        self.limits = self.limits.union(limits);
        self.shapes.push(Shape::Drawn(display::Shape::Path(path)));
    }

    /// Text with its top left corner at `at`.
    pub fn text(&mut self, at: Point, label: &Label) {
        self.push(Shape::Text(at, label.clone()));
    }

    /// Takes room without painting: PlantUML's `UEmpty`.
    pub fn space(&mut self, bounds: Rect) {
        self.limits = self
            .limits
            .with_point(bounds.x, bounds.y)
            .with_point(bounds.right(), bounds.bottom());
    }

    pub fn add(&mut self, other: Self, at: Point) {
        self.limits = self.limits.union(other.limits.translated(at));
        self.shapes
            .extend(other.shapes.into_iter().map(|mut shape| {
                shape.translate(at);
                shape
            }));
    }
}

/// A drawing with the size it claims, which may differ from its bounds: PlantUML's `TextBlock`.
#[derive(Clone, Debug, Default)]
pub(super) struct TextBlock {
    pub drawing: Drawing,
    pub width: f64,
    pub height: f64,
}

impl TextBlock {
    pub fn empty(width: f64, height: f64) -> Self {
        Self {
            drawing: Drawing::default(),
            width,
            height,
        }
    }

    pub fn of_label(label: &Label) -> Self {
        let mut drawing = Drawing::default();
        drawing.text(Point::new(0., 0.), label);
        Self {
            drawing,
            width: label.width,
            height: label.height,
        }
    }

    /// `TextBlockMarged`: the space around counts for the bounds.
    pub fn with_margin(self, margin: Edges) -> Self {
        let (width, height) = (
            self.width + margin.left + margin.right,
            self.height + margin.top + margin.bottom,
        );
        let mut whole = Self::empty(width, height);
        if width > 0. {
            whole
                .drawing
                .space(Rect::new(Point::new(0., 0.), width, height));
            whole
                .drawing
                .add(self.drawing, Point::new(margin.left, margin.top));
        }
        whole
    }

    /// `TextBlockHorizontal`.
    pub fn beside(self, other: Self, place: f64) -> Self {
        let height = self.height.max(other.height);
        let mut whole = Self::empty(self.width + other.width, height);
        whole
            .drawing
            .add(self.drawing, Point::new(0., (height - self.height) * place));
        whole.drawing.add(
            other.drawing,
            Point::new(self.width, (height - other.height) * place),
        );
        whole
    }

    /// `TextBlockVertical`.
    pub fn above(self, other: Self, side: Alignment) -> Self {
        let width = self.width.max(other.width);
        let mut whole = Self::empty(width, self.height + other.height);
        whole.drawing.add(
            self.drawing,
            Point::new(place_beside(side, width - self.width), 0.),
        );
        whole.drawing.add(
            other.drawing,
            Point::new(place_beside(side, width - other.width), self.height),
        );
        whole
    }
}

/// The room left of something that is `spare` narrower than its place.
pub(super) fn place_beside(side: Alignment, spare: f64) -> f64 {
    match side {
        Alignment::Left => 0.,
        Alignment::Center => spare / 2.,
        Alignment::Right => spare,
    }
}

/// Rich text in the font, alignment and maximum width of `style`.
pub(super) fn set_text(
    context: &mut Context<'_>,
    text: &str,
    style: &Style,
) -> Result<Label, RenderError> {
    let look = Look::tight(as_java_does(&style.font))
        .ruled(style.line_color)
        .on(style.align)
        .wrapped(style.maximum_width);
    context.text(text, &look)
}

/// Lines in `font` in which nothing is markup.
pub(super) fn set_literal(
    context: &mut Context<'_>,
    text: &str,
    font: &Font,
) -> Result<Label, RenderError> {
    let text = super::kit::draw::escape(&text.replace('\\', "\\\\"));
    context.text(&text, &Look::tight(as_java_does(font)))
}

/// `Style.createTextBlockBordered`: text in the box that `style` describes, with its margin.
pub(super) fn set_bordered(
    context: &mut Context<'_>,
    text: &str,
    style: &Style,
) -> Result<TextBlock, RenderError> {
    let label = set_text(context, text, style)?;
    Ok(surround(&label, style).with_margin(style.margin))
}

/// `TextBlockBordered`: one pixel larger than its box.
pub(super) fn surround(label: &Label, style: &Style) -> TextBlock {
    let Edges {
        top,
        right,
        bottom,
        left,
    } = style.padding;
    let (width, height) = (label.width + left + right, label.height + top + bottom);
    let mut block = TextBlock::empty(width + 1., height + 1.);
    let paint = super::draw::paint(style);
    if paint.fill.is_some() || paint.stroke.is_some() {
        block.drawing.rect(
            Rect::new(Point::new(0., 0.), width, height),
            style.round_corner,
            paint,
        );
    }
    block
        .drawing
        .text(Point::new(left, top), &label.stretched(left, right));
    block
}

/// The bounds of everything in `elements`.
pub(super) fn find_element_limits(
    elements: &[Element],
    budget: &mut Budget,
) -> Result<Limits, RenderError> {
    let mut limits = Limits::NONE;
    for shape in elements.iter().flat_map(|element| &element.shapes) {
        budget.charge(shape.weight())?;
        limits = limits.union(find_limits(shape));
    }
    Ok(limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_bound_shapes_as_plantuml_does() {
        // given
        let bounds = Rect::new(Point::new(10., 20.), 30., 40.);
        let mut drawing = Drawing::default();
        // when
        drawing.rect(bounds, 0., Paint::default());
        let rect = drawing.limits;
        drawing.polygon(
            &[
                Point::new(5., 20.),
                Point::new(45., 20.),
                Point::new(5., 30.),
            ],
            Paint::default(),
        );
        // then
        assert_eq!(
            rect,
            Limits {
                min_x: 9.,
                min_y: 19.,
                max_x: 39.,
                max_y: 59.
            }
        );
        assert_eq!(
            drawing.limits,
            Limits {
                min_x: -5.,
                min_y: 19.,
                max_x: 55.,
                max_y: 59.
            }
        );
    }

    #[test]
    fn should_count_a_margin_even_around_nothing() {
        // given
        let margin = Edges {
            top: 1.,
            right: 2.,
            bottom: 3.,
            left: 4.,
        };
        // when
        let block = TextBlock::empty(10., 10.).with_margin(margin);
        // then
        assert_eq!((block.width, block.height), (16., 14.));
        assert_eq!(block.drawing.limits, Limits::of_size(16., 14.));
    }
}

#[cfg(test)]
mod font_tests {
    use super::*;

    #[test]
    fn should_name_the_fonts_java_takes() {
        // given
        let cases = [
            ("", SANS),
            ("monospace", SANS),
            ("Courier", MONOSPACED),
            ("Serif", SERIF),
            ("'Ubuntu', Arial", "Ubuntu"),
            (
                "Verdana, Arial",
                "Verdana, Noto Sans, Arial, Liberation Sans, DejaVu Sans, sans-serif",
            ),
        ];
        for (family, expected) in cases {
            // when
            let once = as_java_does(&Font {
                family: family.into(),
                ..Font::default()
            });
            let twice = as_java_does(&once);
            // then
            assert_eq!(once.family.as_ref(), expected, "{family}");
            assert!(
                twice
                    .family
                    .starts_with(expected.split(',').next().unwrap()),
                "{family}"
            );
        }
    }
}
