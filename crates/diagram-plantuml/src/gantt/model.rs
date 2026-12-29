//! A Gantt chart as told by its commands. Rules follow PlantUML MIT gantt.data and gantt.core.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    calendar::Calendar,
    solve::{Fixed, Plan},
    syntax::{Counting, Edge, LineLook, Offset, PrintScale, Side, Span, WeekLabel},
    time::{DAY_SECONDS, Day, ENGLISH, Language, Moment, Weekday},
};
use crate::{RenderControl, scene::Color};
use std::collections::{BTreeMap, BTreeSet};

/// Days one command may close, colour, name or count.
pub(super) const MOST_DAYS: i32 = 20 * 366;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Paint {
    pub fill: Color,
    pub line: Color,
}

#[derive(Clone, Debug)]
pub(super) struct Note {
    pub text: String,
    pub stereotype: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TaskKind {
    Bar,
    Milestone,
}

#[derive(Clone, Debug)]
pub(super) struct Task {
    pub code: String,
    pub name: String,
    pub stereotype: Option<String>,
    pub kind: TaskKind,
    /// The two facts told last, oldest first.
    pub fixed: Vec<Fixed>,
    /// Positions in [`Chart::workers`] and percentages.
    pub workers: Vec<(usize, i32)>,
    pub completion: f64,
    /// At no and at full completion.
    pub paint: Option<(Paint, Paint)>,
    pub pauses: BTreeSet<Day>,
    pub weekly_pauses: BTreeSet<Weekday>,
    /// The item whose row is shared.
    pub row: Option<usize>,
    pub link: Option<String>,
    /// Drawn instead of a diamond.
    pub symbol: Option<String>,
    pub note: Option<Note>,
}

#[derive(Clone, Debug)]
pub(super) enum Item {
    Task(Box<Task>),
    Separator(Option<String>),
    Group { name: String, children: Vec<usize> },
}

#[derive(Clone, Debug)]
pub(super) struct Dependency {
    pub from: (usize, Edge),
    pub to: (usize, Edge),
    /// How long after `from` the arrow starts to count.
    pub offset: Offset,
    pub color: Option<Color>,
    pub line: Option<LineLook>,
}

#[derive(Clone, Debug)]
pub(super) struct Worker {
    pub name: String,
    pub calendar: Calendar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Column {
    Task,
    Start,
    End,
    Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Part {
    Footer,
    ResourceNames,
    ResourceRows,
    ClosedDays,
}

#[derive(Clone, Debug)]
pub(super) struct Chart {
    /// Once it is cancelled, spans are no longer worked out.
    pub control: RenderControl,
    pub items: Vec<Item>,
    pub dependencies: Vec<Dependency>,
    /// The lines that declare the items.
    pub item_lines: Vec<usize>,
    /// The lines that declare the dependencies.
    pub dependency_lines: Vec<usize>,
    pub workers: Vec<Worker>,
    pub calendar: Calendar,
    /// Days opened or closed for one task, by its code.
    pub exceptions: BTreeMap<String, Calendar>,
    /// Seconds of the day between which work is done; empty is all day.
    pub hours: Vec<(i32, i32)>,
    /// `None` counts days instead of naming dates.
    pub start: Option<Day>,
    pub today: Option<(Day, Color)>,
    pub day_colors: BTreeMap<Day, Color>,
    pub weekday_colors: BTreeMap<Weekday, Color>,
    pub day_names: BTreeMap<Day, String>,
    pub separators: BTreeSet<Day>,
    pub print: Option<(Day, Day)>,
    pub scale: PrintScale,
    pub week_label: WeekLabel,
    pub zoom: f64,
    /// The first day of a week, and how many days the first week of a year has at least.
    pub week: (Weekday, i32),
    pub language: &'static Language,
    pub columns: BTreeSet<Column>,
    pub hidden: BTreeSet<Part>,
    /// Lines that are read and no longer supported.
    pub warnings: Vec<String>,
}

impl Default for Chart {
    fn default() -> Self {
        Self {
            control: RenderControl::default(),
            items: Vec::new(),
            dependencies: Vec::new(),
            item_lines: Vec::new(),
            dependency_lines: Vec::new(),
            workers: Vec::new(),
            calendar: Calendar::default(),
            exceptions: BTreeMap::new(),
            hours: Vec::new(),
            start: None,
            today: None,
            day_colors: BTreeMap::new(),
            weekday_colors: BTreeMap::new(),
            day_names: BTreeMap::new(),
            separators: BTreeSet::new(),
            print: None,
            scale: PrintScale::Daily,
            week_label: WeekLabel::OfYear,
            zoom: 1.,
            week: (Weekday(0), 4),
            language: &ENGLISH,
            columns: BTreeSet::from([Column::Start, Column::End, Column::Duration]),
            hidden: BTreeSet::new(),
            warnings: Vec::new(),
        }
    }
}

impl Chart {
    /// The first day of the project; the epoch when days are only counted.
    pub fn origin(&self) -> Day {
        self.start.unwrap_or(Day(0))
    }

    pub fn is_shown(&self, part: Part) -> bool {
        !self.hidden.contains(&part)
    }

    /// The working time in one day.
    pub fn day_load(&self) -> i64 {
        if self.hours.is_empty() {
            return DAY_SECONDS;
        }
        self.hours
            .iter()
            .map(|(from, to)| i64::from(to - from))
            .sum()
    }

    /// When work on `task` can be done.
    pub fn plan(&self, task: &Task) -> Plan<'_> {
        let calendar = match self.exceptions.get(&task.code) {
            Some(exceptions) => self.calendar.with_exceptions(exceptions),
            None => self.calendar.clone(),
        };
        let workers = task.workers.iter();
        Plan {
            calendar,
            hours: &self.hours,
            pauses: task.pauses.clone(),
            weekly_pauses: task.weekly_pauses.clone(),
            workers: workers
                .map(|(worker, percent)| (&self.workers[*worker].calendar, *percent))
                .collect(),
        }
    }

    /// Start and end of an item; `None` for separators and empty groups.
    pub fn span(&self, item: usize) -> Option<(Moment, Moment)> {
        if self.control.is_cancelled() {
            return None;
        }
        match &self.items[item] {
            Item::Task(task) => Some(self.plan(task).solve(&task.fixed, task.kind)),
            Item::Separator(_) => None,
            Item::Group { children, .. } => children
                .iter()
                .filter_map(|child| self.span(*child))
                .reduce(|one, two| (one.0.min(two.0), one.1.max(two.1))),
        }
    }

    /// When both ends of an arrow are.
    pub fn moments(&self, dependency: &Dependency) -> Option<(Moment, Moment)> {
        let find = |(item, edge): (usize, Edge)| {
            let (start, end) = self.span(item)?;
            Some(match edge {
                Edge::Start => start,
                Edge::End => end,
            })
        };
        let from = self.shift(find(dependency.from)?, dependency.offset);
        Some((from, find(dependency.to)?))
    }

    pub fn count_days(&self, span: Span) -> i32 {
        let weeks = span.weeks.saturating_mul(self.calendar.days_in_week());
        let months = span.months.saturating_mul(30);
        span.days.saturating_add(weeks).saturating_add(months)
    }

    pub fn shift(&self, moment: Moment, offset: Offset) -> Moment {
        let days = self.count_days(offset.span).min(MOST_DAYS);
        match (offset.side, offset.counting) {
            (Side::Before, _) => moment.plus_days(-days),
            (Side::After, Counting::EveryDay) => moment.plus_days(days),
            (Side::After, Counting::WorkingDays) => (1..=MOST_DAYS)
                .map(|days| moment.plus_days(days))
                .filter(|moment| self.calendar.is_open(moment.day()))
                .take(days as usize)
                .last()
                .unwrap_or(moment),
        }
    }

    /// The last day that a task, a colour or a name reaches.
    pub fn last_day(&self) -> Day {
        let ends = (0..self.items.len())
            .filter(|index| matches!(self.items[*index], Item::Task(_)))
            .filter_map(|index| self.span(index))
            .map(|(_, end)| end.plus(-1).day());
        let marked = self.day_colors.keys().chain(self.day_names.keys()).copied();
        ends.chain(marked)
            .max()
            .unwrap_or(self.origin())
            .max(self.origin())
    }
}
