//! Shapes in the colours of a style, and text whose height is that of its ink.
use crate::{
    RenderError,
    display::{resolve_label, visit_label},
    graphs::block::Block,
    kit::{
        line::{read_paint, restyle},
        skin::Skin,
    },
    klimt::as_java_does,
    scene::{self as display, Brush, Color, Path, RectShape, Stroke, TextRun, Turn},
    sketch::{Element, Point, Rect, Scene, Shape},
    style::{Style, color, is_transparent},
    text::{Context, Label, Look},
};

/// What a style paints inside an outline; `None` when that is transparent.
pub(crate) fn fill_of(style: &Style) -> Option<Brush> {
    Some(style.background.clone()).filter(is_visible)
}

pub(crate) fn is_visible(brush: &Brush) -> bool {
    !matches!(brush, Brush::Solid(color) if is_transparent(*color))
}

pub(crate) fn stroke_of(style: &Style) -> Option<Stroke> {
    let visible = !is_transparent(style.line_color) && style.line_thickness > 0.;
    visible.then(|| {
        Stroke::solid(style.line_color, style.line_thickness).with_dash(style.line_style.to_vec())
    })
}

pub(crate) const fn area(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// The outline and the inside of `style`.
pub(crate) fn look_of(style: &Style) -> display::Style {
    display::Style {
        fill: fill_of(style),
        stroke: stroke_of(style),
    }
}

/// A box with the corners of `style`.
pub(crate) fn styled_box(bounds: Rect, style: &Style) -> Shape {
    draw_box(bounds, style.round_corner / 2., look_of(style))
}

pub(crate) fn draw_box(bounds: Rect, radius: f64, style: display::Style) -> Shape {
    let largest = bounds.width.min(bounds.height).max(0.) / 2.;
    Shape::Drawn(display::Shape::Rect(RectShape {
        bounds,
        radius: radius.clamp(0., largest),
        style,
    }))
}

pub(crate) fn fill_box(bounds: Rect, brush: impl Into<Brush>) -> Shape {
    draw_box(bounds, 0., display::Style::filled(brush))
}

pub(crate) fn draw_line(points: &[Point], stroke: Stroke) -> Shape {
    let style = display::Style::stroked(stroke);
    Shape::Drawn(display::Shape::Path(Path::polyline(points, style)))
}

pub(crate) fn draw_polygon(points: &[Point], style: display::Style) -> Shape {
    Shape::Drawn(display::Shape::Path(Path::polygon(points, style)))
}

pub(crate) fn draw_ellipse(bounds: Rect, style: display::Style) -> Shape {
    Shape::Drawn(display::Shape::Ellipse { bounds, style })
}

/// Black or white, whichever is readable on `background`.
pub(crate) fn contrast(background: Color) -> Color {
    let [red, green, blue] = [background.red, background.green, background.blue].map(f64::from);
    let light = 0.299 * red + 0.587 * green + 0.114 * blue;
    if light > 128. {
        Color::BLACK
    } else {
        Color::WHITE
    }
}

/// The colour `percent` of the way from `from` to `to`.
pub(crate) fn mix(from: Color, to: Color, percent: f64) -> Color {
    let part = |from: u8, to: u8| {
        let value = f64::from(from) + (f64::from(to) - f64::from(from)) * percent / 100.;
        value.round().clamp(0., 255.) as u8
    };
    Color {
        red: part(from.red, to.red),
        green: part(from.green, to.green),
        blue: part(from.blue, to.blue),
        alpha: part(from.alpha, to.alpha),
    }
}

/// Measured rich text.
#[derive(Clone, Debug)]
pub(crate) struct Words {
    label: Label,
    pub width: f64,
    pub height: f64,
}

impl Words {
    /// Text that breaks the rules of rich text is taken literally.
    pub fn measure(
        context: &mut Context<'_>,
        text: &str,
        style: &Style,
    ) -> Result<Self, RenderError> {
        Self::set(
            context,
            text,
            &Look::tight(style.font.clone()).ruled(style.line_color),
        )
    }

    fn set(context: &mut Context<'_>, text: &str, look: &Look) -> Result<Self, RenderError> {
        let mut look = look.clone();
        look.base.font = as_java_does(&look.base.font);
        let look = &look;
        let label = match context.text(text, look) {
            Err(RenderError::InvalidSource(_) | RenderError::UnsupportedFeature(_)) => {
                context.text(&escape(&text.replace("\\n", "\n")), look)?
            }
            label => label?,
        };
        Ok(Self {
            width: label.width,
            height: label.height,
            label,
        })
    }

    /// Lets horizontal rules reach this far beyond the text on both sides.
    pub fn stretched(&self, left: f64, right: f64) -> Self {
        Self {
            label: self.label.stretched(left, right),
            ..*self
        }
    }

    /// How far the first line reaches below its baseline.
    pub fn descent(&self) -> f64 {
        self.label
            .lines
            .first()
            .map_or(0., |line| line.height - line.baseline)
    }

    /// The text on its own, with its top left corner at the origin.
    pub fn block(&self) -> Block {
        Block::space(self.width, self.height)
            .with(resolve_label(crate::scene::Point::new(0., 0.), &self.label))
    }

    pub fn with_height(self, height: f64) -> Self {
        Self { height, ..self }
    }

    /// The text with its top left corner at `at`.
    pub fn at(&self, at: Point) -> Shape {
        Shape::Text(at, self.label.clone())
    }

    /// The text along an upright line, with the start of its baseline at `at`: `UText.withOrientation`.
    pub fn turned(&self, at: Point, turn: Turn) -> Vec<Shape> {
        let mut shapes = Vec::new();
        visit_label(Point::new(0., 0.), &self.label, &mut |shape, _| {
            let display::Shape::Text(run) = shape else {
                return;
            };
            let along = match turn {
                Turn::None => Point::new(run.origin.x, 0.),
                Turn::Up => Point::new(0., -run.origin.x),
                Turn::Down => Point::new(0., run.origin.x),
            };
            shapes.push(Shape::Drawn(display::Shape::Text(TextRun {
                origin: at.translated(along),
                turn,
                ..run.clone()
            })));
        });
        shapes
    }

    /// The text in the middle of `area`.
    pub fn centered(&self, area: Rect) -> Shape {
        self.at(Point::new(
            area.x + (area.width - self.width) / 2.,
            area.y + (area.height - self.height) / 2.,
        ))
    }
}

/// Characters that begin a mark of rich text and that `~` can hide.
const MARKS: &str = "*_/-\"<[#";

/// Turns every mark into plain text.
pub(crate) fn escape(text: &str) -> String {
    text.split('\n')
        .map(escape_line)
        .collect::<Vec<_>>()
        .join("\n")
}

fn escape_line(line: &str) -> String {
    // A tag that does nothing hides what the line begins with.
    let shield = if line.trim_start().starts_with(['|', '=', '.']) {
        "<text:>"
    } else {
        ""
    };
    let marks = line
        .chars()
        .flat_map(|ch| [MARKS.contains(ch).then_some('~'), Some(ch)]);
    shield.chars().chain(marks.flatten()).collect()
}

/// A picture in the making: the text measurer, the styles and what is drawn so far.
pub(crate) struct Sketch<'c, 'b> {
    pub context: &'c mut Context<'b>,
    pub skin: Skin,
    pub scene: Scene,
}

impl<'c, 'b> Sketch<'c, 'b> {
    pub fn new(context: &'c mut Context<'b>, skin: Skin) -> Self {
        Self {
            context,
            skin,
            scene: Scene::new(),
        }
    }

    pub fn words(&mut self, text: &str, style: &Style) -> Result<Words, RenderError> {
        Words::measure(self.context, text, style)
    }

    /// Words in which nothing is markup.
    pub fn plain_words(&mut self, text: &str, style: &Style) -> Result<Words, RenderError> {
        self.words(&escape(&text.replace('\\', "\\\\")), style)
    }

    /// Words broken into lines no longer than the maximum width of `style`.
    pub fn wrapped_words(&mut self, text: &str, style: &Style) -> Result<Words, RenderError> {
        let look = Look::tight(style.font.clone())
            .ruled(style.line_color)
            .wrapped(style.maximum_width)
            .on(style.align);
        Words::set(self.context, text, &look)
    }

    pub fn color(&self, name: &str) -> Option<Color> {
        color::parse(name, self.context.budget.color_scheme())
    }

    pub fn brush(&self, name: &str) -> Option<Brush> {
        color::parse_brush(name, self.context.budget.color_scheme())
    }

    /// `style` with the colours of `paint`, such as `#gold;line:red`; unknown ones change nothing.
    pub fn repaint(&self, style: &Style, paint: Option<&str>) -> Style {
        let paint = paint.map(read_paint).unwrap_or_default();
        let color = |name: &str| self.color(name);
        let restyled = restyle(style, paint.line.and_then(color), paint.look);
        let back = paint.back.and_then(|name| self.brush(name));
        Style {
            background: back.unwrap_or(restyled.background),
            ..restyled
        }
    }

    /// Adds an element without a name.
    pub fn add(&mut self, kind: &'static str, shapes: Vec<Shape>) -> Result<(), RenderError> {
        self.add_element(Element {
            shapes,
            ..Element::new("", kind)
        })
    }

    /// Adds `element`, if it has shapes; without an id it is called by its kind and position.
    pub fn add_element(&mut self, element: Element) -> Result<(), RenderError> {
        if element.shapes.is_empty() {
            return Ok(());
        }
        self.context.budget.item()?;
        let id = match element.id.as_str() {
            "" => format!("{}-{}", element.kind, self.scene.elements.len()),
            _ => element.id.clone(),
        };
        self.scene
            .push(Element { id, ..element }, self.context.budget)
    }
}

/// How much wider and higher a note is than its text.
pub(crate) const NOTE_MARGIN: (f64, f64) = (21., 10.);
pub(crate) const NOTE_FOLD: f64 = 10.;

/// A sheet with a folded corner around `words`, its top left corner at `at`.
pub(crate) fn draw_note(at: Point, words: &Words, style: &Style) -> Vec<Shape> {
    let (width, height) = (words.width + NOTE_MARGIN.0, words.height + NOTE_MARGIN.1);
    let point = |x: f64, y: f64| Point::new(at.x + x, at.y + y);
    let look = look_of(style);
    let fold = [
        point(width - NOTE_FOLD, 0.),
        point(width - NOTE_FOLD, NOTE_FOLD),
        point(width, NOTE_FOLD),
    ];
    let sheet = [
        point(0., 0.),
        point(0., height),
        point(width, height),
        fold[2],
        fold[0],
    ];
    // Both go back to their start by themselves: the original draws paths.
    let outline =
        |corners: &[Point]| draw_polygon(&[corners, &corners[..1]].concat(), look.clone());
    vec![outline(&sheet), outline(&fold), words.at(point(6., 5.))]
}
