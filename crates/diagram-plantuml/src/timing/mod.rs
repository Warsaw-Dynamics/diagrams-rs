//! Timing diagrams. Translated from PlantUML MIT timingdiagram.*.
//! Copyright 2009-2024 Arnaud Roques.
mod analog;
mod build;
mod lane;
pub(super) mod lexer;
mod ribbon;
mod robust;
mod ruler;
mod signal;
pub(super) mod syntax;
mod time;

use super::{
    kit::{
        Input,
        draw::{Sketch, Words, area, draw_line, draw_polygon, fill_box, fill_of, stroke_of},
        line::restyle,
        report::{Report, Statement, list_statements},
    },
    parser,
    sketch::{Element, Frame, Point, Shape},
    style::{
        Color, Font, Style,
        color::{ColorScheme, parse},
    },
    text::Context,
};
use crate::{
    RenderError,
    scene::{Stroke, Style as Look},
};
use build::{Builder, Diagram, Highlight, Message, Track};
use lane::Panel;
use ruler::Rule;
use std::borrow::Cow;
use syntax::{Axis, Spacing};
use time::Instant;

/// Beside the players.
const MARGIN: f64 = 5.;
/// Around the whole picture.
const BORDER: f64 = 10.;
const TICK: f64 = 5.;
/// Of an axis without times.
const EMPTY_WIDTH: f64 = 100.;

pub(super) fn draw(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let (diagram, messages) = read(input, sketch)?;
    let rule = diagram.ruler.finish();
    Picture::measure(sketch, &diagram, &rule)?.draw(sketch)?;
    Ok(messages)
}

fn read(input: &Input<'_>, sketch: &Sketch<'_, '_>) -> Result<(Diagram, Vec<String>), RenderError> {
    let mut builder = Builder::default();
    let mut report = Report::default();
    let statements = list_statements(&input.body);
    for (statement, text) in join_notes(&statements) {
        if text.trim().is_empty() {
            continue;
        }
        sketch.context.budget.checkpoint()?;
        let result = parser::timing::parse(&text).and_then(|command| builder.apply(command));
        match result {
            Ok(()) => report.understand(),
            Err(reason) => report.leave_out(statement, reason),
        }
    }
    Ok((builder.diagram, report.finish(input.body.document)?))
}

/// Joins `note top of player` with the lines up to `end note`.
fn join_notes<'d>(statements: &[Statement<'d>]) -> Vec<(Statement<'d>, Cow<'d, str>)> {
    let squeeze = |text: &str| -> String {
        let words = text.split_whitespace().map(str::to_ascii_lowercase);
        words.collect()
    };
    let opens = |text: &str| {
        let words = squeeze(text);
        let is_note = words.starts_with("notetopof") || words.starts_with("notebottomof");
        is_note && !text.contains(':')
    };
    let ends: Vec<usize> = (0..statements.len())
        .filter(|index| squeeze(statements[*index].text) == "endnote")
        .collect();
    let mut joined = Vec::with_capacity(statements.len());
    let mut index = 0;
    while let Some(statement) = statements.get(index) {
        let end = ends[ends.partition_point(|end| *end <= index)..].first();
        let end = end.filter(|_| opens(statement.text));
        let text = match end {
            Some(end) => {
                let lines = &statements[index + 1..*end];
                let lines = lines.iter().map(|line| line.text.trim());
                let lines = [statement.text].into_iter().chain(lines);
                Cow::Owned(lines.collect::<Vec<_>>().join("\n"))
            }
            None => Cow::Borrowed(statement.text),
        };
        joined.push((*statement, text));
        index = end.copied().unwrap_or(index) + 1;
    }
    joined
}

/// A player in its place: its title at `top` and its picture at `body`.
struct Row<'m> {
    track: &'m Track,
    title: Option<Words>,
    panel: Box<dyn Panel + 'm>,
    top: f64,
    body: f64,
}

struct Picture<'m> {
    diagram: &'m Diagram,
    rule: &'m Rule,
    rows: Vec<Row<'m>>,
    /// Where the first time is.
    start: f64,
    width: f64,
    bottom: f64,
    base: Style,
}

