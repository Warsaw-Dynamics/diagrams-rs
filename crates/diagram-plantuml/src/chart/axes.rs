//! The axes with their ticks, titles and grid.
//! Translated from PlantUML MIT chart/ChartRenderer. Copyright 2009-2024 Arnaud Roques.
use super::{
    AXIS_SPACE, Plot,
    build::{Axis, Grid, TitlePlace},
    center, find_style, format_number, line_of, rule, set_words, small_style,
};
use crate::{
    RenderError,
    kit::draw::{Sketch, Words},
    scene::{Stroke, Turn},
    sketch::{Element, Point, Shape},
    style::{Alignment, Style},
};

const TICK: f64 = 5.;
/// Between a tick and its label.
const GAP: f64 = 5.;
/// From the axis below to its title.
const TITLE_BELOW: f64 = TICK + 25.;
const TITLE_ABOVE: f64 = 15.;
/// Between the place for the labels and a turned title.
const TITLE_BESIDE: f64 = 10.;
const TITLE_BEHIND: f64 = 10.;
/// Into how many parts the ticks divide the values.
const PARTS: usize = 5;
const FINE_PARTS: f64 = 10.;

/// Which way the ticks and labels of an axis point.
#[derive(Clone, Copy, PartialEq)]
enum Facing {
    Left,
    Right,
}

/// Where a tick is along its axis, and what it says.
type Tick = (f64, String);

pub(super) fn draw(sketch: &mut Sketch<'_, '_>, plot: &Plot<'_>) -> Result<(), RenderError> {
    if plot.is_lying() {
        draw_categories(sketch, plot)?;
        draw_lying_values(sketch, plot)?;
    } else {
        draw_side_axis(sketch, plot, (plot.values(), Facing::Left))?;
        if let Some(second) = plot.chart.second() {
            draw_side_axis(sketch, plot, (second, Facing::Right))?;
        }
        draw_base_axis(sketch, plot)?;
    }
    draw_grid(sketch, plot)
}

/// `drawCategoriesVerticallyOnLeft`.
fn draw_categories(sketch: &mut Sketch<'_, '_>, plot: &Plot<'_>) -> Result<(), RenderError> {
    let whole = find_style(sketch, &[], &[]);
    let small = small_style(&whole, whole.font.color, 400);
    let line = Stroke::solid(whole.line_color, 1.);
    let left = plot.area.x;
    let mut shapes = vec![rule(&line, (left, plot.area.y), (left, plot.bottom()))];
    for (index, label) in plot.chart.categories().iter().enumerate() {
        let y = plot.lying_middle(index);
        let words = set_words(sketch, label, (&small, Alignment::Right))?;
        shapes.push(rule(&line, (left - TICK, y), (left, y)));
        shapes.push(beside(&words, (left, y), Facing::Left));
    }
    add(sketch, "v-axis", shapes)
}

/// `drawYAxisHorizontally`.
fn draw_lying_values(sketch: &mut Sketch<'_, '_>, plot: &Plot<'_>) -> Result<(), RenderError> {
    let whole = find_style(sketch, &[], &[]);
    let small = small_style(&whole, whole.font.color, 400);
    let line = Stroke::solid(whole.line_color, 1.);
    let (left, width, y) = (plot.area.x, plot.area.width, plot.bottom());
    let axis = plot.values();
    let mut shapes = vec![rule(&line, (left, y), (left + width, y))];
    for index in 0..=PARTS {
        let part = index as f64;
        let value = axis.from + part * (axis.to - axis.from) / PARTS as f64;
        let x = left + width * part / PARTS as f64;
        let words = set_words(sketch, &format_whole(value), (&small, Alignment::Center))?;
        shapes.push(rule(&line, (x, y), (x, y + TICK)));
        shapes.push(center(&words, x, y + TICK + GAP));
    }
    if let Some(title) = &axis.title {
        let words = set_words(sketch, title, (&small, Alignment::Center))?;
        shapes.push(center(&words, left + width / 2., y + TITLE_BELOW));
    }
    add(sketch, "h-axis", shapes)
}

/// Java rounds halves away from zero.
fn format_whole(value: f64) -> String {
    let text = format!("{}", value.round() + 0.);
    if value < 0. && text == "0" {
        "-0".into()
    } else {
        text
    }
}

