//! Bar, line, area and scatter charts. Translated from PlantUML MIT chart/ChartRenderer, chart/BarRenderer,
//! chart/LineRenderer, chart/AreaRenderer, chart/ScatterRenderer, chart/ChartAxis and chart/ChartDiagram.
//! Copyright 2009-2024 Arnaud Roques; original author of the charts: David Fyfe.
mod axes;
mod build;
pub(super) mod lexer;
mod series;
mod surroundings;
pub(super) mod syntax;

use super::{
    kit::{
        Input,
        draw::{Sketch, Words, draw_line},
        report::{Report, list_statements},
    },
    parser,
    sketch::{Frame, Point, Rect, Shape},
    style::{Alignment, Color, Font, Query, Style},
};
use crate::{RenderError, scene::Stroke};
use build::{Axis, Chart, Grid, Series};
use surroundings::Legend;
use syntax::{AxisName, Data, Orientation};

const HEIGHT: f64 = 300.;
const LEAST_WIDTH: f64 = 400.;
const CATEGORY_WIDTH: f64 = 60.;
/// Around everything.
const MARGIN: f64 = 20.;
/// Beside the plot, for the labels of an axis.
const AXIS_SPACE: f64 = 40.;
/// Above the plot.
const TITLE_SPACE: f64 = 30.;
/// Below the labels of the lower axis, for its title.
const BASE_TITLE_SPACE: f64 = 20.;
const PAGE_MARGIN: f64 = 10.;
/// No shape is further from the plot than this.
const FARTHEST: f64 = 100_000.;

pub(super) fn draw(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let mut chart = Chart::new();
    let mut report = Report::default();
    let statements = list_statements(&input.body);
    for statement in &statements {
        sketch.context.budget.checkpoint()?;
        if statement.text.trim().is_empty() {
            continue;
        }
        match parser::chart::parse(statement.text).and_then(|parsed| chart.apply(parsed)) {
            Ok(()) => report.understand(),
            Err(reason) => report.leave_out(*statement, reason),
        }
    }
    let mut points = chart.series.iter().map(|series| &series.data);
    let lacks_labels = chart.categories().is_empty();
    if lacks_labels && points.any(|data| matches!(data, Data::Values(_))) {
        let line = statements.first().map_or(1, |statement| statement.line);
        report.remark(
            line,
            "the values are not shown: the chart has no labels, such as h-axis [a, b]",
        );
    }
    let messages = report.finish(input.body.document)?;
    draw_chart(sketch, &chart)?;
    Ok(messages)
}

fn draw_chart(sketch: &mut Sketch<'_, '_>, chart: &Chart) -> Result<(), RenderError> {
    let legend = Legend::measure(sketch, chart)?;
    let plot = Plot::new(chart, &legend);
    sketch.scene.frame = Some(plot.find_frame(&legend));
    axes::draw(sketch, &plot)?;
    series::draw(sketch, &plot)?;
    surroundings::draw_annotations(sketch, &plot)?;
    surroundings::draw_legend(sketch, (&plot, &legend))
}

/// The area between the axes, on the page.
struct Plot<'c> {
    chart: &'c Chart,
    area: Rect,
}

impl<'c> Plot<'c> {
    fn new(chart: &'c Chart, legend: &Legend) -> Self {
        let width = LEAST_WIDTH.max(chart.categories().len() as f64 * CATEGORY_WIDTH);
        let (left, top) = legend.find_shift();
        let corner = Point::new(MARGIN + AXIS_SPACE + left, MARGIN + TITLE_SPACE + top);
        let area = Rect::new(corner, width, HEIGHT);
        Self { chart, area }
    }

    /// `ChartRenderer.calculateDimension`.
    fn find_frame(&self, legend: &Legend) -> Frame {
        let chart = self.chart;
        let second = chart.second().map_or(0., |_| AXIS_SPACE);
        let title = match chart.orientation {
            Orientation::Vertical => &chart.horizontal.title,
            Orientation::Horizontal => &chart.vertical.title,
        };
        let title = title.as_ref().map_or(0., |_| BASE_TITLE_SPACE);
        let width = MARGIN + AXIS_SPACE + self.area.width + second + MARGIN;
        let height = MARGIN + TITLE_SPACE + self.area.height + AXIS_SPACE + MARGIN + title;
        let (wider, higher) = legend.find_room();
        Frame::new(width + wider, height + higher, PAGE_MARGIN)
    }

    fn is_lying(&self) -> bool {
        self.chart.orientation == Orientation::Horizontal
    }