impl<'m> Picture<'m> {
    fn measure(
        sketch: &mut Sketch<'_, '_>,
        diagram: &'m Diagram,
        rule: &'m Rule,
    ) -> Result<Self, RenderError> {
        let base = sketch.skin.find(&["timingDiagram"]);
        let mut rows = Vec::with_capacity(diagram.tracks.len());
        let mut top = BORDER;
        for track in &diagram.tracks {
            sketch.context.budget.item()?;
            let title = Some(track.title.as_str()).filter(|title| !title.trim().is_empty());
            let title = title.map(|title| sketch.words(title, &base)).transpose()?;
            let panel = lane::measure(sketch, track, rule)?;
            let line = if track.is_compact { -1. } else { 1. };
            let body = top + title.as_ref().map_or(0., |title| title.height) + line;
            let bottom = body + panel.height();
            rows.push(Row {
                track,
                title,
                panel,
                top,
                body,
            });
            top = bottom;
        }
        let left = rows
            .iter()
            .map(|row| row.panel.left_width())
            .fold(0., f64::max);
        Ok(Self {
            diagram,
            rule,
            rows,
            start: BORDER + MARGIN + left,
            width: left + rule.width() + 2. * MARGIN,
            bottom: top,
            base,
        })
    }

    fn draw(&self, sketch: &mut Sketch<'_, '_>) -> Result<(), RenderError> {
        self.draw_backgrounds(sketch)?;
        for row in &self.rows {
            sketch.add_element(self.draw_title(row))?;
            let origin = Point::new(self.start, row.body);
            for element in row.panel.draw(origin, self.start - MARGIN - BORDER) {
                sketch.add_element(element)?;
            }
        }
        self.draw_axis(sketch)?;
        sketch.scene.frame = Some(self.measure_frame(sketch)?);
        for message in &self.diagram.messages {
            self.draw_message(sketch, message)?;
        }
        for highlight in &self.diagram.highlights {
            self.draw_edges(sketch, highlight)?;
        }
        Ok(())
    }

    /// The room of the axis counts even where it is hidden.
    fn measure_frame(&self, sketch: &mut Sketch<'_, '_>) -> Result<Frame, RenderError> {
        let style = sketch.skin.find(&["timingDiagram", "timeline"]);
        let axis = sketch.words(&self.rule.format.write(Instant::default()), &style)?;
        // The original measures an axis without times before it puts 0 there.
        let spare = if self.diagram.ruler.is_empty() {
            EMPTY_WIDTH - self.rule.width()
        } else {
            0.
        };
        let width = self.width + spare + 2. * BORDER;
        let height = self.bottom + axis.height + BORDER;
        sketch.scene.reserve(area(0., 0., width, height));
        Ok(Frame::new(width, height, 10.))
    }

    fn draw_backgrounds(&self, sketch: &mut Sketch<'_, '_>) -> Result<(), RenderError> {
        for row in &self.rows {
            let color = row.track.color.as_deref();
            let brush = color.and_then(|color| sketch.brush(color));
            let height = row.body + row.panel.height() - row.top;
            let bounds = area(BORDER, row.top, self.width, height);
            let shapes = brush.map(|brush| fill_box(bounds, brush));
            sketch.add("timing-background", shapes.into_iter().collect())?;
        }
        if self.diagram.spacing != Some(Spacing::Compact)
            && let Some(stroke) = stroke_of(&self.base)
        {
            let border = [BORDER, BORDER + self.width].map(|x| self.draw_upright(x, &stroke));
            sketch.add("timing-border", border.to_vec())?;
        }
        for highlight in &self.diagram.highlights {
            let style = self.style_highlight(sketch, highlight);
            let (from, to) = self.place_highlight(highlight);
            let bounds = area(from, BORDER, to - from, self.bottom - BORDER);
            let shapes = fill_of(&style).map(|brush| fill_box(bounds, brush));
            sketch.add("timing-highlight", shapes.into_iter().collect())?;
        }
        let grid = sketch.skin.find(&["timingDiagram", "timegrid"]);
        let stroke = Stroke::solid(grid.line_color, 0.5).with_dash(vec![3., 5.]);
        let lines = self
            .rule
            .grid()
            .map(|x| self.draw_upright(self.start + x, &stroke));
        sketch.add("timing-grid", lines.collect())
    }

    /// A line past all players.
    fn draw_upright(&self, x: f64, stroke: &Stroke) -> Shape {
        draw_line(
            &[Point::new(x, BORDER), Point::new(x, self.bottom)],
            stroke.clone(),
        )
    }

