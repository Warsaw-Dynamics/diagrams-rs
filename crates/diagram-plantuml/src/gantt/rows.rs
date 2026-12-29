//! The rows of a chart: bars, milestones, groups and separators.
//! Translated from PlantUML MIT gantt.draw (AbstractTaskDraw, TaskDrawRegular, TaskDrawDiamond,
//! TaskDrawGroup, TaskDrawSeparator, FingerPrint), gantt.data.TaskDrawRegistryData and
//! gantt.data.TimeBoundsData. Copyright 2009-2024 Arnaud Roques.
use super::{
    bar::{Bar, Opens, cut},
    header::write_at,
    model::{Chart, Item, Paint, Part, Task, TaskKind},
    syntax::Edge,
    time::{DAY_SECONDS, Day, Moment},
    timeline::Timeline,
};
use crate::{
    RenderError,
    kit::{
        draw::{
            NOTE_MARGIN, Sketch, Words, area, draw_line, draw_note, draw_polygon, fill_box,
            fill_of, look_of, mix, stroke_of,
        },
        skin::Skin,
    },
    scene::{self, Brush, Color},
    sketch::{Element, Point, Shape},
    style::{Query, Style},
};

/// The height of the shape that spans a group.
const GROUP_HEIGHT: f64 = 10.;
/// The room between the edge of a bar and its title.
const TITLE_GAP: f64 = 6.;
/// How far from a corner of a bar its arrows leave.
const CORNER_GAP: f64 = 8.;

pub(super) enum Body {
    Bar,
    Milestone,
    Group,
    Separator,
}

/// One item with its place.
pub(super) struct Row<'c> {
    pub item: usize,
    pub task: Option<&'c Task>,
    pub body: Body,
    pub style: Style,
    title: Option<Words>,
    note: Option<(Words, Style)>,
    shape_height: f64,
    /// Outside the printed period: it takes room and is not drawn.
    pub is_hidden: bool,
    /// The drawn part of its time.
    pub from: Moment,
    pub to: Moment,
    pub y: f64,
}

pub(super) struct Rows<'c> {
    pub chart: &'c Chart,
    pub line: &'c Timeline<'c>,
    pub rows: Vec<Row<'c>>,
}

impl<'c> Rows<'c> {
    /// Stacks the rows from `top` down.
    pub fn arrange(
        sketch: &mut Sketch<'_, '_>,
        (chart, line): (&'c Chart, &'c Timeline<'c>),
        top: f64,
    ) -> Result<Self, RenderError> {
        let mut rows: Vec<Row<'c>> = Vec::new();
        let mut next = top;
        for item in 0..chart.items.len() {
            sketch.context.budget.charge(rows.len())?;
            let Some(row) = measure(sketch, (chart, line), item)? else {
                continue;
            };
            let row = Row { y: next, ..row };
            if row.shared_row().is_some() {
                let y = find_shared(&rows, &row).map_or(next, |other| other.y);
                rows.push(Row { y, ..row });
                continue;
            }
            let y = clear_notes(&rows, line, &row);
            next = y + row.full_height();
            rows.push(Row { y, ..row });
        }
        let rows = join_later_rows(rows);
        Ok(Self { chart, line, rows })
    }

    pub fn visible(&self) -> impl Iterator<Item = &Row<'c>> {
        self.rows.iter().filter(|row| !row.is_hidden)
    }

    /// Below all rows and notes.
    pub fn bottom(&self) -> f64 {
        let bottoms = self.rows.iter().map(Row::bottom);
        bottoms.fold(0., f64::max)
    }

    /// How far titles and notes reach past the timeline.
    pub fn label_overflow(&self) -> f64 {
        let ends = self
            .visible()
            .map(|row| self.label_end(row) - self.line.end());
        ends.fold(0., f64::max)
    }

