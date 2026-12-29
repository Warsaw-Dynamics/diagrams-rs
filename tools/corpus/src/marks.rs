//! What a picture shows, in painting order, read from our scenes and from the SVG of dot.
use diagram_scene::scene::{
    Brush, Color, Path, Rect, Scene, Segment, Shape, Style, TextFit, TextRun, Turn,
};
use resvg::usvg::roxmltree::{Document, Node};
use std::collections::HashMap;

pub type Place = (f64, f64);

/// The end of raised and lowered text, as parts of the font size: SVG leaves them to the viewer.
const RAISED: f64 = 1. / 3.;
const LOWERED: f64 = -0.2;

pub struct Drawing {
    pub size: (i64, i64),
    pub scale: f64,
    pub marks: Vec<Mark>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The even colour behind everything; its place is that of the page.
    Background,
    Polygon,
    Line,
    Curve,
    Ellipse,
    Text,
    /// Its place is the upper left corner and its radii are the size; an original's image may be smaller in one way.
    Image,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    None,
    Even(Paint),
    /// Places along the line with their colours.
    Linear(Vec<(f64, Paint)>),
    /// The colours at the focus and at the edge.
    Radial(Vec<Paint>),
}

/// Red, green, blue and alpha.
pub type Paint = [u8; 4];

#[derive(Clone, Debug)]
pub struct Mark {
    pub kind: Kind,
    /// How text lies at its place, and whether it reads upwards.
    pub anchor: Anchor,
    pub is_turned: bool,
    /// Corners or control points; for ellipses the centre; for text its anchor.
    /// The ends of a linear gradient follow.
    pub places: Vec<Place>,
    pub radii: Place,
    pub fill: Fill,
    pub line: Option<Paint>,
    pub width: f64,
    pub dash: Vec<f64>,
    pub text: String,
    /// Bold, italic, underlined and struck through.
    pub style: [bool; 4],
    pub font_size: f64,
}

impl Mark {
    fn new(kind: Kind, places: Vec<Place>) -> Self {
        Self {
            kind,
            anchor: Anchor::Middle,
            places,
            radii: (0., 0.),
            fill: Fill::None,
            line: None,
            width: 0.,
            dash: Vec::new(),
            text: String::new(),
            style: [false; 4],
            font_size: 0.,
            is_turned: false,
        }
    }

    /// Whether one side is that of the other image and the other side no longer.
    fn fits(&self, other: &Self, scale: f64) -> bool {
        let spare = [other.radii.0 - self.radii.0, other.radii.1 - self.radii.1];
        let limit = 0.0101 * scale.max(1.);
        spare.iter().all(|spare| *spare >= -limit) && spare.iter().any(|spare| *spare <= limit)
    }

    /// The first thing that differs.
    pub fn find_difference(
        &self,
        other: &Self,
        scale: f64,
        is_near: impl Fn(&Place, &Place) -> bool,
    ) -> Option<&'static str> {
        let is_same = |a: f64, b: f64| (a - b).abs() <= 0.0101 * scale.max(1.);
        let are_near = |a: &[Place], b: &[Place]| {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| is_near(a, b))
        };
        let is_dashed_alike = self.dash.len() == other.dash.len()
            && self
                .dash
                .iter()
                .zip(&other.dash)
                .all(|(a, b)| is_same(*a, *b));
        let checks = [
            ("the kind", self.kind == other.kind),
            ("the place", are_near(&self.places, &other.places)),
            (
                "the size",
                match self.kind {
                    Kind::Image => self.fits(other, scale),
                    _ => {
                        is_same(self.radii.0, other.radii.0) && is_same(self.radii.1, other.radii.1)
                    }
                },
            ),
            ("the fill", self.fill.is_like(&other.fill)),
            (
                "the line",
                is_painted_alike(self.line.as_ref(), other.line.as_ref()),
            ),
            (
                "the width",
                self.line.is_none() || is_same(self.width, other.width),
            ),
            ("the dash", self.line.is_none() || is_dashed_alike),
            ("the text", self.text == other.text),
            (
                "the anchor",
                (self.anchor, self.is_turned) == (other.anchor, other.is_turned),
            ),
            ("the style", self.style == other.style),
            ("the font size", is_same(self.font_size, other.font_size)),
        ];
        checks
            .into_iter()
            .find(|(_, holds)| !holds)
            .map(|(what, _)| what)
    }
}

