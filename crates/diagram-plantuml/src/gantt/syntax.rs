//! What a line of a Gantt diagram says. Commands follow PlantUML MIT gantt.lang and gantt.command.
//! Copyright 2009-2024 Arnaud Roques.
use super::time::{Day, Moment, Weekday};
pub(crate) use crate::kit::line::{LineLook, Link};

/// A day given by a date or counted from something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum When {
    Day(Day),
    Moment(Moment),
    /// `D+3`, or `3 days after start`.
    FromStart(i32),
    /// `T+3`.
    FromToday(i32),
    /// `E+3`.
    FromEnd(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    Start,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Counting {
    EveryDay,
    WorkingDays,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Span {
    pub days: i32,
    pub weeks: i32,
    pub months: i32,
    pub seconds: i32,
}

impl Span {
    pub fn of(count: f64, unit: Unit) -> Self {
        let count = count.round().clamp(0., 100_000.) as i32;
        let none = Self::default();
        match unit {
            Unit::Second => Self {
                seconds: count,
                ..none
            },
            Unit::Minute => Self {
                seconds: count.saturating_mul(60),
                ..none
            },
            Unit::Hour => Self {
                seconds: count.saturating_mul(3600),
                ..none
            },
            Unit::Day => Self {
                days: count,
                ..none
            },
            Unit::Week => Self {
                weeks: count,
                ..none
            },
            Unit::Month => Self {
                months: count,
                ..none
            },
        }
    }

    pub fn and(self, other: Self) -> Self {
        Self {
            days: self.days.saturating_add(other.days),
            weeks: self.weeks.saturating_add(other.weeks),
            months: self.months.saturating_add(other.months),
            seconds: self.seconds.saturating_add(other.seconds),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
}

/// `3 working days after [A]'s end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reference<'i> {
    pub task: &'i str,
    pub edge: Edge,
    /// Negative before the edge.
    pub offset: Offset,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Offset {
    pub span: Span,
    pub side: Side,
    pub counting: Counting,
}

impl Offset {
    pub const NONE: Self = Self {
        span: Span {
            days: 0,
            weeks: 0,
            months: 0,
            seconds: 0,
        },
        side: Side::After,
        counting: Counting::EveryDay,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Before,
    After,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Place<'i> {
    At(When),
    By(Reference<'i>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Days {
    One(When),
    Range(When, When),
    /// `2020/07/01 and 5 days`: the day and that many after it.
    Following(When, i32),
    /// `then 5 days`: after the last coloured or named day.
    Then(i32),
}

/// A fill and an outline colour, as written.
pub(crate) type Colors<'i> = (&'i str, Option<&'i str>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opening {
    Open,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Phrase<'i> {
    Lasts(Span),
    Starts(Place<'i>, Link<'i>),
    Ends(Place<'i>),
    Happens(Place<'i>),
    Occurs(&'i str, &'i str),
    Colored(Colors<'i>),
    /// Colours at no and at full completion.
    ColoredByCompletion(Colors<'i>, Colors<'i>),
    Completed(f64),
    Deleted,
    Pauses(Days),
    PausesUntil(When, Reference<'i>),
    PausesOn(Weekday),
    SameRowAs(&'i str),
    LinksTo(&'i str),
    DisplayedAs(&'i str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DayPhrase<'i> {
    Opened(Opening, Option<&'i str>),
    Colored(&'i str),
    Named(&'i str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ResourcePhrase<'i> {
    WorksOn(&'i str),
    OffBefore(When),
    OffAfter(When),
    Off(Days),
    OffOn(Weekday),
    On(Days),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Subject<'i> {
    It,
    Task(TaskHead<'i>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TaskHead<'i> {
    pub order: Order,
    pub name: &'i str,
    pub stereotype: Option<&'i str>,
    pub alias: Option<&'i str>,
    /// As written between braces, such as `Alice:50%`.
    pub resources: Vec<&'i str>,
}

/// Whether a task waits for the one written before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Order {
    Free,
    Then,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrintScale {
    Daily,
    Weekly,
    Monthly,
    Quarterly,
    Yearly,
}

/// What stands at the top of a week.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WeekLabel {
    OfYear,
    DayOfMonth,
    From(i32),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Command<'i> {
    ProjectStarts(When),
    TodayIs(When),
    /// On a day, or on the current one.
    TodayColored(Option<When>, &'i str),
    Task(Subject<'i>, Vec<Phrase<'i>>),
    /// `None` is `they`, the resource named last.
    Resource(Option<&'i str>, Vec<ResourcePhrase<'i>>),
    Days(Days, Vec<DayPhrase<'i>>),
    Weekday(Weekday, Vec<DayPhrase<'i>>),
    Separator(Option<&'i str>),
    VerticalSeparator(Side, Place<'i>),
    /// Seconds of the day between which work is done.
    WorkingHours(i32, i32),
    Print(When, When),
    Scale(PrintScale, Option<WeekLabel>, Option<f64>),
    WeekStarts(Weekday, i32),
    Language(&'i str),
    DefaultCompletion(f64),
    Arrow(&'i str, Link<'i>, &'i str),
    Color(&'i str, Colors<'i>),
    GroupStart(&'i str),
    GroupEnd,
    /// `labels on last column`, which PlantUML no longer follows.
    LabelColumn(&'i str),
}