    /// The name of a player, underlined, below the line that separates it from the one before.
    fn draw_title(&self, row: &Row<'_>) -> Element {
        let stroke = stroke_of(&self.base).filter(|_| !row.track.is_compact);
        let separator = stroke.clone().map(|stroke| {
            let ends = [BORDER, BORDER + self.width].map(|x| Point::new(x, row.top));
            draw_line(&ends, stroke)
        });
        let title = row.title.iter().flat_map(|title| {
            let (end, foot) = (
                BORDER + MARGIN + title.width + 1.,
                row.top + title.height + 1.,
            );
            let corner = Point::new(end, foot);
            let lines = [
                [Point::new(BORDER, foot), corner],
                [corner, Point::new(end + 10., row.top)],
            ];
            let lines = stroke
                .clone()
                .map(|stroke| lines.map(|ends| draw_line(&ends, stroke.clone())));
            let text = title.at(Point::new(BORDER + MARGIN, row.top));
            [text].into_iter().chain(lines.into_iter().flatten())
        });
        Element {
            name: row.track.title.clone(),
            shapes: separator.into_iter().chain(title).collect(),
            ..Element::new(row.track.code.clone(), "timing-player")
        }
    }

    fn style_highlight(&self, sketch: &Sketch<'_, '_>, highlight: &Highlight) -> Style {
        let style = sketch.skin.find(&["timingDiagram", "highlight"]);
        sketch.repaint(&style, highlight.color.as_deref())
    }

    fn place_highlight(&self, highlight: &Highlight) -> (f64, f64) {
        let places = [highlight.from, highlight.to].map(|time| self.start + self.rule.place(time));
        (places[0].min(places[1]), places[0].max(places[1]))
    }

    /// The lines around a highlight, and its caption.
    fn draw_edges(
        &self,
        sketch: &mut Sketch<'_, '_>,
        highlight: &Highlight,
    ) -> Result<(), RenderError> {
        let style = self.style_highlight(sketch, highlight);
        let (from, to) = self.place_highlight(highlight);
        let lines =
            stroke_of(&style).map(|stroke| [from, to].map(|x| self.draw_upright(x, &stroke)));
        let words = sketch.words(&highlight.text, &wear_caption_font(sketch.context, &style))?;
        let caption = words.at(Point::new(from + 3., BORDER + 2.));
        let shapes = lines.into_iter().flatten().chain([caption]).collect();
        sketch.add("timing-highlight-edge", shapes)
    }

    fn draw_axis(&self, sketch: &mut Sketch<'_, '_>) -> Result<(), RenderError> {
        let style = sketch.skin.find(&["timingDiagram", "timeline"]);
        let ticks = self.rule.ticks();
        let base = ticks
            .first()
            .zip(ticks.last())
            .map(|(first, last)| [*first, *last].map(|x| Point::new(self.start + x, self.bottom)));
        let (ticks, labels) = match self.diagram.axis {
            Axis::Hidden => return Ok(()),
            Axis::Automatic => {
                let labels = self.rule.labels().into_iter();
                let labels = labels.map(|time| (time, self.rule.format.write(time)));
                (ticks, labels.collect())
            }
            Axis::Manual => {
                let times = self.rule.times.iter();
                let labels: Vec<_> = times.map(|time| (*time, self.name_time(*time))).collect();
                let ticks = labels.iter().map(|(time, _)| self.rule.place(*time));
                (ticks.collect(), labels)
            }
        };
        if let Some(stroke) = stroke_of(&style) {
            let tick = |x: f64| [0., TICK].map(|y| Point::new(self.start + x, self.bottom + y));
            let lines = base.into_iter().chain(ticks.into_iter().map(tick));
            let lines = lines.map(|ends| draw_line(&ends, stroke.clone()));
            sketch.add("timing-axis", lines.collect())?;
        }
        for (time, text) in labels {
            let words = sketch.words(&text, &style)?;
            let x = self.start + self.rule.place(time) - words.width / 2.;
            let text = words.at(Point::new(x, self.bottom + TICK + 1.));
            sketch.add_element(Element {
                name: time.to_string(),
                shapes: vec![text],
                ..Element::new("", "timing-tick")
            })?;
        }
        Ok(())
    }