    /// The right end of the title if it stands outside its shape, and of the note; 0 without them.
    fn label_end(&self, row: &Row<'_>) -> f64 {
        let title = row.title.as_ref().map_or(0., |title| title.width);
        let outside = match row.body {
            Body::Bar => self.out_x(row, title),
            Body::Milestone => Some(self.milestone_title_x(row)),
            Body::Group => self.group_title_out_x(row, title),
            Body::Separator => None,
        };
        let title_end = outside.map_or(0., |x| x + title);
        let note = row.note.as_ref();
        let note_end = note.map_or(0., |(words, _)| {
            self.line.x(row.from) + words.width + NOTE_MARGIN.0
        });
        title_end.max(note_end)
    }

    /// Where the title of a bar that has no room for it starts.
    fn out_x(&self, row: &Row<'_>, title: f64) -> Option<f64> {
        let from = self.line.x(row.from) + TITLE_GAP;
        let to = self.line.x(row.to) - TITLE_GAP;
        let gap = if self.has_arrow_at_right(row.item) {
            18.
        } else {
            8.
        };
        (to - from <= title).then_some(to + gap)
    }

    fn milestone_title_x(&self, row: &Row<'_>) -> f64 {
        let from = self.line.x(row.from);
        let to = from + self.line.width(row.from.day());
        let spare = to - from - diamond_size(&row.style);
        to - spare / 2. + row.style.padding.left
    }

    /// The left and right end of a group, which reaches a day beyond its last task.
    fn group_ends(&self, row: &Row<'_>) -> (f64, f64) {
        (
            self.line.x(row.from),
            self.line.x(row.to) + self.line.width(row.to.day()),
        )
    }

    fn group_title_out_x(&self, row: &Row<'_>, title: f64) -> Option<f64> {
        let (from, to) = self.group_ends(row);
        let (from, to) = (from + TITLE_GAP, to - TITLE_GAP);
        (to - from <= title).then_some(to + TITLE_GAP)
    }

    /// Where arrows that do not turn meet this side.
    pub fn side_x(&self, row: &Row<'_>, side: Edge) -> f64 {
        match (side, &row.body) {
            (Edge::Start, _) => self.line.x(row.from),
            (Edge::End, Body::Milestone) => self.line.x(row.from) + self.line.width(row.from.day()),
            (Edge::End, Body::Group) => self.group_ends(row).1,
            (Edge::End, _) => self.line.x(row.to),
        }
    }

    /// Where arrows leave the bottom or the top near this side.
    pub fn corner_x(&self, row: &Row<'_>, side: Edge) -> f64 {
        let (from, to) = (self.line.x(row.from), self.line.x(row.to));
        let first_middle = (from + from + self.line.width(row.from.day())) / 2.;
        match (side, &row.body) {
            (Edge::End, Body::Bar) => to - CORNER_GAP,
            (Edge::Start, Body::Bar) if from + CORNER_GAP <= to => from + CORNER_GAP,
            (Edge::End, Body::Group) => (to + to + self.line.width(row.to.day())) / 2.,
            _ => first_middle,
        }
    }