/// `drawYAxis`: an axis from the top to the bottom.
fn draw_side_axis(
    sketch: &mut Sketch<'_, '_>,
    plot: &Plot<'_>,
    (axis, facing): (&Axis, Facing),
) -> Result<(), RenderError> {
    let style = find_style(sketch, &["axis", "vAxis"], &[]);
    let line = line_of(&style);
    let (name, x, outwards) = match facing {
        Facing::Left => ("v-axis", find_crossing(plot), -1.),
        Facing::Right => ("v2-axis", plot.area.x + plot.area.width, 1.),
    };
    let mut shapes = vec![rule(&line, (x, plot.area.y), (x, plot.bottom()))];
    for (y, label) in list_side_ticks(plot, axis) {
        let words = set_words(sketch, &label, (&style, Alignment::Right))?;
        shapes.push(rule(&line, (x, y), (x + outwards * TICK, y)));
        shapes.push(beside(&words, (x, y), facing));
    }
    shapes.extend(draw_side_title(
        sketch,
        (axis, &style),
        (Point::new(x, plot.area.y), facing),
    )?);
    add(sketch, name, shapes)
}

/// Where the left axis is: at zero, if the axis below has it.
fn find_crossing(plot: &Plot<'_>) -> f64 {
    let base = &plot.chart.horizontal;
    match base.has_zero() {
        true => plot.x(base, 0.),
        false => plot.area.x,
    }
}

/// The title of an axis from `top` downwards: above it, or along it in the middle.
fn draw_side_title(
    sketch: &mut Sketch<'_, '_>,
    (axis, style): (&Axis, &Style),
    (top, facing): (Point, Facing),
) -> Result<Vec<Shape>, RenderError> {
    let Some(title) = &axis.title else {
        return Ok(Vec::new());
    };
    let (outwards, turn) = match facing {
        Facing::Left => (-1., Turn::Up),
        Facing::Right => (1., Turn::Down),
    };
    if axis.title_place == TitlePlace::AtEnd {
        let words = set_words(sketch, title, (style, Alignment::Center))?;
        let middle = top.x + outwards * AXIS_SPACE / 2.;
        return Ok(vec![center(
            &words,
            middle,
            top.y - words.height - TITLE_ABOVE,
        )]);
    }
    let words = sketch.plain_words(title, style)?;
    let away = AXIS_SPACE - words.height / 2. + TITLE_BESIDE;
    let start = super::HEIGHT / 2. - outwards * words.width / 2.;
    Ok(words.turned(Point::new(top.x + outwards * away, top.y + start), turn))
}

/// The chosen ticks, those of the spacing, or six.
fn list_side_ticks(plot: &Plot<'_>, axis: &Axis) -> Vec<Tick> {
    let label = |value: f64| (plot.y(axis, value), format_number(value, 2));
    if axis.ticks.is_empty() {
        let steps = axis
            .find_spacing()
            .map(|step| axis.list_steps((axis.from / step).ceil() * step, (step, 0.)));
        let parts = || {
            (0..=PARTS).map(|index| axis.from + (axis.to - axis.from) * index as f64 / PARTS as f64)
        };
        return steps
            .unwrap_or_else(|| parts().collect())
            .into_iter()
            .map(label)
            .collect();
    }
    let ticks = axis
        .ticks
        .iter()
        .filter(|(value, _)| (axis.from..=axis.to).contains(value));
    ticks
        .map(|(value, text)| (plot.y(axis, *value), text.clone()))
        .collect()
}

/// `drawXAxis`.
fn draw_base_axis(sketch: &mut Sketch<'_, '_>, plot: &Plot<'_>) -> Result<(), RenderError> {
    let style = find_style(sketch, &["axis", "hAxis"], &[]);
    let line = line_of(&style);
    let (left, right) = (plot.area.x, plot.area.x + plot.area.width);
    let y = find_base(plot);
    let mut shapes = vec![rule(&line, (left, y), (right, y))];
    shapes.extend(draw_category_grid(sketch, plot));
    for (x, label) in list_base_ticks(plot) {
        let words = set_words(sketch, &label, (&style, Alignment::Center))?;
        shapes.push(rule(&line, (x, y), (x, y + TICK)));
        shapes.push(center(&words, x, y + TICK + GAP));
    }
    let axis = &plot.chart.horizontal;
    if let Some(title) = &axis.title {
        let side = match axis.title_place {
            TitlePlace::AtEnd => Alignment::Left,
            TitlePlace::Beside => Alignment::Center,
        };
        let words = set_words(sketch, title, (&style, side))?;
        shapes.push(match axis.title_place {
            TitlePlace::AtEnd => words.at(Point::new(right + TITLE_BEHIND, y - words.height / 2.)),
            TitlePlace::Beside => center(&words, (left + right) / 2., y + TITLE_BELOW),
        });
    }
    add(sketch, "h-axis", shapes)
}

