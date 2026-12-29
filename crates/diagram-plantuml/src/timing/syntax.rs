//! What a line of a timing diagram says. Commands follow PlantUML MIT timingdiagram.command.
//! Copyright 2009-2024 Arnaud Roques.
use super::time::Instant;
use crate::{gantt::time::Day, kit::line::Link};

/// A time as written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stamp<'i> {
    At(Instant),
    /// `+5`: counted from the current time.
    After(Instant),
    /// `1:30:00`
    Clock(Instant),
    Date(Day),
    /// `:name+5`
    Mark(&'i str, Option<Instant>),
    /// `clk*3`: the start of that period of a clock.
    Beat(&'i str, i64),
}

/// How the course of a player is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind<'i> {
    Robust,
    Concise,
    Rectangle,
    Binary,
    /// The lowest and the highest value.
    Analog(Option<(&'i str, &'i str)>),
    Clock(Rhythm),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rhythm {
    pub period: Instant,
    /// How long a period is high; half of it when 0.
    pub pulse: Instant,
    pub offset: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spacing {
    Normal,
    Compact,
}

/// The name of a player, with what stands around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Name<'i> {
    pub code: &'i str,
    pub title: Option<&'i str>,
    pub stereotype: Option<&'i str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Player<'i> {
    pub kind: Kind<'i>,
    pub spacing: Spacing,
    pub name: Name<'i>,
    pub color: Option<&'i str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct State<'i> {
    pub name: &'i str,
    /// The second one in `{low,high}`.
    pub other: Option<&'i str>,
    pub color: Option<&'i str>,
    pub comment: Option<&'i str>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Axis {
    #[default]
    Automatic,
    /// With a tick at every time of the document, by its name.
    Manual,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    Top,
    Bottom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Command<'i> {
    Declare(Player<'i>),
    /// `@5 as :name`
    Go(Stamp<'i>, Option<&'i str>),
    /// `@player`: the lines that follow are about it.
    Turn(&'i str),
    /// `player is state`
    Set(&'i str, State<'i>),
    /// `5 is state`
    SetAt(Stamp<'i>, State<'i>),
    /// `player has state,state`
    Order(&'i str, Vec<&'i str>),
    /// `player has "label" as state`
    Label {
        player: &'i str,
        label: &'i str,
        state: &'i str,
    },
    Message {
        from: (&'i str, Option<Stamp<'i>>),
        to: (&'i str, Option<Stamp<'i>>),
        link: Link<'i>,
        text: Option<&'i str>,
    },
    Constrain {
        player: Option<&'i str>,
        from: Stamp<'i>,
        to: Stamp<'i>,
        link: Link<'i>,
        text: Option<&'i str>,
    },
    Height(&'i str, i32),
    /// Marks the multiples of a number beside an analog player.
    Ticks(&'i str, i32),
    Highlight {
        from: Stamp<'i>,
        to: Stamp<'i>,
        color: Option<&'i str>,
        text: Option<&'i str>,
    },
    Axis(Axis),
    Compact,
    /// So much time takes so many pixels.
    Scale(Instant, i32),
    DateFormat(&'i str),
    Note {
        edge: Edge,
        player: &'i str,
        stereotype: Option<&'i str>,
        text: &'i str,
    },
}

/// `100` with `d`, or `100d` alone.
pub(crate) fn read_scale(count: &str, unit: &str) -> Result<Instant, String> {
    let digits = count.trim_end_matches(char::is_alphabetic);
    let unit = if unit.is_empty() {
        &count[digits.len()..]
    } else {
        unit
    };
    let seconds = match unit {
        "" | "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" | "D" => 86_400,
        "y" | "Y" => 31_557_600,
        _ => return Err(format!("{unit:?} is no unit of time")),
    };
    let count = Instant::read(digits).and_then(|count| count.times(seconds));
    let count = count.filter(|count| *count > Instant::default());
    count.ok_or_else(|| format!("{digits:?} is not a scale"))
}

/// A whole number that is a reasonable size in pixels.
pub(crate) fn read_size(text: &str) -> Result<i32, String> {
    let size = text.parse::<i32>().ok();
    let size = size.filter(|size| (1..=10_000).contains(size));
    size.ok_or_else(|| format!("{text:?} is not a number between 1 and 10000"))
}

/// The words after `with`: `period 10`, `pulse 5`, `offset 2`.
pub(crate) fn read_rhythm(parts: &[(&str, &str)]) -> Result<Rhythm, String> {
    parts
        .iter()
        .try_fold(Rhythm::default(), |rhythm, (key, text)| {
            let time = Instant::read(text).ok_or_else(|| format!("{text:?} is not a number"))?;
            Ok(match *key {
                "period" => Rhythm {
                    period: time,
                    ..rhythm
                },
                "pulse" => Rhythm {
                    pulse: time,
                    ..rhythm
                },
                _ => Rhythm {
                    offset: time,
                    ..rhythm
                },
            })
        })
}