    pub fn find(&self, item: usize) -> Option<&Row<'c>> {
        self.rows.iter().find(|row| row.item == item)
    }

    /// Whether an arrow comes to the right edge of a task, where its title would stand.
    fn has_arrow_at_right(&self, item: usize) -> bool {
        self.chart.dependencies.iter().any(|dependency| {
            let ends_here = dependency.to == (item, Edge::End);
            ends_here || (dependency.from == (item, Edge::End) && dependency.to.1 == Edge::End)
        })
    }

    pub fn draw(&self, sketch: &mut Sketch<'_, '_>) -> Result<(), RenderError> {
        for row in self.visible() {
            let (kind, shapes) = match row.body {
                Body::Bar => ("gantt-bar", self.draw_bar(sketch, row)),
                Body::Milestone => ("gantt-milestone", self.draw_milestone(sketch, row)?),
                Body::Group => ("gantt-group", self.draw_group(row)),
                Body::Separator => ("gantt-separator", self.draw_separator(row)),
            };
            let note = self.draw_note(row);
            sketch.add_element(Element {
                name: self.write_dates(row),
                owner: row.task.map_or_else(String::new, |task| task.code.clone()),
                link: row.task.and_then(|task| task.link.clone()),
                shapes,
                ..Element::new("", kind)
            })?;
            sketch.add("gantt-note", note)?;
        }
        Ok(())
    }

    /// The days of a task as `2026-11-02/2026-11-04`, the end exclusive; one day for a milestone.
    fn write_dates(&self, row: &Row<'_>) -> String {
        let write = |moment: Moment| {
            let civil = moment.day().civil();
            match self.chart.start {
                Some(_) => format!("{:04}-{:02}-{:02}", civil.year, civil.month, civil.day),
                None => (moment.day().0 + 1).to_string(),
            }
        };
        match row.body {
            Body::Bar => format!("{}/{}", write(row.from), write(row.to)),
            Body::Milestone => write(row.from),
            _ => String::new(),
        }
    }

    fn draw_note(&self, row: &Row<'_>) -> Vec<Shape> {
        let Some((words, style)) = &row.note else {
            return Vec::new();
        };
        let at = Point::new(self.line.x(row.from), row.y + row.full_height());
        draw_note(at, words, style)
    }

    /// Days in which nothing is done, as spans from left to right.
    fn gaps(&self, row: &Row<'_>, task: &Task) -> Vec<(f64, f64)> {
        let plan = self.chart.plan(task);
        let days = (row.from.day().0..=row.to.day().0).map(Day);
        days.filter(|day| plan.is_paused(*day) || !plan.calendar.is_open(*day))
            .map(|day| (self.line.day_x(day), self.line.day_end(day)))
            .collect()
    }

    fn draw_bar(&self, sketch: &Sketch<'_, '_>, row: &Row<'_>) -> Vec<Shape> {
        let Some(task) = row.task else {
            return Vec::new();
        };
        let margin = row.style.margin;
        let ends = (
            self.line.x(row.from) + margin.left,
            self.line.x(row.to) - margin.right,
        );
        let is_cut = self.chart.print.is_some();
        let bar = Bar {
            segments: cut(ends, &self.gaps(row, task)),
            top: row.y + margin.top,
            height: row.shape_height,
            round: row.style.round_corner,
            completion: task.completion,
            look: self.task_look(sketch, row, task),
            undone: self
                .skin_of(sketch, row)
                .find(&["ganttDiagram", "undone"])
                .background,
            opens: Opens {
                left: is_cut && row.from == self.line.first.start(),
                right: is_cut && row.to == self.line.last.plus(1).start(),
            },
        };
        bar.draw().into_iter().chain(self.draw_title(row)).collect()
    }

    fn skin_of(&self, sketch: &Sketch<'_, '_>, row: &Row<'_>) -> Skin {
        sketch.skin.as_of(self.chart.item_lines[row.item])
    }

    fn task_look(&self, sketch: &Sketch<'_, '_>, row: &Row<'_>, task: &Task) -> scene::Style {
        let Some((none, full)) = task.paint else {
            let unstarted = self
                .skin_of(sketch, row)
                .find(&["ganttDiagram", "task", "unstarted"]);
            let look = look_of(&row.style);
            let fill = match (&unstarted.background, look.fill.clone()) {
                (Brush::Solid(from), Some(Brush::Solid(to))) => {
                    Some(mix(*from, to, task.completion).into())
                }
                (_, fill) => fill,
            };
            return scene::Style { fill, ..look };
        };
        let Paint { fill, line } = Paint {
            fill: mix(none.fill, full.fill, task.completion),
            line: mix(none.line, full.line, task.completion),
        };
        let stroke = stroke_of(&Style {
            line_color: line,
            ..row.style.clone()
        });
        scene::Style {
            fill: Some(fill.into()),
            stroke,
        }
    }

    fn draw_title(&self, row: &Row<'_>) -> Option<Shape> {
        let title = row.title.as_ref()?;
        let inside = self.line.x(row.from) + TITLE_GAP;
        let x = self.out_x(row, title.width).unwrap_or(inside);
        let y = row.y + row.style.margin.top + row.style.padding.top;
        write_at(title, &row.style, Point::new(x, y))
    }

    fn draw_milestone(
        &self,
        sketch: &mut Sketch<'_, '_>,
        row: &Row<'_>,
    ) -> Result<Vec<Shape>, RenderError> {
        let (Some(task), Some(title)) = (row.task, &row.title) else {
            return Ok(Vec::new());
        };
        let top = row.y + row.style.margin.top;
        let size = diamond_size(&row.style);
        let from = self.line.x(row.from);
        let left = from + (self.line.width(row.from.day()) - size) / 2.;
        let shape = match &task.symbol {
            Some(symbol) => sketch.words(symbol, &row.style)?.at(Point::new(from, top)),
            None => {
                let half = size / 2.;
                let middle = Point::new(left + half, top + half);
                let corners = [(0., -half), (half, 0.), (0., half), (-half, 0.)];
                let corners = corners.map(|(x, y)| Point::new(middle.x + x, middle.y + y));
                draw_polygon(&corners, self.task_look(sketch, row, task))
            }
        };
        let y = top + (row.shape_height - title.height) / 2.;
        let title = write_at(
            title,
            &row.style,
            Point::new(self.milestone_title_x(row), y),
        );
        Ok([shape].into_iter().chain(title).collect())
    }

    fn draw_group(&self, row: &Row<'_>) -> Vec<Shape> {
        let (left, right) = self.group_ends(row);
        let (from, to) = (left + row.style.margin.left, right - row.style.margin.right);
        let top = row.y + row.full_height() - GROUP_HEIGHT;
        let (thin_top, thin_bottom) = (GROUP_HEIGHT / 2. - 1., GROUP_HEIGHT / 2. + 1.);
        let outline = [
            (from, 0.),
            (from + TITLE_GAP, thin_top),
            (to - TITLE_GAP, thin_top),
            (to, 0.),
            (to, GROUP_HEIGHT),
            (to - TITLE_GAP, thin_bottom),
            (from + TITLE_GAP, thin_bottom),
            (from, GROUP_HEIGHT),
        ];
        let outline = outline.map(|(x, y)| Point::new(x, top + y));
        let look =
            scene::Style::filled(Color::BLACK).with_stroke(scene::Stroke::solid(Color::BLACK, 1.));
        let title = row.title.as_ref().and_then(|title| {
            let at = match self.group_title_out_x(row, title.width) {
                Some(x) => Point::new(x, row.y + row.full_height() - title.height),
                None => {
                    let (from, to) = (left + TITLE_GAP, right - TITLE_GAP);
                    Point::new(from + (to - from - title.width) / 2., row.y)
                }
            };
            write_at(title, &row.style, at)
        });
        [draw_polygon(&outline, look)]
            .into_iter()
            .chain(title)
            .collect()
    }

    fn draw_separator(&self, row: &Row<'_>) -> Vec<Shape> {
        let (margin, padding) = (row.style.margin, row.style.padding);
        let (width, height) = row
            .title
            .as_ref()
            .map_or((0., 0.), |title| (title.width, title.height));
        let end = self.line.end();
        let top = row.y + margin.top;
        let area = area(0., top, end, padding.top + height + padding.bottom);
        let back = fill_of(&row.style).map(|brush| fill_box(area, brush));
        let middle = top + padding.top + height / 2.;
        let after = padding.left + margin.left + width + margin.right;
        let runs = match width > 0. {
            true => vec![(0., padding.left), (after, end - 1.)],
            false => vec![(0., end)],
        };
        let stroke = stroke_of(&row.style);
        let lines = runs.into_iter().filter_map(|(from, to)| {
            let ends = [Point::new(from, middle), Point::new(to, middle)];
            Some(draw_line(&ends, stroke.clone()?))
        });
        let at = Point::new(margin.left + padding.left, top + padding.top);
        let title = row
            .title
            .as_ref()
            .and_then(|title| write_at(title, &row.style, at));
        back.into_iter().chain(lines).chain(title).collect()
    }
}

