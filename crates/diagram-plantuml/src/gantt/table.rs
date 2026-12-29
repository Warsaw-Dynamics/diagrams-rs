//! The dates of tasks to the left of a chart, and the load of resources below it.
//! Follows PlantUML MIT gantt.GanttTaskTable and gantt.draw.ResourceDrawNumbers.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    header::write_at,
    model::{Chart, Column, Item, Part, Task},
    rows::Rows,
    time::{DAY_SECONDS, Day, Moment},
};
use crate::{
    RenderError,
    kit::draw::{Sketch, Words, draw_line},
    scene::{Color, Stroke},
    sketch::{Point, Shape},
    style::Style,
};

const PADDING: f64 = 5.;
const RESOURCE_HEIGHT: f64 = 32.;
/// The largest load, in percent, that is not marked.
const FULL_LOAD: i32 = 100;

pub(super) struct Table {
    /// The left edges of the columns and the right edge of the last.
    edges: Vec<f64>,
    header: Vec<Words>,
    /// The middle of the row and its cells.
    rows: Vec<(f64, Vec<Words>)>,
    style: Style,
}

impl Table {
    pub fn measure(sketch: &mut Sketch<'_, '_>, rows: &Rows<'_>) -> Result<Self, RenderError> {
        let style = sketch.skin.find(&["ganttDiagram", "timeline"]);
        let chart = rows.chart;
        let header = write_header(chart);
        let header = measure_all(sketch, &header, &style)?;
        let mut cells = Vec::new();
        for row in rows.visible() {
            if let (Some(task), Some(span)) = (row.task, chart.span(row.item)) {
                let texts: Vec<_> = chart
                    .columns
                    .iter()
                    .map(|column| write_cell(chart, (task, span), *column))
                    .collect();
                let middle = row.y + row.full_height() / 2.;
                cells.push((middle, measure_all(sketch, &texts, &style)?));
            }
        }
        let widths = (0..header.len()).map(|column| {
            let column = cells.iter().map(|(_, cells)| cells[column].width);
            column.fold(0., f64::max)
        });
        let widths = widths
            .zip(&header)
            .map(|(width, head)| width.max(head.width));
        let edges = widths.scan(0., |x, width| {
            *x += width + 2. * PADDING;
            Some(*x)
        });
        Ok(Self {
            edges: std::iter::once(0.).chain(edges).collect(),
            header,
            rows: cells,
            style,
        })
    }

    pub fn width(&self) -> f64 {
        self.edges.last().copied().unwrap_or(0.)
    }

    /// The table with its right edge at 0, under a header of `head` and down to `bottom`.
    pub fn draw(&self, head: f64, bottom: f64) -> Vec<Shape> {
        let left = -self.width();
        let rule = |from: Point, to: Point| {
            draw_line(&[from, to], Stroke::solid(self.style.line_color, 1.))
        };
        let across = [0., head, bottom].map(|y| rule(Point::new(left, y), Point::new(0., y)));
        let down = self.edges.iter().map(|x| {
            let x = left + x;
            rule(Point::new(x, 0.), Point::new(x, bottom))
        });
        let rows = self.rows.iter().map(|(middle, cells)| (*middle, cells));
        let texts = std::iter::once((head / 2., &self.header))
            .chain(rows)
            .flat_map(|(middle, cells)| {
                cells.iter().zip(&self.edges).filter_map(move |(cell, x)| {
                    let at = Point::new(left + x + PADDING, middle - cell.height / 2.);
                    write_at(cell, &self.style, at)
                })
            });
        across.into_iter().chain(down).chain(texts).collect()
    }
}

fn measure_all(
    sketch: &mut Sketch<'_, '_>,
    texts: &[String],
    style: &Style,
) -> Result<Vec<Words>, RenderError> {
    texts.iter().map(|text| sketch.words(text, style)).collect()
}

fn write_header(chart: &Chart) -> Vec<String> {
    let [task, start, end, duration] = chart.language.columns;
    let columns = chart.columns.iter().map(|column| match column {
        Column::Task => task,
        Column::Start => start,
        Column::End => end,
        Column::Duration => duration,
    });
    columns.map(str::to_owned).collect()
}

fn write_cell(chart: &Chart, (task, span): (&Task, (Moment, Moment)), column: Column) -> String {
    let (start, end) = span;
    match column {
        Column::Task => task.name.clone(),
        Column::Start => write_moment(chart, start),
        // The end is the first moment after the task: at midnight, the day before is the last one.
        Column::End if end.seconds_of_day() == 0 => write_day(chart, end.plus(-1).day()),
        Column::End => write_moment(chart, end),
        Column::Duration => chart.language.duration(end.0 - start.0),
    }
}

fn write_day(chart: &Chart, day: Day) -> String {
    match chart.start {
        Some(_) => chart.language.month_and_day(day),
        None => chart.language.day_number(day.0 + 1),
    }
}

