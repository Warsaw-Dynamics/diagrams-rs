use super::{
    Brush, Color, Element, Image, ImageFormat, LinearGradient, Path, Point, Rect, RectShape, Scene,
    Segment, Shape, Style, TextFit, TextRun, Turn,
};
use crate::RenderError;
use std::fmt::{Display, Write};

impl Scene {
    /// The scene as a standalone SVG document; fails when it would exceed `max_bytes`.
    pub fn to_svg(&self, max_bytes: usize) -> Result<String, RenderError> {
        let mut writer = Writer {
            output: String::new(),
            max_bytes,
            gradients: 0,
        };
        writer.scene(self)?;
        Ok(writer.output)
    }
}

type Written = Result<(), RenderError>;

struct Writer {
    output: String,
    max_bytes: usize,
    gradients: usize,
}

impl Writer {
    fn scene(&mut self, scene: &Scene) -> Written {
        let Rect {
            x,
            y,
            width,
            height,
        } = scene.bounds;
        self.raw(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"{x} {y} {width} {height}\">"
        ))?;
        if let Some(background) = &scene.background {
            self.rect(&RectShape {
                bounds: scene.bounds,
                radius: 0.,
                style: Style::filled(background.clone()),
            })?;
        }
        for element in &scene.elements {
            self.element(element)?;
        }
        self.raw("</svg>")
    }

    fn element(&mut self, element: &Element) -> Written {
        self.raw("<g stroke-linejoin=\"round\"")?;
        self.text_attribute("id", &element.id)?;
        for (name, value) in [
            ("data-kind", element.kind.as_str()),
            ("data-name", &element.name),
            ("data-owner", &element.owner),
            ("data-target", &element.target),
            // Not an <a>: whether an address may be opened is for the host to decide.
            ("data-link", element.link.as_deref().unwrap_or_default()),
        ] {
            if !value.is_empty() {
                self.text_attribute(name, value)?;
            }
        }
        self.raw(">")?;
        if let Some(tooltip) = &element.tooltip {
            self.raw("<title>")?;
            self.escaped(tooltip)?;
            self.raw("</title>")?;
        }
        for shape in &element.shapes {
            self.shape(shape)?;
        }
        self.raw("</g>")
    }

    fn shape(&mut self, shape: &Shape) -> Written {
        match shape {
            Shape::Rect(rect) => self.rect(rect),
            Shape::Ellipse { bounds, style } => self.ellipse(*bounds, style),
            Shape::Path(path) => self.path(path),
            Shape::Text(run) => self.text(run),
            Shape::Image(image) => self.image(image),
        }
    }

    fn rect(&mut self, rect: &RectShape) -> Written {
        let paint = self.paint(&rect.style, rect.bounds)?;
        self.raw("<rect")?;
        self.bounds(rect.bounds)?;
        if rect.radius > 0. {
            self.attribute("rx", rect.radius)?;
        }
        self.raw(&paint)?;
        self.raw("/>")
    }

    fn ellipse(&mut self, bounds: Rect, style: &Style) -> Written {
        let paint = self.paint(style, bounds)?;
        let (rx, ry) = (bounds.width / 2., bounds.height / 2.);
        self.raw("<ellipse")?;
        self.attribute("cx", bounds.x + rx)?;
        self.attribute("cy", bounds.y + ry)?;
        self.attribute("rx", rx)?;
        self.attribute("ry", ry)?;
        self.raw(&paint)?;
        self.raw("/>")
    }

    fn path(&mut self, path: &Path) -> Written {
        let Some(bounds) = path.bounds() else {
            return Ok(());
        };
        let paint = self.paint(&path.style, bounds)?;
        if let Some((name, points)) = straight_outline(&path.segments) {
            self.raw(&format!("<{name}"))?;
            self.attribute("points", points_data(&points))?;
        } else {
            self.raw("<path")?;
            self.attribute("d", path_data(&path.segments))?;
        }
        self.raw(&paint)?;
        self.raw("/>")
    }

    fn text(&mut self, run: &TextRun) -> Written {
        let decoration = match (run.underline, run.strike) {
            (true, true) => "underline line-through",
            (true, false) => "underline",
            (false, true) => "line-through",
            (false, false) => "none",
        };
        let (anchor, reached) = match run.fit {
            TextFit::Stretched | TextFit::Start => ("start", 0.),
            TextFit::Middle => ("middle", run.metrics.advance / 2.),
            TextFit::End => ("end", run.metrics.advance),
        };
        let Point { x, y } = run.along(reached);
        self.raw("<text")?;
        self.attribute("x", x)?;
        self.attribute("y", y)?;
        if anchor != "start" {
            self.attribute("text-anchor", anchor)?;
        }
        match run.turn {
            Turn::None => {}
            Turn::Up => self.attribute("transform", format!("rotate(-90 {x} {y})"))?,
            Turn::Down => self.attribute("transform", format!("rotate(90 {x} {y})"))?,
        }
        self.raw(&color_attributes("fill", run.color))?;
        self.attribute("font-size", run.font.size)?;
        self.attribute("font-weight", run.font.weight)?;
        self.attribute(
            "font-style",
            ["normal", "italic"][usize::from(run.font.italic)],
        )?;
        self.attribute("text-decoration", decoration)?;
        if has_fixed_length(run) {
            self.attribute("textLength", run.metrics.advance)?;
        }
        self.text_attribute("font-family", &css_families(&run.font.families))?;
        self.raw(" xml:space=\"preserve\">")?;
        self.escaped(&run.text)?;
        self.raw("</text>")
    }

    fn image(&mut self, image: &Image) -> Written {
        let encoded_bytes = image.bytes.len().div_ceil(3) * 4;
        self.reserve(encoded_bytes)?;
        self.raw("<image preserveAspectRatio=\"none\"")?;
        self.bounds(image.bounds)?;
        self.raw(&format!(" href=\"data:{};base64,", mime(image.format)))?;
        self.raw(&base64(&image.bytes))?;
        self.raw("\"/>")
    }

    fn bounds(&mut self, bounds: Rect) -> Written {
        self.attribute("x", bounds.x)?;
        self.attribute("y", bounds.y)?;
        self.attribute("width", bounds.width)?;
        self.attribute("height", bounds.height)
    }

    /// Writes the gradients `style` needs and returns the attributes that paint it.
    fn paint(&mut self, style: &Style, bounds: Rect) -> Result<String, RenderError> {
        let mut attributes = match &style.fill {
            Some(brush) => self.brush("fill", brush, bounds)?,
            None => " fill=\"none\"".into(),
        };
        if let Some(stroke) = &style.stroke {
            attributes += &self.brush("stroke", &stroke.brush, bounds)?;
            attributes += &format!(" stroke-width=\"{}\"", stroke.width);
            if !stroke.dash.is_empty() {
                attributes += &format!(" stroke-dasharray=\"{}\"", joined(&stroke.dash, " "));
            }
        }
        Ok(attributes)
    }

    fn brush(&mut self, role: &str, brush: &Brush, bounds: Rect) -> Result<String, RenderError> {
        match brush {
            Brush::Solid(color) => Ok(color_attributes(role, *color)),
            Brush::Linear(gradient) => {
                let id = self.gradient(gradient, bounds)?;
                Ok(format!(" {role}=\"url(#{id})\""))
            }
        }
    }

    fn gradient(&mut self, gradient: &LinearGradient, bounds: Rect) -> Result<String, RenderError> {
        let id = format!("scene-gradient-{}", self.gradients);
        self.gradients += 1;
        // Not objectBoundingBox units: SVG paints nothing with those on a horizontal or vertical line.
        let place = |point: Point| {
            Point::new(
                bounds.x + point.x * bounds.width,
                bounds.y + point.y * bounds.height,
            )
        };
        let (start, end) = (place(gradient.start), place(gradient.end));
        self.raw("<linearGradient gradientUnits=\"userSpaceOnUse\"")?;
        self.attribute("id", &id)?;
        self.attribute("x1", start.x)?;
        self.attribute("y1", start.y)?;
        self.attribute("x2", end.x)?;
        self.attribute("y2", end.y)?;
        self.raw(">")?;
        for stop in &gradient.stops {
            self.raw("<stop")?;
            self.attribute("offset", stop.offset)?;
            self.raw(&color_attributes("stop", stop.color))?;
            self.raw("/>")?;
        }
        self.raw("</linearGradient>")?;
        Ok(id)
    }

    fn attribute(&mut self, name: &str, value: impl Display) -> Written {
        self.raw(&format!(" {name}=\"{value}\""))
    }

    fn text_attribute(&mut self, name: &str, value: &str) -> Written {
        self.raw(&format!(" {name}=\""))?;
        self.escaped(value)?;
        self.raw("\"")
    }

    fn escaped(&mut self, text: &str) -> Written {
        for ch in text.chars() {
            match ch {
                '&' => self.raw("&amp;")?,
                '<' => self.raw("&lt;")?,
                '>' => self.raw("&gt;")?,
                '"' => self.raw("&quot;")?,
                '\'' => self.raw("&apos;")?,
                ch if is_forbidden_in_xml(ch) => self.raw("\u{fffd}")?,
                ch => self.raw(ch.encode_utf8(&mut [0; 4]))?,
            }
        }
        Ok(())
    }

    fn raw(&mut self, value: &str) -> Written {
        self.reserve(value.len())?;
        self.output.push_str(value);
        Ok(())
    }

    fn reserve(&self, bytes: usize) -> Written {
        let total = self.output.len().saturating_add(bytes);
        if total > self.max_bytes {
            return Err(RenderError::Backend(format!(
                "SVG bytes value {total} exceeds limit {}",
                self.max_bytes
            )));
        }
        Ok(())
    }
}

