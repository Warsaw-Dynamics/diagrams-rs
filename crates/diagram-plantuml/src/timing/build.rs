//! Reads the lines of a timing diagram. Translated from PlantUML MIT timingdiagram.TimingDiagram.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    ruler::Ruler,
    syntax::{Axis, Command, Edge, Kind, Player, Spacing, Stamp, State},
    time::{Format, Instant, of_day},
};
use crate::kit::line::Link;
use std::collections::HashMap;

const HIDDEN: &str = "{hidden}";
const FLAT: &str = "{-}";
const UNKNOWN: &str = "{...}";

/// A state from one time on.
#[derive(Clone, Debug)]
pub(super) struct Change {
    pub at: Instant,
    pub state: String,
    /// The second state of two that hold together.
    pub other: Option<String>,
    pub color: Option<String>,
    pub comment: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    Named,
    Hidden,
    Flat,
    Unknown,
}

impl Change {
    pub fn look(&self) -> Look {
        look_of(&self.state)
    }

    pub fn states(&self) -> impl Iterator<Item = &str> {
        [Some(self.state.as_str()), self.other.as_deref()]
            .into_iter()
            .flatten()
    }
}

pub(super) fn look_of(state: &str) -> Look {
    match state {
        HIDDEN => Look::Hidden,
        FLAT => Look::Flat,
        UNKNOWN => Look::Unknown,
        _ => Look::Named,
    }
}

pub(super) struct Constraint {
    pub from: Instant,
    pub to: Instant,
    pub color: Option<String>,
    pub text: String,
}

pub(super) struct Note {
    pub edge: Edge,
    pub at: Option<Instant>,
    pub stereotype: Option<String>,
    pub text: String,
}

/// A player and everything said about it.
pub(super) struct Track {
    pub code: String,
    pub kind: Course,
    pub is_compact: bool,
    pub title: String,
    pub stereotype: Option<String>,
    pub color: Option<String>,
    pub height: Option<i32>,
    pub ticks: Option<i32>,
    /// The states in the order given by the document, by their names there.
    pub labels: Vec<(String, String)>,
    pub initial: Option<Change>,
    /// In the order of time.
    pub changes: Vec<Change>,
    pub constraints: Vec<Constraint>,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Course {
    Robust,
    Concise,
    Rectangle,
    Binary,
    Analog(Option<(String, String)>),
    Clock(super::syntax::Rhythm),
}

pub(super) struct Message {
    pub from: (usize, Option<Instant>),
    pub to: (usize, Option<Instant>),
    pub color: Option<String>,
    pub line: Option<crate::kit::line::LineLook>,
    pub text: String,
}

pub(super) struct Highlight {
    pub from: Instant,
    pub to: Instant,
    pub color: Option<String>,
    pub text: String,
}

/// A named time.
#[derive(Clone, Copy)]
pub(super) struct Mark {
    pub at: Instant,
    /// The axis shows the name only of a time that nothing put there before.
    pub is_on_axis: bool,
}

#[derive(Default)]
pub(super) struct Diagram {
    pub tracks: Vec<Track>,
    pub ruler: Ruler,
    pub marks: HashMap<String, Mark>,
    pub messages: Vec<Message>,
    pub highlights: Vec<Highlight>,
    pub axis: Axis,
    pub spacing: Option<Spacing>,
}

#[derive(Default)]
pub(super) struct Builder {
    pub diagram: Diagram,
    now: Option<Instant>,
    current: Option<usize>,
    dates: Option<String>,
}

type Outcome = Result<(), String>;

impl Builder {
    pub fn apply(&mut self, command: Command<'_>) -> Outcome {
        match command {
            Command::Declare(player) => self.declare(&player),
            Command::Go(stamp, mark) => {
                let reached = self.go(stamp)?;
                if let Some(mark) = mark {
                    self.diagram.marks.insert(mark.to_owned(), reached);
                }
            }
            Command::Turn(player) => self.current = Some(self.find(player)?),
            Command::Set(player, state) => {
                let track = self.find(player)?;
                return self.diagram.tracks[track].set(self.now, &state);
            }
            Command::SetAt(stamp, state) => {
                let track = self.current.ok_or("no player was named before")?;
                let time = self.go(stamp)?.at;
                return self.diagram.tracks[track].set(Some(time), &state);
            }
            Command::Order(player, states) => {
                let track = self.track(player)?;
                states.iter().for_each(|state| track.name(state, state));
            }
            Command::Label {
                player,
                label,
                state,
            } => {
                self.track(player)?.name(state, label);
            }
            Command::Message {
                from,
                to,
                link,
                text,
            } => return self.connect(from, to, (link, text)),
            Command::Constrain {
                player,
                from,
                to,
                link,
                text,
            } => return self.constrain(player, (from, to), (link, text)),
            Command::Height(player, height) => self.track(player)?.height = Some(height),
            Command::Ticks(player, every) => self.track(player)?.ticks = Some(every),
            Command::Highlight {
                from,
                to,
                color,
                text,
            } => {
                let highlight = Highlight {
                    from: self.resolve(from)?.0,
                    to: self.resolve(to)?.0,
                    color: color.map(str::to_owned),
                    text: text.unwrap_or_default().to_owned(),
                };
                self.diagram.highlights.push(highlight);
            }
            Command::Axis(axis) => self.diagram.axis = axis,
            Command::Compact => self.diagram.spacing = Some(Spacing::Compact),
            Command::Scale(time, pixels) => {
                self.diagram.ruler.scale = Some((time, f64::from(pixels)));
            }
            Command::DateFormat(format) => self.dates = Some(format.to_owned()),
            Command::Note {
                edge,
                player,
                stereotype,
                text,
            } => {
                let note = Note {
                    edge,
                    at: self.now,
                    stereotype: stereotype.map(str::to_owned),
                    text: text.to_owned(),
                };
                self.track(player)?.notes.push(note);
            }
        }
        Ok(())
    }