fn write_moment(chart: &Chart, moment: Moment) -> String {
    let day = write_day(chart, moment.day());
    let seconds = moment.seconds_of_day();
    let (hours, minutes) = (seconds / 3600, seconds % 3600 / 60);
    match seconds % 60 {
        _ if seconds == 0 => day,
        0 => format!("{day} {hours:02}:{minutes:02}"),
        seconds => format!("{day} {hours:02}:{minutes:02}:{seconds:02}"),
    }
}

/// The height of the load of all resources.
pub(super) fn resources_height(chart: &Chart) -> f64 {
    if chart.is_shown(Part::ResourceRows) && !chart.items.is_empty() {
        return RESOURCE_HEIGHT * chart.workers.len() as f64;
    }
    0.
}

/// A row for each resource with how much of it is used, from `top` down.
pub(super) fn draw_resources(
    sketch: &mut Sketch<'_, '_>,
    rows: &Rows<'_>,
    top: f64,
) -> Result<(), RenderError> {
    if resources_height(rows.chart) == 0. {
        return Ok(());
    }
    for worker in 0..rows.chart.workers.len() {
        let y = top + RESOURCE_HEIGHT * worker as f64;
        let shapes = draw_resource(sketch, (rows, worker), y)?;
        sketch.add("gantt-resource", shapes)?;
    }
    Ok(())
}

fn draw_resource(
    sketch: &mut Sketch<'_, '_>,
    (rows, worker): (&Rows<'_>, usize),
    y: f64,
) -> Result<Vec<Shape>, RenderError> {
    let base = sketch.skin.find(&["ganttDiagram"]);
    let ink = Color::from(base.font.color);
    let resized = |size: u16, color: Color| {
        let mut style = base.clone();
        style.font.size = size;
        style.font.color = color.into();
        style.font.family = "serif".into();
        style
    };
    let name = sketch.words(&rows.chart.workers[worker].name, &resized(13, ink))?;
    let under = y + name.height;
    let end = rows.line.x(rows.line.last.plus(1).start().plus(-1));
    let ends = [Point::new(0., under), Point::new(end, under)];
    let mut shapes = vec![
        name.at(Point::new(0., y)),
        draw_line(&ends, Stroke::solid(ink, 1.)),
    ];
    let days = rows.line.last.0.saturating_sub(rows.line.first.0).max(0) as usize;
    sketch
        .context
        .budget
        .charge(days * rows.chart.items.len())?;
    for period in list_loads(rows, worker) {
        let color = if period.is_overloaded {
            Color::from_rgb(0xff0000)
        } else {
            ink
        };
        let words = sketch.words(&period.load.to_string(), &resized(9, color))?;
        let x = (period.from + period.to - words.width) / 2.;
        shapes.push(words.at(Point::new(x, y + 16.)));
    }
    Ok(shapes)
}

/// The mean load of the days that have one.
struct Load {
    load: i32,
    is_overloaded: bool,
    from: f64,
    to: f64,
}

fn list_loads(rows: &Rows<'_>, worker: usize) -> Vec<Load> {
    let days: Vec<_> = rows.line.days().collect();
    let loads: Vec<_> = load_days(rows, worker, &days);
    let all: Vec<_> = days.into_iter().zip(loads).collect();
    all.split_inclusive(|(day, _)| rows.line.is_last_of_period(*day))
        .filter_map(|period| {
            let used: Vec<_> = period
                .iter()
                .map(|(_, load)| *load)
                .filter(|load| *load > 0)
                .collect();
            let ((first, _), (last, _)) = (period.first()?, period.last()?);
            let count = f64::from(u32::try_from(used.len()).ok().filter(|count| *count > 0)?);
            Some(Load {
                load: (f64::from(used.iter().sum::<i32>()) / count).round() as i32,
                is_overloaded: used.iter().any(|load| *load > FULL_LOAD),
                from: rows.line.day_x(*first),
                to: rows.line.day_end(*last),
            })
        })
        .collect()
}

fn load_days(rows: &Rows<'_>, worker: usize, days: &[Day]) -> Vec<i32> {
    let chart = rows.chart;
    let calendar = &chart.workers[worker].calendar;
    let shares: Vec<_> = (0..chart.items.len())
        .filter_map(|index| match &chart.items[index] {
            Item::Task(task) => {
                let (_, percent) = task.workers.iter().find(|(known, _)| *known == worker)?;
                Some((chart.span(index)?, chart.plan(task), *percent))
            }
            _ => None,
        })
        .collect();
    let load = |day: &Day| {
        let moment = day.start();
        let active = shares.iter().filter(|((start, end), plan, _)| {
            *start <= moment && moment <= end.plus(-DAY_SECONDS) && !plan.is_paused(*day)
        });
        match calendar.is_open(*day) {
            true => active.map(|(_, _, percent)| percent).sum(),
            false => 0,
        }
    };
    days.iter().map(load).collect()
}