    /// What the document calls a time, or the time itself.
    fn name_time(&self, time: Instant) -> String {
        let marks = self
            .diagram
            .marks
            .iter()
            .filter(|(_, mark)| mark.is_on_axis && mark.at == time);
        let names = marks.map(|(name, _)| name).min();
        names.map_or_else(|| self.rule.format.write(time), Clone::clone)
    }

    fn draw_message(
        &self,
        sketch: &mut Sketch<'_, '_>,
        message: &Message,
    ) -> Result<(), RenderError> {
        let place = |(row, time): (usize, Option<Instant>)| {
            let row = &self.rows[row];
            let points = row.panel.project(time?)?;
            Some(points.map(|point| Point::new(self.start + point.x, row.body + point.y)))
        };
        let (Some(from), Some(to)) = (place(message.from), place(message.to)) else {
            let ends = [message.from, message.to].map(|(row, _)| &self.rows[row].track.code);
            let remark = format!(
                "the message {:?} from {:?} to {:?} is left out: a player has no state then",
                message.text, ends[0], ends[1]
            );
            sketch.context.remark(remark);
            return Ok(());
        };
        let base = sketch.skin.find(&["timingDiagram", "arrow"]);
        let color = message
            .color
            .as_deref()
            .and_then(|color| sketch.color(color));
        let style = restyle(&base, color, message.line);
        let words = sketch.words(&message.text, &style)?;
        let code = |(row, _): (usize, _)| self.rows[row].track.code.clone();
        let name = |(_, time): (_, Option<Instant>)| time.unwrap_or_default();
        sketch.add_element(Element {
            name: format!("{}:{}", name(message.from), name(message.to)),
            owner: code(message.from),
            target: code(message.to),
            shapes: draw_arrow(find_closest(from, to), (&words, &style)),
            ..Element::new("", "timing-message")
        })
    }
}

/// PlantUML takes the font of captions from skin parameters alone.
fn wear_caption_font(context: &Context<'_>, style: &Style) -> Style {
    const USUAL_SIZE: u16 = 12;
    let find = |name: &str| {
        let own = context.parameter(&format!("timing{name}"));
        own.or_else(|| context.parameter(&format!("default{name}")))
    };
    let size = find("fontsize").and_then(|size| size.parse().ok());
    let color = find("fontcolor")
        .and_then(|color| parse(color.trim_start_matches('#'), ColorScheme::Light));
    let font = Font {
        size: size.unwrap_or(USUAL_SIZE),
        weight: 400,
        italic: false,
        color: color.map_or(Color(0), Into::into),
        ..style.font.clone()
    };
    Style {
        font,
        ..style.clone()
    }
}

/// Of ends that are equally far apart the last ones.
fn find_closest(from: [Point; 2], to: [Point; 2]) -> [Point; 2] {
    let length = |[from, to]: &[Point; 2]| (to.x - from.x).hypot(to.y - from.y);
    let shorter = |one: [Point; 2], other: [Point; 2]| {
        if length(&one) < length(&other) {
            one
        } else {
            other
        }
    };
    let [first, second] = from.map(|from| shorter([from, to[0]], [from, to[1]]));
    shorter(first, second)
}

fn draw_arrow([from, to]: [Point; 2], (words, style): (&Words, &Style)) -> Vec<Shape> {
    const HEAD: f64 = 8.;
    let Some(stroke) = stroke_of(style) else {
        return Vec::new();
    };
    // From the vertical, as in the original, which matters when both ends are the same.
    let angle = (to.x - from.x).atan2(to.y - from.y);
    let spread = 20_f64.to_radians();
    let corner = |angle: f64| Point::new(to.x - angle.sin() * HEAD, to.y - angle.cos() * HEAD);
    let (first, second) = (corner(angle + spread), corner(angle - spread));
    let above = if from.y < to.y { words.height } else { 0. };
    let at = Point::new(
        f64::midpoint(first.x, second.x),
        f64::midpoint(first.y, second.y) - above,
    );
    vec![
        draw_line(&[from, to], stroke.clone()),
        draw_polygon(
            &[first, second, to],
            Look {
                fill: Some(style.line_color.into()),
                stroke: Some(stroke),
            },
        ),
        words.at(at),
    ]
}