    fn declare(&mut self, player: &Player<'_>) {
        // Only players with a course of named states can be compact on their own, or be the one that lines are about.
        let has_states = matches!(player.kind, Kind::Robust | Kind::Concise | Kind::Rectangle);
        let own = if has_states {
            player.spacing
        } else {
            Spacing::Normal
        };
        let track = Track::new(player, self.diagram.spacing.unwrap_or(own));
        if let Course::Clock(rhythm) = track.kind {
            self.diagram.ruler.add(rhythm.period, Format::Decimal);
        }
        let known = self.find(player.name.code).ok();
        let place = known.unwrap_or(self.diagram.tracks.len());
        if known.is_some() {
            self.diagram.tracks[place] = track;
        } else {
            self.diagram.tracks.push(track);
        }
        if has_states {
            self.current = Some(place);
        }
    }

    fn find(&self, code: &str) -> Result<usize, String> {
        let mut tracks = self.diagram.tracks.iter();
        let found = tracks.position(|track| track.code == code);
        found.ok_or_else(|| format!("no player is called {code:?}"))
    }

    fn track(&mut self, code: &str) -> Result<&mut Track, String> {
        let index = self.find(code)?;
        Ok(&mut self.diagram.tracks[index])
    }

    /// Makes the time current and puts it on the axis.
    fn go(&mut self, stamp: Stamp<'_>) -> Result<Mark, String> {
        let (at, format) = self.resolve(stamp)?;
        let known = match stamp {
            Stamp::Mark(name, None) => self.diagram.marks.get(name),
            _ => None,
        };
        let was_on_axis = known.is_some_and(|mark| mark.is_on_axis);
        self.now = Some(at);
        let is_new = self.diagram.ruler.add(at, format);
        Ok(Mark {
            at,
            is_on_axis: is_new || was_on_axis,
        })
    }

    fn resolve(&self, stamp: Stamp<'_>) -> Result<(Instant, Format), String> {
        let decimal = |time| Ok((time, Format::Decimal));
        match stamp {
            Stamp::At(time) => decimal(time),
            Stamp::After(time) => decimal(self.now.unwrap_or_default().plus(time)),
            Stamp::Clock(time) => Ok((time, Format::Clock)),
            Stamp::Date(day) => {
                let format = self.dates.clone().map_or(Format::Date, Format::Pattern);
                Ok((of_day(day), format))
            }
            Stamp::Mark(name, shift) => {
                let time = self.diagram.marks.get(name);
                let time = time.ok_or_else(|| format!("no time is called {name:?}"))?;
                decimal(time.at.plus(shift.unwrap_or_default()))
            }
            Stamp::Beat(name, count) => {
                let track = &self.diagram.tracks[self.find(name)?];
                let Course::Clock(rhythm) = track.kind else {
                    return Err(format!("{name:?} is no clock"));
                };
                let time = rhythm.period.times(count);
                decimal(time.ok_or_else(|| format!("{count} periods are too many"))?)
            }
        }
    }

    fn resolve_or_now(&self, stamp: Option<Stamp<'_>>) -> Result<Option<Instant>, String> {
        match stamp {
            Some(stamp) => Ok(Some(self.resolve(stamp)?.0)),
            None => Ok(self.now),
        }
    }