/// The row that `row` shares, among `rows`.
fn find_shared<'r, 'c>(rows: &'r [Row<'c>], row: &Row<'_>) -> Option<&'r Row<'c>> {
    let shared = row.shared_row()?;
    rows.iter().find(|other| other.item == shared)
}

/// The place of the row that a task shares, however many others lead to it.
fn find_place(rows: &[Row<'_>], row: &Row<'_>) -> Option<f64> {
    let mut owner = row;
    for _ in rows {
        if owner.shared_row().is_none() {
            return Some(owner.y);
        }
        owner = find_shared(rows, owner)?;
    }
    None
}

/// Puts tasks into the rows of those that stand after them.
fn join_later_rows(rows: Vec<Row<'_>>) -> Vec<Row<'_>> {
    let places: Vec<f64> = rows
        .iter()
        .map(|row| find_place(&rows, row).unwrap_or(row.y))
        .collect();
    let placed = rows.into_iter().zip(places);
    placed.map(|(row, y)| Row { y, ..row }).collect()
}

/// Where `row` can stand: at its place or below the notes of earlier rows that are in its way.
fn clear_notes(rows: &[Row<'_>], line: &Timeline<'_>, row: &Row<'_>) -> f64 {
    let from = line.x(row.from);
    let bottom = row.y + row.full_height();
    // As in the original, separators and milestones are taken for larger than they are.
    let (from, to, bottom) = match row.body {
        Body::Separator => (0., line.end(), row.y + bottom),
        Body::Milestone => (from, from + from + row.full_height(), row.y + bottom),
        Body::Group => (from, line.x(row.to) + line.width(row.to.day()), bottom),
        Body::Bar => (from, line.x(row.to), bottom),
    };
    let notes = rows.iter().filter(|other| matches!(other.body, Body::Bar));
    let in_the_way = notes.filter(|other| {
        let Some((words, _)) = &other.note else {
            return false;
        };
        let left = line.x(other.from);
        let is_beside = left >= to || from >= left + words.width + NOTE_MARGIN.0;
        let is_apart = other.y + other.full_height() >= bottom || row.y >= other.bottom();
        !is_beside && !is_apart
    });
    in_the_way.map(Row::bottom).fold(row.y, f64::max)
}

fn measure<'c>(
    sketch: &mut Sketch<'_, '_>,
    (chart, line): (&'c Chart, &Timeline<'_>),
    item: usize,
) -> Result<Option<Row<'c>>, RenderError> {
    let (printed_from, printed_to) = (line.first.start(), line.last.plus(1).start());
    let span = match &chart.items[item] {
        Item::Separator(_) => Some((printed_from, printed_to)),
        _ => chart.span(item),
    };
    let Some((from, to)) = span else {
        return Ok(None);
    };
    let is_task = !matches!(chart.items[item], Item::Separator(_));
    let is_outside = to.plus(-DAY_SECONDS) < printed_from || from > printed_to.plus(-1);
    let is_hidden = chart.print.is_some() && is_task && is_outside;
    let (from, to) = match chart.print {
        Some(_) => (from.max(printed_from), to.min(printed_to)),
        None => (from, to),
    };
    let (body, name) = match &chart.items[item] {
        Item::Task(task) if task.kind == TaskKind::Milestone => (Body::Milestone, "milestone"),
        Item::Task(_) => (Body::Bar, "task"),
        Item::Group { .. } => (Body::Group, "task"),
        Item::Separator(_) => (Body::Separator, "separator"),
    };
    let (title, task) = match &chart.items[item] {
        Item::Task(task) => (Some(write_title(chart, task)), Some(task.as_ref())),
        Item::Group { name, .. } => (Some(name.clone()), None),
        Item::Separator(text) => (text.clone(), None),
    };
    let stereotype = task.and_then(|task| task.stereotype.clone());
    let query = Query::new(&["ganttDiagram", name]).with_stereotypes(stereotype.as_slice());
    let skin = sketch.skin.as_of(chart.item_lines[item]);
    let style = skin.style(&query);
    let note = task.and_then(|task| task.note.as_ref());
    let note = note.map(|note| -> Result<_, RenderError> {
        let query = Query::new(&["ganttDiagram", "note"]);
        let style = skin.style(&query.with_stereotypes(note.stereotype.as_slice()));
        Ok((sketch.words(&note.text, &style)?, style))
    });
    let title = title.map(|title| sketch.words(&title, &style)).transpose();
    let row = Row {
        item,
        task,
        body,
        note: note.transpose()?,
        title: title?,
        style,
        shape_height: 0.,
        is_hidden,
        from,
        to,
        y: 0.,
    };
    Ok(Some(Row {
        shape_height: measure_shape(line, &row),
        ..row
    }))
}

fn measure_shape(line: &Timeline<'_>, row: &Row<'_>) -> f64 {
    let (width, height) = row
        .title
        .as_ref()
        .map_or((0., 0.), |title| (title.width, title.height));
    let room =
        line.x(row.to) + line.width(row.to.day()) - TITLE_GAP - (line.x(row.from) + TITLE_GAP);
    match row.body {
        Body::Milestone => height.max(diamond_size(&row.style)),
        Body::Group if room > width => height + 2.,
        Body::Group => height,
        _ => row.style.padding.top + height + row.style.padding.bottom,
    }
}

/// The name of a task with who works on it.
fn write_title(chart: &Chart, task: &Task) -> String {
    if !chart.is_shown(Part::ResourceNames) {
        return task.name.clone();
    }
    let workers = task.workers.iter().map(|(worker, percent)| {
        let name = &chart.workers[*worker].name;
        match percent {
            100 => format!("{{{name}}}"),
            _ => format!("{{{name}:{percent}%}}"),
        }
    });
    let parts: Vec<_> = std::iter::once(task.name.clone()).chain(workers).collect();
    parts.join(" ")
}

fn diamond_size(style: &Style) -> f64 {
    f64::from(style.font.size / 2 * 2)
}

impl Row<'_> {
    pub fn full_height(&self) -> f64 {
        self.style.margin.top + self.shape_height + self.style.margin.bottom
    }

    fn shared_row(&self) -> Option<usize> {
        self.task.and_then(|task| task.row)
    }

    /// The lower end of the row or of its note.
    fn bottom(&self) -> f64 {
        let note = self.note.as_ref();
        self.y + self.full_height() + note.map_or(0., |(words, _)| words.height + NOTE_MARGIN.1)
    }

    /// Where arrows meet a side of the shape: its top, middle and bottom.
    pub fn levels(&self) -> [f64; 3] {
        let top = self.y + self.style.margin.top;
        let bottom = top + self.shape_height;
        let is_diamond = self.task.is_some_and(|task| task.symbol.is_none());
        match self.body {
            Body::Milestone if is_diamond => [top + diamond_size(&self.style) / 2.; 3],
            Body::Milestone => [(top + bottom) / 2.; 3],
            _ => [top, (top + bottom) / 2., bottom],
        }
    }

    /// How far an outgoing arrow starts inside the time of the task.
    pub fn inset(&self) -> f64 {
        match self.body {
            Body::Milestone => diamond_size(&self.style) / 2.,
            Body::Bar => self.style.margin.left,
            _ => 0.,
        }
    }

    /// Whether one of the two is displayed on the row of the other.
    pub fn shares_row_with(&self, other: &Self) -> bool {
        self.shared_row() == Some(other.item) || other.shared_row() == Some(self.item)
    }
}