    /// The axis of the values, unless a series has the second one.
    fn values(&self) -> &'c Axis {
        match self.chart.orientation {
            Orientation::Vertical => &self.chart.vertical,
            Orientation::Horizontal => &self.chart.horizontal,
        }
    }

    fn axis_of(&self, series: &Series) -> &'c Axis {
        match (series.axis, self.chart.second()) {
            (AxisName::Second, Some(axis)) => axis,
            _ => self.values(),
        }
    }

    fn x(&self, axis: &Axis, value: f64) -> f64 {
        self.area.x + limit(self.area.width * axis.share(value))
    }

    fn y(&self, axis: &Axis, value: f64) -> f64 {
        self.area.y + limit(self.area.height * (1. - axis.share(value)))
    }

    fn bottom(&self) -> f64 {
        self.area.y + self.area.height
    }

    fn category_width(&self) -> f64 {
        self.area.width / self.chart.categories().len().max(1) as f64
    }

    /// The middle of a category from left to right.
    fn middle(&self, category: usize) -> f64 {
        self.area.x + (category as f64 + 0.5) * self.category_width()
    }

    fn category_height(&self) -> f64 {
        self.area.height / self.chart.categories().len().max(1) as f64
    }

    /// The middle of a category of a lying chart, from top to bottom.
    fn lying_middle(&self, category: usize) -> f64 {
        self.area.y + (category as f64 + 0.5) * self.category_height()
    }

    /// The grid's upright lines and its level ones; a lying chart has them the other way round.
    fn grids(&self) -> [Grid; 2] {
        let Chart {
            horizontal,
            vertical,
            ..
        } = self.chart;
        match self.chart.orientation {
            Orientation::Vertical => [horizontal.grid, vertical.grid],
            Orientation::Horizontal => [vertical.grid, horizontal.grid],
        }
    }
}

/// Values far outside an axis stay on a page that can be painted.
fn limit(place: f64) -> f64 {
    place.clamp(-FARTHEST, FARTHEST)
}

fn find_style(sketch: &Sketch<'_, '_>, names: &[&str], stereotypes: &[String]) -> Style {
    let names: Vec<_> = ["chartDiagram"]
        .into_iter()
        .chain(names.iter().copied())
        .collect();
    let query = Query::new(&names).with_stereotypes(stereotypes);
    sketch.skin.style(&query)
}

fn line_of(style: &Style) -> Stroke {
    Stroke::solid(style.line_color, style.line_thickness)
}

fn rule(stroke: &Stroke, from: (f64, f64), to: (f64, f64)) -> Shape {
    let ends = [from, to].map(|(x, y)| Point::new(x, y));
    draw_line(&ends, stroke.clone())
}

/// The small words that no style changes but for their colour.
fn small_style(whole: &Style, color: Color, weight: u16) -> Style {
    let font = Font {
        family: "SansSerif".into(),
        size: 10,
        weight,
        italic: false,
        color,
    };
    Style {
        font,
        ..whole.clone()
    }
}

/// Words whose lines stand at `side`, never wrapped.
fn set_words(
    sketch: &mut Sketch<'_, '_>,
    text: &str,
    (style, side): (&Style, Alignment),
) -> Result<Words, RenderError> {
    let style = Style {
        align: side,
        maximum_width: None,
        ..style.clone()
    };
    sketch.wrapped_words(text, &style)
}

/// `words` in the middle of `x`, their top at `top`.
fn center(words: &Words, x: f64, top: f64) -> Shape {
    words.at(Point::new(x - words.width / 2., top))
}

/// Whole numbers without decimals, small ones with an exponent.
fn format_number(value: f64, decimals: usize) -> String {
    /// Java rounds the digits it would print, where 2.675 is not a little less.
    const NUDGE: f64 = 1. + 1e-12;
    if value != 0. && value.abs() < 0.01 {
        let text = format!("{:.2e}", value * NUDGE);
        let (digits, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        let exponent: i32 = exponent.parse().unwrap_or_default();
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!("{digits}e{sign}{:02}", exponent.abs());
    }
    if value.fract() == 0. {
        // Without the sign of a negative zero.
        return format!("{:.0}", value + 0.);
    }
    format!("{:.decimals$}", value * NUDGE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_write_numbers_as_short_as_possible() {
        // given
        let values = [20., -2.5, 0.001, -0., 1.0 / 3.0, 2.675];
        // when
        let texts = values.map(|value| format_number(value, 2));
        // then
        assert_eq!(texts, ["20", "-2.50", "1.00e-03", "0", "0.33", "2.68"]);
    }
}