    fn connect(
        &mut self,
        from: (&str, Option<Stamp<'_>>),
        to: (&str, Option<Stamp<'_>>),
        (link, text): (Link<'_>, Option<&str>),
    ) -> Outcome {
        let message = Message {
            from: (self.find(from.0)?, self.resolve_or_now(from.1)?),
            to: (self.find(to.0)?, self.resolve_or_now(to.1)?),
            color: link.color.map(str::to_owned),
            line: link.line,
            text: text.unwrap_or_default().to_owned(),
        };
        self.diagram.messages.push(message);
        Ok(())
    }

    /// The second time counts from the first.
    fn constrain(
        &mut self,
        player: Option<&str>,
        (from, to): (Stamp<'_>, Stamp<'_>),
        (link, text): (Link<'_>, Option<&str>),
    ) -> Outcome {
        let track = match player {
            Some(player) => self.find(player)?,
            None => self.current.ok_or("no player was named before")?,
        };
        let from = self.resolve(from)?.0;
        let to = match to {
            Stamp::After(time) => from.plus(time),
            to => self.resolve(to)?.0,
        };
        self.diagram.tracks[track].constraints.push(Constraint {
            from,
            to,
            color: link.color.map(str::to_owned),
            text: text.unwrap_or_default().to_owned(),
        });
        Ok(())
    }
}

impl Track {
    fn new(player: &Player<'_>, spacing: Spacing) -> Self {
        Self {
            code: player.name.code.to_owned(),
            kind: match player.kind {
                Kind::Robust => Course::Robust,
                Kind::Concise => Course::Concise,
                Kind::Rectangle => Course::Rectangle,
                Kind::Binary => Course::Binary,
                Kind::Analog(bounds) => {
                    Course::Analog(bounds.map(|(low, high)| (low.to_owned(), high.to_owned())))
                }
                Kind::Clock(rhythm) => Course::Clock(rhythm),
            },
            is_compact: spacing == Spacing::Compact,
            title: player.name.title.unwrap_or_default().to_owned(),
            stereotype: player.name.stereotype.map(str::to_owned),
            color: player.color.map(str::to_owned),
            height: None,
            ticks: None,
            labels: Vec::new(),
            initial: None,
            changes: Vec::new(),
            constraints: Vec::new(),
            notes: Vec::new(),
        }
    }

    fn set(&mut self, time: Option<Instant>, state: &State<'_>) -> Outcome {
        if matches!(self.kind, Course::Clock(_)) {
            return Err("a clock takes no states".into());
        }
        let change = Change {
            at: time.unwrap_or_default(),
            state: self.name_state(state.name)?,
            other: state
                .other
                .map(|other| self.name_state(other))
                .transpose()?,
            color: state.color.map(str::to_owned),
            comment: state.comment.map(str::to_owned),
        };
        let Some(time) = time else {
            self.initial = Some(change);
            return Ok(());
        };
        if matches!(self.kind, Course::Analog(_)) && self.initial.is_none() {
            self.initial = Some(change.clone());
        }
        let place = self.changes.partition_point(|change| change.at < time);
        let is_known = self
            .changes
            .get(place)
            .is_some_and(|change| change.at == time);
        match (is_known, &self.kind) {
            (false, _) => self.changes.insert(place, change),
            (true, Course::Binary | Course::Analog(_)) => self.changes[place] = change,
            _ => return Err(format!("there is a state at {time} already")),
        }
        Ok(())
    }

    /// A new label of a known state keeps the state's place.
    fn name(&mut self, state: &str, label: &str) {
        match self.labels.iter_mut().find(|(known, _)| known == state) {
            Some((_, known)) => label.clone_into(known),
            None => self.labels.push((state.to_owned(), label.to_owned())),
        }
    }

    /// What is drawn for a state as written.
    fn name_state(&self, code: &str) -> Result<String, String> {
        match self.kind {
            Course::Binary if code == "1" || code.eq_ignore_ascii_case("high") => Ok("1".into()),
            Course::Binary => Ok("0".into()),
            Course::Analog(_) => match code.parse::<f64>() {
                Ok(value) if value.is_finite() => Ok(code.to_owned()),
                _ => Err(format!("{code:?} is not a number")),
            },
            _ => {
                let known = self.labels.iter().find(|(state, _)| state == code);
                Ok(known.map_or(code, |(_, label)| label.as_str()).to_owned())
            }
        }
    }
}