/// Where the axis below is: at zero, if the axis on the left has it.
fn find_base(plot: &Plot<'_>) -> f64 {
    let side = plot.values();
    match side.has_zero() {
        true => plot.y(side, 0.),
        false => plot.bottom(),
    }
}

fn list_base_ticks(plot: &Plot<'_>) -> Vec<Tick> {
    let axis = &plot.chart.horizontal;
    if axis.labels.is_empty() {
        let steps = list_fine_steps(axis, f64::floor).into_iter();
        return steps
            .map(|value| (plot.x(axis, value), format_number(value, 1)))
            .collect();
    }
    let step = axis.spacing.map_or(1, |spacing| spacing as usize).max(1);
    let labels = axis.labels.iter().enumerate().step_by(step);
    labels
        .map(|(index, label)| (plot.middle(index), label.clone()))
        .collect()
}

/// Lines through the middles of the categories, up and down from the axis.
fn draw_category_grid(sketch: &Sketch<'_, '_>, plot: &Plot<'_>) -> Vec<Shape> {
    if plot.grids()[0] == Grid::Hidden {
        return Vec::new();
    }
    let line = line_of(&find_style(sketch, &["grid"], &[]));
    let base = find_base(plot);
    let ends = [plot.area.y, plot.bottom()]
        .into_iter()
        .filter(|end| *end != base);
    let ends: Vec<f64> = ends.collect();
    let middles = (0..plot.chart.categories().len()).map(|index| plot.middle(index));
    middles
        .flat_map(|x| ends.iter().map(move |end| (x, *end)))
        .map(|(x, end)| rule(&line, (x, base), (x, end)))
        .collect()
}

/// `drawGridLines`.
fn draw_grid(sketch: &mut Sketch<'_, '_>, plot: &Plot<'_>) -> Result<(), RenderError> {
    let line = line_of(&find_style(sketch, &["grid"], &[]));
    let (left, right) = (plot.area.x, plot.area.x + plot.area.width);
    let [upright, level] = plot.grids();
    let mut shapes = Vec::new();
    if upright == Grid::Shown {
        let axis = &plot.chart.horizontal;
        let places = list_grid_steps(plot, (axis, f64::floor))
            .into_iter()
            .map(|value| plot.x(axis, value));
        shapes.extend(places.map(|x| rule(&line, (x, plot.area.y), (x, plot.bottom()))));
    }
    if level == Grid::Shown {
        let axis = plot.values();
        let places = list_grid_steps(plot, (axis, f64::ceil))
            .into_iter()
            .map(|value| plot.y(axis, value));
        shapes.extend(places.map(|y| rule(&line, (left, y), (right, y))));
    }
    sketch.add("chart-grid", shapes)
}

/// A lying chart does not know its spacing.
fn list_grid_steps(plot: &Plot<'_>, (axis, round): (&Axis, fn(f64) -> f64)) -> Vec<f64> {
    if plot.is_lying() {
        return list_fine_steps(&axis.without_spacing(), round);
    }
    list_fine_steps(axis, round)
}

/// Steps of the spacing or a tenth of the axis; `round` finds the first one.
fn list_fine_steps(axis: &Axis, round: fn(f64) -> f64) -> Vec<f64> {
    const SLACK: f64 = 0.01;
    let step = axis
        .find_spacing()
        .unwrap_or((axis.to - axis.from) / FINE_PARTS);
    axis.list_steps(round(axis.from / step) * step, (step, step * SLACK))
}

/// `words` behind the tick at `(x, y)`.
fn beside(words: &Words, (x, y): (f64, f64), facing: Facing) -> Shape {
    let left = match facing {
        Facing::Left => x - TICK - GAP - words.width,
        Facing::Right => x + TICK + GAP,
    };
    words.at(Point::new(left, y - words.height / 2.))
}

fn add(sketch: &mut Sketch<'_, '_>, name: &str, shapes: Vec<Shape>) -> Result<(), RenderError> {
    sketch.add_element(Element {
        name: name.to_owned(),
        shapes,
        ..Element::new("", "chart-axis")
    })
}
