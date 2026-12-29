//! Gantt charts. Behaviour and look follow PlantUML MIT gantt.*. Copyright 2009-2024 Arnaud Roques.
mod arrows;
mod bar;
mod build;
mod calendar;
mod header;
pub(super) mod lexer;
mod model;
mod rows;
mod solve;
pub(super) mod syntax;
mod table;
pub(super) mod time;
mod timeline;

use super::{
    kit::{
        Input,
        draw::{Sketch, area, fill_box, fill_of},
        report::{Report, Statement, list_statements},
    },
    parser,
    sketch::{Frame, Point},
};
use crate::RenderError;
use build::Builder;
use header::{Header, Looks};
use model::{Chart, Column, Note, Part};
use rows::Rows;
use table::Table;
use time::Moment;
use timeline::Timeline;

/// How much wider than its digits a day is.
const DAY_WIDTH_FACTOR: f64 = 1.6;
/// The room right of everything.
const PAGE_MARGIN: f64 = 20.;

pub(super) fn draw(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let (chart, diagnostics) = read(input, sketch)?;
    let day_font = sketch.skin.find(&["ganttDiagram", "timeline", "day"]).font;
    let line = Timeline::new(&chart, f64::from(day_font.size) * DAY_WIDTH_FACTOR)?;
    sketch.context.budget.checkpoint()?;
    let header = Header {
        chart: &chart,
        line: &line,
        looks: Looks::find(sketch),
    };
    draw_chart(sketch, &header)?;
    Ok(diagnostics)
}

fn draw_chart(sketch: &mut Sketch<'_, '_>, header: &Header<'_>) -> Result<(), RenderError> {
    let (chart, line, head) = (header.chart, header.line, header.height());
    let rows = Rows::arrange(sketch, (chart, line), head)?;
    let body_end = if rows.rows.is_empty() {
        head
    } else {
        rows.bottom()
    };
    let bottom = body_end + table::resources_height(chart);
    let table = Table::measure(sketch, &rows)?;
    let has_footer = chart.is_shown(Part::Footer);
    let foot = if has_footer {
        header.footer_height()
    } else {
        0.
    };

    let timeline = sketch.skin.find(&["ganttDiagram", "timeline"]);
    let bands = fill_of(&timeline).map(|brush| {
        [(0., header.calendar_height()), (bottom, foot)]
            .map(|(y, height)| fill_box(area(0., y, line.end(), height), brush.clone()))
    });
    sketch.scene.warnings.extend(chart.warnings.iter().cloned());
    sketch.add("gantt-timeline", bands.into_iter().flatten().collect())?;
    sketch.add("gantt-days", header.draw_days(bottom))?;
    sketch.add("gantt-table", table.draw(head, bottom))?;
    let calendar = header.draw(sketch, bottom)?;
    sketch.add("gantt-calendar", calendar)?;
    arrows::draw(sketch, &rows)?;
    rows.draw(sketch)?;
    table::draw_resources(sketch, &rows, body_end)?;
    if has_footer {
        let calendar = header.draw_footer(sketch, bottom)?;
        sketch.add("gantt-calendar", calendar)?;
    }
    move_right(sketch, table.width());
    let width = table.width() + line.end() + rows.label_overflow() + PAGE_MARGIN;
    sketch.scene.frame = Some(Frame::new(width, bottom + foot, 0.));
    Ok(())
}

/// Makes room for what was drawn left of 0.
fn move_right(sketch: &mut Sketch<'_, '_>, distance: f64) {
    for element in &mut sketch.scene.elements {
        for shape in &mut element.shapes {
            shape.translate(Point::new(distance, 0.));
        }
    }
    sketch.scene.width += distance;
    sketch.scene.min_x = (sketch.scene.min_x + distance).min(0.);
}

/// The chart, and what was left out of it.
fn read(input: &Input<'_>, sketch: &Sketch<'_, '_>) -> Result<(Chart, Vec<String>), RenderError> {
    let budget = &sketch.context.budget;
    let today = budget.now().map(|seconds| Moment(seconds).day());
    let mut builder = Builder::new(budget.color_scheme(), today);
    builder.chart.control = budget.control.clone();
    let mut report = Report::default();
    let statements = list_statements(&input.body);
    let mut rest = statements.as_slice();
    while let Some((statement, after)) = rest.split_first() {
        budget.checkpoint()?;
        rest = after;
        if statement.text.trim().is_empty() {
            continue;
        }
        let outcome = match read_note_head(statement.text) {
            Some(stereotype) => {
                let (note, after) = read_note(after, stereotype);
                rest = after;
                builder.add_note(note)
            }
            None => parser::gantt::parse(statement.text).and_then(|command| builder.apply(command)),
        };
        let chart = &mut builder.chart;
        chart.item_lines.resize(chart.items.len(), statement.line);
        chart
            .dependency_lines
            .resize(chart.dependencies.len(), statement.line);
        match outcome {
            Ok(()) => report.understand(),
            Err(reason) => report.leave_out(*statement, reason),
        }
    }
    let mut chart = builder.chart;
    for visibility in &input.preamble.visibility {
        hide_or_show(&mut chart, &visibility.command, &visibility.target);
    }
    Ok((chart, report.finish(input.body.document)?))
}

/// `note bottom <<stereotype>>`
fn read_note_head(line: &str) -> Option<Option<String>> {
    let lower = line.trim().to_ascii_lowercase();
    let rest = lower
        .strip_prefix("note")?
        .trim_start()
        .strip_prefix("bottom")?;
    let stereotype = rest
        .trim()
        .strip_prefix("<<")
        .and_then(|rest| rest.strip_suffix(">>"));
    (rest.trim().is_empty() || stereotype.is_some()).then(|| stereotype.map(str::to_owned))
}

/// The note up to its `end note`, and the lines after that.
fn read_note<'s, 'd>(
    lines: &'s [Statement<'d>],
    stereotype: Option<String>,
) -> (Note, &'s [Statement<'d>]) {
    let is_end = |line: &Statement<'_>| {
        let words: String = line.text.split_whitespace().collect();
        words.eq_ignore_ascii_case("endnote")
    };
    let length = lines.iter().position(is_end).unwrap_or(lines.len());
    let text: Vec<_> = lines[..length]
        .iter()
        .map(|line| line.text.trim())
        .collect();
    let note = Note {
        text: text.join("\n"),
        stereotype,
    };
    (note, &lines[(length + 1).min(lines.len())..])
}

/// Follows `hide footbox`, `show column task` and the like.
fn hide_or_show(chart: &mut Chart, command: &str, target: &str) {
    let words: Vec<_> = target
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let part = match words[..] {
        ["footbox"] => Part::Footer,
        ["closed"] => Part::ClosedDays,
        [resources, "names" | "name"] if resources.starts_with("res") => Part::ResourceNames,
        [resources, "footbox"] if resources.starts_with("res") => Part::ResourceRows,
        ["column", name] => return hide_or_show_column(chart, command, name),
        _ => return,
    };
    match command.eq_ignore_ascii_case("hide") {
        true => chart.hidden.insert(part),
        false => chart.hidden.remove(&part),
    };
}

fn hide_or_show_column(chart: &mut Chart, command: &str, name: &str) {
    let column = match name {
        "task" => Column::Task,
        "start" => Column::Start,
        "end" => Column::End,
        "duration" => Column::Duration,
        _ => return,
    };
    match command.eq_ignore_ascii_case("hide") {
        true => chart.columns.remove(&column),
        false => chart.columns.insert(column),
    };
}