/// The element name and points of a single subpath of straight lines.
fn straight_outline(segments: &[Segment]) -> Option<(&'static str, Vec<Point>)> {
    let (name, lines) = match segments {
        [lines @ .., Segment::Close] => ("polygon", lines),
        lines => ("polyline", lines),
    };
    let points = lines
        .iter()
        .enumerate()
        .map(|(index, segment)| match (index, segment) {
            (0, Segment::MoveTo(point)) => Some(*point),
            (1.., Segment::LineTo(point)) => Some(*point),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some((name, points))
}

fn points_data(points: &[Point]) -> String {
    let pairs: Vec<_> = points.iter().map(|p| format!("{},{}", p.x, p.y)).collect();
    pairs.join(" ")
}

fn path_data(segments: &[Segment]) -> String {
    segments
        .iter()
        .map(|segment| match segment {
            Segment::MoveTo(to) => format!("M{} {}", to.x, to.y),
            Segment::LineTo(to) => format!("L{} {}", to.x, to.y),
            Segment::CubicTo {
                control1,
                control2,
                to,
            } => format!("C{}", points_data(&[*control1, *control2, *to])),
            Segment::Close => "Z".into(),
        })
        .collect()
}

fn joined(values: &[f64], separator: &str) -> String {
    let values: Vec<_> = values.iter().map(f64::to_string).collect();
    values.join(separator)
}

fn color_attributes(role: &str, color: Color) -> String {
    let name = if role == "stop" { "stop-color" } else { role };
    let rgb = format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue);
    let mut attributes = format!(" {name}=\"{rgb}\"");
    if color.alpha < 255 {
        let opacity = f64::from(color.alpha) / 255.;
        // Writing to a String cannot fail.
        let _ = write!(attributes, " {role}-opacity=\"{opacity:.3}\"");
    }
    attributes
}

/// Fonts and kerning differ between painters; a fixed length keeps text inside its box and beside the next run.
fn has_fixed_length(run: &TextRun) -> bool {
    // Painters look up each letter of such a text, which takes long for a very long one.
    const LONGEST: usize = 1000;
    run.fit == TextFit::Stretched
        && run.metrics.advance > 0.
        && (2..=LONGEST).contains(&run.text.len())
}

fn css_families(families: &[String]) -> String {
    let names: Vec<_> = families.iter().map(|family| css_family(family)).collect();
    names.join(", ")
}

/// Quotes a family unless all its words are plain CSS identifiers.
fn css_family(family: &str) -> String {
    let is_plain = family.split(' ').all(|word| {
        word.starts_with(|ch: char| ch.is_alphabetic())
            && word.chars().all(|ch| ch.is_alphanumeric() || ch == '-')
    });
    if is_plain {
        return family.into();
    }
    format!("'{}'", family.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn is_forbidden_in_xml(ch: char) -> bool {
    matches!(ch, '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}')
}

fn mime(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "image/png",
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::Gif => "image/gif",
        ImageFormat::Webp => "image/webp",
        ImageFormat::Svg => "image/svg+xml",
    }
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = [0, 1, 2].iter().fold(0_u32, |bits, i| {
            bits << 8 | u32::from(*chunk.get(*i).unwrap_or(&0))
        });
        for position in 0..4 {
            let index = (group >> (18 - 6 * position)) & 63;
            let digit = char::from(ALPHABET[index as usize]);
            output.push(if position <= chunk.len() { digit } else { '=' });
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Font, GradientStop, Stroke, TextMetrics};

    const MAX: usize = 64 * 1024;

    fn scene(shapes: Vec<Shape>) -> Scene {
        Scene {
            bounds: Rect::new(Point::new(-10., -5.), 120., 60.),
            background: Some(Color::WHITE.into()),
            elements: vec![Element {
                id: "one".into(),
                kind: "test".into(),
                link: Some("https://example.test/?a&b".into()),
                tooltip: Some("a < b".into()),
                shapes,
                ..Element::default()
            }],
        }
    }

    fn fade() -> Brush {
        Brush::Linear(LinearGradient {
            start: Point::new(0., 0.),
            end: Point::new(1., 0.),
            stops: vec![
                GradientStop {
                    offset: 0.,
                    color: Color::BLACK,
                },
                GradientStop {
                    offset: 1.,
                    color: Color::BLACK.with_alpha(51),
                },
            ],
        })
    }

    #[test]
    fn should_write_every_kind_of_shape_as_svg_that_parses() {
        // given
        let bounds = Rect::new(Point::new(0., 0.), 100., 50.);
        let line = Stroke::solid(fade(), 2.).with_dash([6., 4.]);
        let shapes = vec![
            Shape::Rect(RectShape {
                bounds,
                radius: 4.,
                style: Style::filled(fade()).with_stroke(line.clone()),
            }),
            Shape::Ellipse {
                bounds,
                style: Style::filled(Color::from_rgb(0x123456).with_alpha(128)),
            },
            Shape::Path(Path {
                segments: vec![
                    Segment::MoveTo(Point::new(0., 0.)),
                    Segment::CubicTo {
                        control1: Point::new(10., 40.),
                        control2: Point::new(90., 40.),
                        to: Point::new(100., 0.),
                    },
                ],
                style: Style::stroked(line.clone()),
            }),
            Shape::Path(Path::polyline(
                &[Point::new(0., 20.), Point::new(100., 20.)],
                Style::stroked(line),
            )),
            Shape::Text(TextRun {
                text: "R&D \u{1}".into(),
                origin: Point::new(5., 20.),
                font: Font {
                    families: ["3270 Font".to_owned(), "serif".to_owned()].into(),
                    size: 14.,
                    weight: 700,
                    italic: true,
                },
                color: Color::BLACK,
                underline: true,
                strike: false,
                metrics: TextMetrics::default(),
                fit: TextFit::Stretched,
                turn: Turn::None,
            }),
            Shape::Image(Image {
                bounds,
                format: ImageFormat::Png,
                bytes: b"\x89PNG"[..].into(),
            }),
        ];
        // when
        let svg = scene(shapes).to_svg(MAX).unwrap();
        // then
        let document = roxmltree::Document::parse(&svg).unwrap();
        assert_eq!(
            document.root_element().attribute("viewBox"),
            Some("-10 -5 120 60")
        );
        for expected in [
            "fill=\"#123456\" fill-opacity=\"0.502\"",
            "stop-color=\"#000000\" stop-opacity=\"0.200\"",
            "d=\"M0 0C10,40 90,40 100,0\"",
            "<polyline points=\"0,20 100,20\"",
            "stroke-dasharray=\"6 4\"",
            "font-family=\"&apos;3270 Font&apos;, serif\"",
            ">R&amp;D \u{fffd}</text>",
            "base64,iVBORw==",
            "data-link=\"https://example.test/?a&amp;b\"",
            "<title>a &lt; b</title>",
        ] {
            assert!(svg.contains(expected), "missing {expected} in {svg}");
        }
    }

    #[test]
    fn should_fix_the_length_of_measured_text() {
        // given
        let run = |text: &str, advance| {
            Shape::Text(TextRun {
                text: text.into(),
                origin: Point::new(0., 0.),
                font: Font {
                    families: ["serif".to_owned()].into(),
                    size: 14.,
                    weight: 400,
                    italic: false,
                },
                color: Color::BLACK,
                underline: false,
                strike: false,
                metrics: TextMetrics {
                    advance,
                    ..TextMetrics::default()
                },
                fit: TextFit::Stretched,
                turn: Turn::None,
            })
        };
        // when
        let svg = scene(vec![run("Total", 31.5), run("unmeasured", 0.)])
            .to_svg(MAX)
            .unwrap();
        // then
        assert!(svg.contains("textLength=\"31.5"), "{svg}");
        assert_eq!(svg.matches("textLength").count(), 1);
    }

    #[test]
    fn should_hold_text_at_its_anchor_and_turn_it_there() {
        // given
        let run = |fit, turn| {
            Shape::Text(TextRun {
                text: "word".into(),
                origin: Point::new(10., 50.),
                font: Font {
                    families: ["serif".to_owned()].into(),
                    size: 14.,
                    weight: 400,
                    italic: false,
                },
                color: Color::BLACK,
                underline: false,
                strike: false,
                metrics: TextMetrics {
                    advance: 40.,
                    ..TextMetrics::default()
                },
                fit,
                turn,
            })
        };
        let cases = [
            (TextFit::Start, Turn::None, "x=\"10\" y=\"50\" fill"),
            (
                TextFit::Middle,
                Turn::Up,
                "x=\"10\" y=\"30\" text-anchor=\"middle\" transform=\"rotate(-90 10 30)\"",
            ),
            (
                TextFit::End,
                Turn::Down,
                "x=\"10\" y=\"90\" text-anchor=\"end\" transform=\"rotate(90 10 90)\"",
            ),
        ];
        for (fit, turn, expected) in cases {
            // when
            let svg = scene(vec![run(fit, turn)]).to_svg(MAX).unwrap();
            // then
            assert!(svg.contains(expected), "missing {expected} in {svg}");
            assert!(!svg.contains("textLength"), "{svg}");
        }
    }

    #[test]
    fn should_fail_instead_of_growing_past_the_limit() {
        // given
        let scene = scene(Vec::new());
        let exact = scene.to_svg(MAX).unwrap().len();
        // when
        let fits = scene.to_svg(exact);
        let exceeds = scene.to_svg(exact - 1);
        // then
        assert!(fits.is_ok());
        assert!(exceeds.unwrap_err().to_string().contains("exceeds limit"));
    }
}