impl Fill {
    fn is_like(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::None, Self::None) => true,
            (Self::Even(mine), Self::Even(theirs)) => is_painted_alike(Some(mine), Some(theirs)),
            (Self::Linear(mine), Self::Linear(theirs)) => {
                let is_same = |((at, mine), (place, theirs)): (&(f64, Paint), &(f64, Paint))| {
                    (at - place).abs() < 0.002 && is_painted_alike(Some(mine), Some(theirs))
                };
                mine.len() == theirs.len() && mine.iter().zip(theirs).all(is_same)
            }
            (Self::Radial(mine), Self::Radial(theirs)) => {
                match (mine.as_slice(), theirs.as_slice()) {
                    // the innermost ring lies a little beside the focus
                    ([focus, edge], [other_focus, other_edge]) => {
                        let is_close = focus
                            .iter()
                            .zip(other_focus)
                            .all(|(a, b)| a.abs_diff(*b) <= 12);
                        is_close && is_painted_alike(Some(edge), Some(other_edge))
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }
}

/// Whether two colours are the same; what cannot be seen has none.
fn is_painted_alike(mine: Option<&Paint>, theirs: Option<&Paint>) -> bool {
    match (mine, theirs) {
        (Some(mine), Some(theirs)) => {
            let is_clear = mine[3] == 0 && theirs[3] == 0;
            is_clear || (mine[..3] == theirs[..3] && mine[3].abs_diff(theirs[3]) <= 1)
        }
        (None, None) => true,
        _ => false,
    }
}

pub fn read_scene(scene: &Scene) -> Drawing {
    let background = match scene.background {
        Some(Brush::Solid(color)) => Some(Mark {
            fill: Fill::Even(bytes(color)),
            ..Mark::new(Kind::Background, Vec::new())
        }),
        _ => None,
    };
    let shapes = scene.elements.iter().flat_map(|element| &element.shapes);
    Drawing {
        size: (
            scene.bounds.width.round() as i64,
            scene.bounds.height.round() as i64,
        ),
        scale: 1.,
        marks: background
            .into_iter()
            .chain(shapes.map(read_shape))
            .collect(),
    }
}

fn read_shape(shape: &Shape) -> Mark {
    match shape {
        Shape::Path(path) => read_path(path),
        Shape::Ellipse { bounds, style } => {
            let center = (bounds.x + bounds.width / 2., bounds.y + bounds.height / 2.);
            let radii = (bounds.width / 2., bounds.height / 2.);
            with_style(
                Mark {
                    radii,
                    ..Mark::new(Kind::Ellipse, vec![center])
                },
                style,
                *bounds,
            )
        }
        Shape::Text(run) => read_run(run),
        Shape::Image(image) => Mark {
            radii: (image.bounds.width, image.bounds.height),
            ..Mark::new(Kind::Image, vec![(image.bounds.x, image.bounds.y)])
        },
        Shape::Rect(_) => Mark::new(Kind::Background, Vec::new()),
    }
}

fn read_run(run: &TextRun) -> Mark {
    let (anchor, reached) = match run.fit {
        TextFit::Stretched | TextFit::Start => (Anchor::Start, 0.),
        TextFit::Middle => (Anchor::Middle, run.metrics.advance / 2.),
        TextFit::End => (Anchor::End, run.metrics.advance),
    };
    let place = run.along(reached);
    Mark {
        text: normalize(&run.text),
        style: [
            run.font.weight >= 600,
            run.font.italic,
            run.underline,
            run.strike,
        ],
        font_size: run.font.size,
        fill: Fill::Even(bytes(run.color)),
        anchor,
        is_turned: run.turn == Turn::Up,
        ..Mark::new(Kind::Text, vec![(place.x, place.y)])
    }
}

fn read_path(path: &Path) -> Mark {
    let mut places = Vec::new();
    let mut kind = Kind::Line;
    for segment in &path.segments {
        match *segment {
            Segment::MoveTo(to) | Segment::LineTo(to) => places.push((to.x, to.y)),
            Segment::CubicTo {
                control1,
                control2,
                to,
            } => {
                kind = Kind::Curve;
                places.extend([control1, control2, to].map(|point| (point.x, point.y)));
            }
            Segment::Close => kind = Kind::Polygon,
        }
    }
    let bounds = surround(&places);
    with_style(Mark::new(kind, places), &path.style, bounds)
}

fn surround(places: &[Place]) -> Rect {
    let boxes = places.iter().map(|&(x, y)| Rect {
        x,
        y,
        width: 0.,
        height: 0.,
    });
    boxes.reduce(Rect::union).unwrap_or_default()
}

fn with_style(mut mark: Mark, style: &Style, bounds: Rect) -> Mark {
    if let Some(stroke) = &style.stroke
        && let Brush::Solid(color) = stroke.brush
    {
        mark.line = Some(bytes(color));
        mark.width = stroke.width;
        mark.dash = stroke.dash.clone();
    }
    mark.fill = match &style.fill {
        None => Fill::None,
        Some(Brush::Solid(color)) => Fill::Even(bytes(*color)),
        Some(Brush::Linear(gradient)) => {
            let ends = [gradient.start, gradient.end];
            let ends = ends.map(|end| {
                (
                    bounds.x + end.x * bounds.width,
                    bounds.y + end.y * bounds.height,
                )
            });
            mark.places.extend(ends);
            let stops = gradient.stops.iter();
            Fill::Linear(stops.map(|stop| (stop.offset, bytes(stop.color))).collect())
        }
    };
    mark
}

fn bytes(color: Color) -> Paint {
    [color.red, color.green, color.blue, color.alpha]
}

/// Viewers show both blanks alike.
fn normalize(text: &str) -> String {
    text.replace('\u{a0}', " ")
}

/// Reads one picture that dot wrote.
pub fn read_svg(svg: &str) -> Result<Drawing, String> {
    let options = resvg::usvg::roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let document = Document::parse_with_options(svg, options)
        .map_err(|error| format!("cannot parse the original's SVG: {error}"))?;
    let root = document.root_element();
    let side = |name| {
        root.attribute(name)
            .and_then(|size| size.trim_end_matches("pt").parse().ok())
    };
    let size = (side("width").unwrap_or(0), side("height").unwrap_or(0));
    let page = document
        .descendants()
        .find_map(|node| node.attribute("transform"))
        .ok_or("no transform")?;
    let numbers = read_numbers(page);
    let &[scale, _, turn, x, y] = numbers.as_slice() else {
        return Err(format!("an unknown transform {page:?}"));
    };
    let is_turned = turn != 0.;
    let shift = (x, y);
    let gradients = document
        .descendants()
        .filter(|node| node.tag_name().name().ends_with("Gradient"));
    let gradients = gradients
        .filter_map(|node| Some((node.attribute("id")?, node)))
        .collect();
    let reader = Reader {
        scale,
        is_turned,
        shift,
        gradients,
    };
    let marks = document
        .descendants()
        .filter_map(|node| reader.read(node).transpose());
    let mut marks = marks.collect::<Result<Vec<Mark>, String>>()?;
    if marks
        .first()
        .is_some_and(|first| first.kind == Kind::Polygon)
        && is_first_in_page(&document)
    {
        match marks[0].fill.clone() {
            Fill::None => drop(marks.remove(0)),
            fill @ Fill::Even(_) => {
                marks[0] = Mark {
                    fill,
                    ..Mark::new(Kind::Background, Vec::new())
                }
            }
            _ => {}
        }
    }
    Ok(Drawing { size, scale, marks })
}

/// Whether the picture begins with the background: a polygon that belongs to the graph itself.
fn is_first_in_page(document: &Document) -> bool {
    let is_shape = |node: &Node| {
        matches!(
            node.tag_name().name(),
            "polygon" | "path" | "ellipse" | "polyline" | "text"
        )
    };
    let first = document.descendants().find(is_shape);
    let group = first.and_then(|first| first.ancestors().find(|node| node.has_attribute("class")));
    group.is_some_and(|group| {
        group
            .attribute("class")
            .is_some_and(|class| class.starts_with("graph"))
    })
}

fn read_numbers(text: &str) -> Vec<f64> {
    let is_part = |ch: char| ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+');
    let mut numbers = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(is_part) {
        rest = &rest[start..];
        let mut end = rest.find(|ch| !is_part(ch)).unwrap_or(rest.len());
        // 1e+06 and the like
        if let Some(power) = rest[end..].strip_prefix('e') {
            end += 1 + power.find(|ch| !is_part(ch)).unwrap_or(power.len());
        }
        numbers.extend(rest[..end].parse::<f64>());
        rest = &rest[end..];
    }
    numbers
}

fn pair_up(numbers: &[f64]) -> Vec<Place> {
    let pairs = numbers.as_chunks::<2>().0.iter();
    pairs.map(|&[x, y]| (x, y)).collect()
}

struct Reader<'a, 'input> {
    scale: f64,
    is_turned: bool,
    shift: Place,
    gradients: HashMap<&'a str, Node<'a, 'input>>,
}

impl Reader<'_, '_> {
    fn read(&self, node: Node) -> Result<Option<Mark>, String> {
        let kind = match node.tag_name().name() {
            "polygon" => Kind::Polygon,
            "polyline" => Kind::Line,
            "path" => Kind::Curve,
            "ellipse" => Kind::Ellipse,
            "text" => return self.read_text(node),
            "image" => Kind::Image,
            _ => return Ok(None),
        };
        let numbers = |name| read_numbers(node.attribute(name).unwrap_or_default());
        let one = |name| numbers(name).first().copied().unwrap_or(0.);
        let mut radii = (0., 0.);
        let mut places: Vec<Place> = match kind {
            Kind::Ellipse => {
                let (x, y) = (one("cx"), one("cy"));
                let (rx, ry) = (one("rx") * self.scale, one("ry") * self.scale);
                radii = if self.is_turned { (ry, rx) } else { (rx, ry) };
                vec![(x, y)]
            }
            Kind::Image => {
                radii = (one("width") * self.scale, one("height") * self.scale);
                vec![(one("x"), one("y"))]
            }
            Kind::Curve => pair_up(&numbers("d")),
            _ => pair_up(&numbers("points")),
        };
        if kind == Kind::Polygon {
            // the first corner is there twice
            places.pop();
        }
        let fill = self.read_fill(node, &mut places)?;
        let width = node
            .attribute("stroke-width")
            .map_or(1., |_| one("stroke-width"));
        Ok(Some(Mark {
            fill,
            line: read_color(node, "stroke")?.filter(|_| width > 0.),
            width: width * self.scale,
            radii,
            dash: numbers("stroke-dasharray")
                .iter()
                .map(|length| length * self.scale)
                .collect(),
            ..Mark::new(
                kind,
                places.into_iter().map(|place| self.place(place)).collect(),
            )
        }))
    }

    fn place(&self, (x, y): Place) -> Place {
        let (x, y) = (x + self.shift.0, y + self.shift.1);
        let (x, y) = if self.is_turned { (y, -x) } else { (x, y) };
        (x * self.scale, y * self.scale)
    }

    fn read_fill(&self, node: Node, places: &mut Vec<Place>) -> Result<Fill, String> {
        let text = node.attribute("fill").unwrap_or("black");
        let Some(id) = text
            .strip_prefix("url(#")
            .and_then(|text| text.strip_suffix(')'))
        else {
            return Ok(read_color(node, "fill")?.map_or(Fill::None, Fill::Even));
        };
        let gradient = self
            .gradients
            .get(id)
            .ok_or_else(|| format!("no gradient {id:?}"))?;
        let stops = gradient
            .children()
            .filter(|node| node.tag_name().name() == "stop");
        let stops = stops.map(read_stop).collect::<Result<Vec<_>, String>>()?;
        if gradient.tag_name().name() == "radialGradient" {
            return Ok(Fill::Radial(
                stops.into_iter().map(|(_, color)| color).collect(),
            ));
        }
        let end = |name| {
            gradient
                .attribute(name)
                .and_then(|end| end.parse().ok())
                .unwrap_or(0.)
        };
        places.extend([(end("x1"), end("y1")), (end("x2"), end("y2"))]);
        Ok(Fill::Linear(stops))
    }

    fn read_text(&self, node: Node) -> Result<Option<Mark>, String> {
        let number = |name| {
            node.attribute(name)
                .and_then(|text| text.parse::<f64>().ok())
                .unwrap_or(0.)
        };
        let color = match node.has_attribute("fill") {
            true => read_color(node, "fill")?,
            false => Some([0, 0, 0, 255]),
        };
        let Some(color) = color.filter(|color| color[3] > 0) else {
            return Ok(None);
        };
        let size = number("font-size");
        let shift = match node.attribute("baseline-shift") {
            Some("super") => RAISED * size,
            Some(_) => LOWERED * size,
            None => 0.,
        };
        let decoration = node.attribute("text-decoration").unwrap_or_default();
        let anchor = match node.attribute("text-anchor") {
            Some("start") => Anchor::Start,
            Some("end") => Anchor::End,
            _ => Anchor::Middle,
        };
        Ok(Some(Mark {
            text: normalize(node.text().unwrap_or_default()),
            style: [
                is_bold(node),
                node.attribute("font-style")
                    .is_some_and(|style| style != "normal"),
                decoration.contains("underline"),
                decoration.contains("line-through"),
            ],
            font_size: size * self.scale,
            fill: Fill::Even(color),
            anchor,
            is_turned: self.is_turned,
            ..Mark::new(
                Kind::Text,
                vec![self.place((number("x"), number("y") - shift))],
            )
        }))
    }
}

/// Also when the original leaves a name such as "Tahoma bold" to the viewer.
fn is_bold(text: Node) -> bool {
    let family = text
        .attribute("font-family")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let is_heavy = |weight| {
        matches!(
            weight,
            "bold" | "demi" | "demibold" | "extrabold" | "heavy" | "black"
        )
    };
    text.attribute("font-weight").is_some_and(is_heavy) || family.contains("bold")
}

fn read_stop(stop: Node) -> Result<(f64, Paint), String> {
    let style = stop.attribute("style").unwrap_or_default();
    let find = |name: &str| {
        style
            .split(';')
            .find_map(|part| part.strip_prefix(name)?.strip_prefix(':'))
    };
    let opacity = find("stop-opacity")
        .and_then(|opacity| opacity.parse().ok())
        .unwrap_or(1.);
    let color = parse_color(find("stop-color").unwrap_or("black"), opacity)?;
    let offset = stop
        .attribute("offset")
        .and_then(|offset| offset.parse().ok())
        .unwrap_or(0.);
    Ok((offset, color.unwrap_or([255, 255, 255, 0])))
}

fn read_color(node: Node, name: &str) -> Result<Option<Paint>, String> {
    let opacity = node.attribute(format!("{name}-opacity").as_str());
    let opacity = opacity
        .and_then(|opacity| opacity.parse().ok())
        .unwrap_or(1.);
    parse_color(node.attribute(name).unwrap_or("none"), opacity)
}

fn parse_color(text: &str, opacity: f64) -> Result<Option<Paint>, String> {
    if matches!(text, "none" | "transparent") {
        return Ok(None);
    }
    // of a colour list, which no viewer knows, we take the first colour
    let first = text.split(':').next().unwrap_or(text);
    let color: svgtypes::Color = first
        .parse()
        .map_err(|_| format!("an unknown colour {text:?}"))?;
    Ok(Some([
        color.red,
        color.green,
        color.blue,
        (opacity * 255.).round() as u8,
    ]))
}
