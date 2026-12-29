//! The rows of a sequence diagram: how much room each needs and what it keeps apart.
//! Translated from PlantUML MIT sequencediagram/teoz/{TileBuilder,CommunicationTile*,CommunicationExoTile,NoteTile,NotesTile,LifeEventTile,ReferenceTile,DividerTile,DelayTile,HSpaceTile,NewpageTile}.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    arrow::{Config, Straight},
    gauge::{Extent, Gauge},
    groups::GroupTile,
    lives::Future,
    loops::Loop,
    model::*,
    parts::{CROSS, DividerPart, ElsePart, NotePart, ReferencePart, set_delay},
    real::Real,
    spaces::{LEVEL, Stage},
    studio::Studio,
};
use crate::{RenderError, klimt::TextBlock};

/// The left and the right edge of something.
pub(super) type Reach = (Real, Real);

pub(super) const NOTE_GAP: f64 = 10.;

/// A row, or something that stands beside others on their row.
pub(super) struct Tile {
    /// The index of its event.
    pub event: usize,
    pub gauge: Gauge,
    pub height: f64,
    /// The distance of its arrow from the top; -1 for what has none.
    pub contact: f64,
    pub is_parallel: bool,
    pub body: Body,
    /// Notes tied to a message, from the inside out.
    pub notes: Vec<Attached>,
}

pub(super) enum Body {
    Straight(Box<StraightTile>),
    Loop(Box<LoopTile>),
    Outer(Box<OuterTile>),
    Note(Box<NoteTile>),
    Notes(Vec<NoteTile>),
    Life(LifeTile),
    Group(Box<GroupTile>),
    Else(Box<ElsePart>),
    Reference(Box<ReferenceTile>),
    Divider(Box<DividerPart>),
    Delay(Box<TextBlock>),
    Space,
    Page,
}

/// A message between two participants.
pub(super) struct StraightTile {
    pub first: usize,
    pub last: usize,
    pub arrow: Straight,
    /// Further targets with their arrows.
    pub others: Vec<(usize, Straight)>,
    pub creates: bool,
}

impl StraightTile {
    /// Whether the message goes to the left.
    pub fn is_reversed(&self) -> bool {
        self.first > self.last
    }

    /// Where the arrow ends.
    pub fn target(&self, stage: &Stage<'_>) -> Real {
        let space = &stage.spaces[self.last];
        match (self.creates, self.is_reversed()) {
            (false, _) => space.center,
            (true, true) => space.right,
            (true, false) => space.left,
        }
    }

    /// The left and the right end.
    fn ends(&self, stage: &Stage<'_>) -> Reach {
        let (source, target) = (stage.spaces[self.first].center, self.target(stage));
        if self.is_reversed() {
            (target, source)
        } else {
            (source, target)
        }
    }

    fn separate(&self, stage: &mut Stage<'_>, event: usize) {
        if stage.has_loose_messages {
            return;
        }
        let (left, right) = self.ends(stage);
        let last = (event, Future::WithoutEnds);
        let (right_space, start) = match self.is_reversed() {
            true => (self.first, stage.indent(self.last, last)),
            false => (self.last, 0.),
        };
        let start = stage.x.shifted(left, start);
        let end = match stage.level(right_space, last) {
            0 => right,
            _ => stage.x.shifted(right, -LEVEL),
        };
        let least = stage.x.shifted(start, self.arrow.width());
        stage.x.ensure_after(end, least);
    }
}

/// A message from a participant to itself.
pub(super) struct LoopTile {
    pub space: usize,
    pub arrow: Loop,
}

impl LoopTile {
    fn reach_with(&self, stage: &mut Stage<'_>, (event, width): (usize, f64)) -> Reach {
        let center = stage.spaces[self.space].center;
        let edge = stage.active_edge(self.space);
        if self.arrow.config.is_reversed {
            let is_active = stage.level(self.space, (event, Future::WithoutActivations)) > 0;
            let bar = if is_active { LEVEL } else { 0. };
            return (stage.x.shifted(center, -width - bar), edge);
        }
        (center, stage.x.shifted(edge, width))
    }

    fn separate(&self, stage: &mut Stage<'_>, event: usize) {
        if stage.has_loose_messages {
            return;
        }
        let reach = self.reach_with(stage, (event, self.arrow.width()));
        if self.arrow.config.is_reversed {
            if let Some(previous) = self.space.checked_sub(1) {
                let edge = stage.active_edge(previous);
                let least = stage.x.shifted(edge, self.arrow.width());
                stage.x.ensure_after(stage.spaces[self.space].center, least);
            }
            return stage.clear_left(self.space, reach.0);
        }
        if let Some(next) = stage.spaces.get(self.space + 1) {
            stage.x.ensure_after(next.center, reach.1);
        }
        stage.clear_right(self.space, reach.1);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Border {
    Left,
    Right,
}

/// A message from or to the outside.
pub(super) struct OuterTile {
    pub space: usize,
    pub arrow: Straight,
    pub border: Border,
    /// Ends just beside the participant.
    pub is_short: bool,
}

impl OuterTile {
    pub fn reach(&self, stage: &mut Stage<'_>) -> Reach {
        let center = stage.spaces[self.space].center;
        match self.border {
            Border::Left => (stage.x.shifted(center, -self.arrow.width()), center),
            Border::Right => (center, stage.x.shifted(center, self.arrow.width())),
        }
    }

    fn separate(&self, stage: &mut Stage<'_>) {
        if self.border == Border::Left {
            let least = stage.x.shifted(stage.origin, self.arrow.width());
            stage.x.ensure_after(stage.spaces[self.space].center, least);
        }
    }
}

/// A note beside or over participants.
pub(super) struct NoteTile {
    pub part: NotePart,
    pub first: usize,
    pub last: usize,
    pub side: NoteSide,
    /// The width of the notes between it and its participant.
    stacked: f64,
    /// Stands for all participants.
    is_across: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NoteSide {
    Left,
    Right,
    Over,
    OverSeveral,
}

impl NoteTile {
    fn set(maker: &mut Maker<'_, '_, '_, '_>, note: &Note) -> Result<Option<Self>, RenderError> {
        let stage = &*maker.stage;
        let place = |participant: usize| stage.place_of(participant);
        let (first, last, side) = match note.place {
            Place::LeftOf(name) => (place(name), None, NoteSide::Left),
            Place::RightOf(name) => (place(name), None, NoteSide::Right),
            Place::Over(name) => (place(name), None, NoteSide::Over),
            Place::OverSeveral(first, last) => (place(first), place(last), NoteSide::OverSeveral),
            _ => (
                Some(0),
                stage.spaces.len().checked_sub(1),
                NoteSide::OverSeveral,
            ),
        };
        let Some(first) = first.filter(|first| *first < stage.spaces.len()) else {
            return Ok(None);
        };
        Ok(Some(Self {
            part: NotePart::set(maker.studio, note)?,
            first,
            last: last.unwrap_or(first),
            side,
            stacked: 0.,
            is_across: note.place == Place::Across,
        }))
    }

    /// Notes over several participants are as wide as these.
    pub fn width(&self, stage: &Stage<'_>) -> f64 {
        if self.side != NoteSide::OverSeveral {
            return self.part.width;
        }
        let (first, last) = (&stage.spaces[self.first], &stage.spaces[self.last]);
        self.part
            .width
            .max(stage.x.value(last.right) - stage.x.value(first.left))
    }

    /// The left edge of a note `width` wide.
    pub fn left(&self, stage: &mut Stage<'_>, (event, width): (usize, f64)) -> Real {
        let center = stage.spaces[self.first].center;
        match self.side {
            NoteSide::Left => stage.x.shifted(center, -width - self.stacked),
            NoteSide::Right => {
                let indent = stage.indent(self.first, (event, Future::WithoutEnds));
                stage.x.shifted(center, indent + self.stacked)
            }
            NoteSide::Over => stage.x.shifted(center, -width / 2.),
            NoteSide::OverSeveral => {
                let middle = stage.x.middle(center, stage.spaces[self.last].center);
                stage.x.shifted(middle, -width / 2.)
            }
        }
    }

    /// Its own edges, and those of the participants it is over.
    pub fn edges(&self, stage: &mut Stage<'_>, event: usize) -> (Vec<Real>, Vec<Real>) {
        let width = self.width(stage);
        let left = self.left(stage, (event, width));
        let right = stage.x.shifted(left, width);
        if self.side != NoteSide::OverSeveral {
            return (vec![left], vec![right]);
        }
        (
            vec![left, stage.spaces[self.first].left],
            vec![right, stage.spaces[self.last].right],
        )
    }

    fn reach(&self, stage: &mut Stage<'_>, event: usize) -> Reach {
        let (left, right) = self.edges(stage, event);
        (stage.x.least(left), stage.x.most(right))
    }

    fn separate(&self, stage: &mut Stage<'_>, event: usize) {
        let (left, right) = self.reach(stage, event);
        stage.clear_left(self.first, left);
        stage.clear_right(self.last, right);
    }

    /// How far it reaches to the left of its participant.
    pub fn overhang(&self, stage: &Stage<'_>) -> f64 {
        match self.side {
            NoteSide::Left => self.width(stage),
            NoteSide::Over => self.width(stage) / 2.,
            _ => 0.,
        }
    }
}

/// The start or end of an activation or of a lifeline.
pub(super) struct LifeTile {
    pub space: usize,
    pub life: Life,
    /// Ends a lifeline where no message does.
    pub has_cross: bool,
}

pub(super) struct ReferenceTile {
    pub part: ReferencePart,
    pub reach: Reach,
    pub left: Option<NotePart>,
    pub right: Option<NotePart>,
}

/// A note tied to a message.
pub(super) struct Attached {
    pub part: NotePart,
    pub place: Beside,
    /// The participant that the note is beside, except for messages from one to itself.
    pub space: usize,
    /// The height of the message and the notes before this one.
    pub inner_height: f64,
}

impl Attached {
    /// The left edge of the note around something that reaches this far.
    pub fn left(&self, stage: &mut Stage<'_>, (tile, inner): (&Tile, Reach)) -> Real {
        let is_loop = matches!(tile.body, Body::Loop(_));
        match self.place {
            Beside::Left if is_loop => stage.x.shifted(inner.0, -self.part.width),
            Beside::Left => {
                let center = stage.spaces[self.space].center;
                stage.x.shifted(center, -self.part.width)
            }
            Beside::Right if is_loop => inner.1,
            Beside::Right if matches!(&tile.body, Body::Straight(straight) if straight.creates) => {
                stage.spaces[self.space].right
            }
            Beside::Right => {
                let indent = stage.indent(self.space, (tile.event, Future::WithoutEnds));
                let center = stage.spaces[self.space].center;
                stage.x.shifted(center, indent)
            }
            Beside::Top | Beside::Bottom => inner.0,
        }
    }

    fn widen(&self, stage: &mut Stage<'_>, (tile, inner): (&Tile, Reach)) -> Reach {
        let left = self.left(stage, (tile, inner));
        match self.place {
            Beside::Left => (left, inner.1),
            Beside::Right => (inner.0, stage.x.shifted(left, self.part.width)),
            Beside::Top | Beside::Bottom => {
                let right = stage.x.shifted(inner.0, self.part.width);
                (inner.0, stage.x.most(vec![inner.1, right]))
            }
        }
    }
}

impl Tile {
    /// The room the row needs.
    pub fn reach(&self, stage: &mut Stage<'_>) -> Reach {
        let inner = self.body_reach(stage);
        self.notes
            .iter()
            .fold(inner, |inner, note| note.widen(stage, (self, inner)))
    }

    /// How far the row and `count` of its notes reach.
    pub fn reach_with(&self, stage: &mut Stage<'_>, count: usize) -> Reach {
        let inner = self.body_reach(stage);
        self.notes
            .iter()
            .take(count)
            .fold(inner, |inner, note| note.widen(stage, (self, inner)))
    }

    /// The room its drawing takes, which is less for short messages to oneself.
    pub fn drawn_reach(&self, stage: &mut Stage<'_>) -> Reach {
        let Body::Loop(tile) = &self.body else {
            return self.reach(stage);
        };
        let inner = tile.reach_with(stage, (self.event, tile.arrow.drawn_width()));
        match self.notes.last() {
            None => inner,
            Some(Attached {
                place: Beside::Top | Beside::Bottom,
                ..
            }) => self.reach(stage),
            Some(_) => self
                .notes
                .iter()
                .fold(inner, |inner, note| note.widen(stage, (self, inner))),
        }
    }

    fn body_reach(&self, stage: &mut Stage<'_>) -> Reach {
        let origin = stage.origin;
        match &self.body {
            Body::Straight(tile) => {
                let (left, right) = tile.ends(stage);
                let least = stage.x.shifted(left, tile.arrow.width());
                (left, stage.x.most(vec![right, least]))
            }
            Body::Loop(tile) => tile.reach_with(stage, (self.event, tile.arrow.width())),
            Body::Outer(tile) => tile.reach(stage),
            Body::Note(tile) => tile.reach(stage, self.event),
            Body::Notes(tiles) => reach_of_notes(tiles, stage, self.event),
            Body::Life(tile) => {
                let level =
                    stage.level(tile.space, (self.event, Future::WithoutActivations)) as f64;
                let center = stage.spaces[tile.space].center;
                (
                    stage.x.shifted(center, -LEVEL * level.min(1.)),
                    stage.x.shifted(center, LEVEL * level),
                )
            }
            Body::Group(tile) => tile.outer_reach(stage),
            Body::Reference(tile) => tile.outer_reach(stage),
            Body::Divider(part) => (origin, stage.x.shifted(origin, part.width)),
            Body::Delay(text) => reach_of_delay(text, stage),
            Body::Space => (origin, stage.x.shifted(origin, 10.)),
            Body::Else(_) | Body::Page => (origin, origin),
        }
    }

    /// Ties the places of everything that must not overlap this row.
    pub fn separate(&self, stage: &mut Stage<'_>) {
        match &self.body {
            Body::Straight(tile) => tile.separate(stage, self.event),
            Body::Loop(tile) => {
                tile.separate(stage, self.event);
                self.separate_loop_notes(stage, tile.space);
            }
            Body::Outer(tile) => tile.separate(stage),
            Body::Note(tile) => tile.separate(stage, self.event),
            Body::Notes(tiles) => separate_notes(tiles, stage, self.event),
            Body::Group(tile) => tile.separate(stage),
            _ => {}
        }
    }

    fn separate_loop_notes(&self, stage: &mut Stage<'_>, space: usize) {
        for (index, note) in self.notes.iter().enumerate() {
            let reach = self.reach_with(stage, index + 1);
            match note.place {
                Beside::Left => stage.clear_left(space, reach.0),
                Beside::Right => stage.clear_right(space, reach.1),
                _ => {}
            }
        }
    }

    /// The column that a row beside others belongs to.
    pub fn anchor(&self) -> Option<usize> {
        match &self.body {
            Body::Straight(tile) => Some(tile.first),
            Body::Loop(tile) => Some(tile.space),
            Body::Outer(tile) => Some(tile.space),
            Body::Note(tile) => (!tile.is_across).then_some(tile.first),
            Body::Notes(tiles) => tiles.first().map(|tile| tile.first),
            Body::Group(group) => group.tiles.iter().find_map(Self::anchor),
            _ => None,
        }
    }

    /// The columns it has to do with, without those of rows inside it.
    pub fn touched(&self, stage: &Stage<'_>) -> Vec<usize> {
        match &self.body {
            Body::Straight(tile) => vec![tile.first, tile.last],
            Body::Loop(tile) => vec![tile.space],
            Body::Outer(tile) => vec![tile.space],
            Body::Life(tile) => vec![tile.space],
            Body::Note(tile) => tile.touched(stage),
            Body::Notes(tiles) => tiles.iter().flat_map(|tile| tile.touched(stage)).collect(),
            Body::Reference(_) => match &stage.history.events[self.event].kind {
                EventKind::Reference(reference) => reference
                    .over
                    .iter()
                    .filter_map(|participant| stage.place_of(*participant))
                    .collect(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Tells the lifelines at which heights this row changes them.
    pub fn resolve(&self, stage: &mut Stage<'_>) {
        let y = stage.y.value(self.gauge.min);
        let Stage {
            spaces, history, ..
        } = stage;
        let mut mark = |space: usize, y: f64| spaces[space].lives.place(history, (self.event, y));
        match &self.body {
            Body::Straight(tile) => {
                mark(tile.first, y + tile.arrow.start());
                mark(tile.last, y + tile.arrow.start());
                if tile.creates {
                    spaces[tile.last].start_at(y);
                }
            }
            Body::Loop(tile) => {
                let deeds = history
                    .message(self.event)
                    .map(|message| message.life)
                    .unwrap_or_default();
                match deeds {
                    Deeds {
                        activates: true, ..
                    } => mark(tile.space, y + tile.arrow.end()),
                    Deeds {
                        deactivates: true, ..
                    } => mark(tile.space, y + tile.arrow.start()),
                    Deeds { destroys: true, .. } => mark(tile.space, y + tile.arrow.end()),
                    _ => {}
                }
            }
            Body::Outer(tile) => mark(tile.space, y + tile.arrow.start()),
            Body::Life(tile) => {
                mark(tile.space, y);
                if tile.life == Life::Destroy {
                    spaces[tile.space].end_at(y);
                }
            }
            Body::Group(group) => group.tiles.iter().for_each(|tile| tile.resolve(stage)),
            _ => {}
        }
    }
}

impl NoteTile {
    fn touched(&self, stage: &Stage<'_>) -> Vec<usize> {
        if self.is_across {
            return (0..stage.spaces.len()).collect();
        }
        vec![self.first, self.last]
    }
}

fn reach_of_notes(tiles: &[NoteTile], stage: &mut Stage<'_>, event: usize) -> Reach {
    let edges = tiles.iter().map(|tile| {
        let left = tile.left(stage, (event, tile.part.width));
        (left, stage.x.shifted(left, tile.part.width))
    });
    let (left, right) = edges.unzip();
    (stage.x.least(left), stage.x.most(right))
}

/// Notes on one row stand in the order of their participants.
fn separate_notes(tiles: &[NoteTile], stage: &mut Stage<'_>, event: usize) {
    for (index, first) in tiles.iter().enumerate() {
        for second in &tiles[index + 1..] {
            let (left, right) = match first.first.cmp(&second.first) {
                std::cmp::Ordering::Equal => continue,
                std::cmp::Ordering::Less => (first, second),
                std::cmp::Ordering::Greater => (second, first),
            };
            let end = left.left(stage, (event, left.part.width));
            let end = stage.x.shifted(end, left.part.width);
            let start = right.left(stage, (event, right.part.width));
            stage.x.ensure_after(start, end);
        }
    }
}

fn reach_of_delay(text: &TextBlock, stage: &mut Stage<'_>) -> Reach {
    let (Some(first), Some(last)) = (stage.spaces.first(), stage.spaces.last()) else {
        return (stage.origin, stage.origin);
    };
    let middle = stage.x.middle(first.center, last.center);
    (
        stage.x.shifted(middle, -text.width / 2.),
        stage.x.shifted(middle, text.width / 2.),
    )
}

impl ReferenceTile {
    fn outer_reach(&self, stage: &mut Stage<'_>) -> Reach {
        let width = |note: &Option<NotePart>| note.as_ref().map_or(0., |note| note.width);
        let left = stage.x.shifted(self.reach.0, -width(&self.left));
        (left, stage.x.shifted(self.reach.1, width(&self.right)))
    }
}

/// Makes the tiles of a diagram, from top to bottom.
pub(super) struct Maker<'t, 'm, 'c, 'b> {
    pub stage: &'t mut Stage<'m>,
    pub studio: &'t mut Studio<'c, 'b>,
    /// The next event.
    pub next: usize,
    /// How many groups are open.
    pub depth: usize,
}

/// Keeps two rows that stand side by side from overlapping, unless they belong to the same column.
pub(super) fn keep_apart((first, second): (&Tile, &Tile), stage: &mut Stage<'_>) {
    let (Some(one), Some(two)) = (first.anchor(), second.anchor()) else {
        return;
    };
    let (left, right) = match one.cmp(&two) {
        std::cmp::Ordering::Equal => return,
        std::cmp::Ordering::Less => (first, second),
        std::cmp::Ordering::Greater => (second, first),
    };
    let (end, start) = (left.reach(stage).1, right.reach(stage).0);
    stage.x.ensure_after(start, end);
}

impl<'m> Maker<'_, 'm, '_, '_> {
    /// All rows; ends of groups that were never opened are left out.
    pub fn make_all(&mut self, start: Gauge) -> Result<Vec<Tile>, RenderError> {
        let mut tiles = self.make_rows(start.clone())?;
        while self.next < self.stage.history.events.len() {
            self.next += 1;
            let gauge = tiles
                .last()
                .map_or_else(|| start.clone(), |tile| tile.gauge.clone());
            tiles.extend(self.make_rows(gauge)?);
        }
        Ok(tiles)
    }

    /// The rows up to the end of the open group, or of the diagram.
    pub fn make_rows(&mut self, start: Gauge) -> Result<Vec<Tile>, RenderError> {
        let mut gauge = start;
        let mut tiles = Vec::new();
        let events: &'m [Event] = self.stage.history.events;
        while let Some(event) = events.get(self.next) {
            if matches!(event.kind, EventKind::Close(_)) {
                break;
            }
            self.studio.context.budget.item()?;
            self.next += 1;
            self.studio.turn_to(event.line);
            if let Some(tile) = self.make(&event.kind, &gauge)? {
                gauge = tile.gauge.clone();
                tiles.push(tile);
            }
        }
        Ok(tiles)
    }

    fn make(&mut self, kind: &'m EventKind, gauge: &Gauge) -> Result<Option<Tile>, RenderError> {
        Ok(match kind {
            EventKind::Message(message) => self.make_message(message, gauge)?,
            EventKind::Note(note) => self.make_note(note, gauge)?,
            EventKind::Notes(notes) => Some(self.make_notes(notes, gauge)?),
            EventKind::Reference(reference) => self.make_reference(reference, gauge)?,
            EventKind::Open(frame) => Some(self.make_group(frame, gauge)?),
            EventKind::Else(frame) => {
                let part = ElsePart::set(self.studio, frame)?;
                let tile = self.below((part.height, 0.), (gauge, Body::Else(Box::new(part))));
                Some(Tile {
                    is_parallel: frame.kind == FrameKind::Parallel,
                    ..tile
                })
            }
            EventKind::Close(_) => None,
            EventKind::Divider(title) => {
                let part = DividerPart::set(self.studio, title)?;
                Some(self.below((part.height, -1.), (gauge, Body::Divider(Box::new(part)))))
            }
            EventKind::Delay(text) => {
                let text = set_delay(self.studio, text)?;
                Some(self.below((text.height, -1.), (gauge, Body::Delay(Box::new(text)))))
            }
            EventKind::Space(height) => {
                let passing = gauge.passing(&mut self.stage.y, *height);
                Some(self.tile((*height, -1.), (passing, Body::Space)))
            }
            EventKind::Page => Some(self.below((21., 0.), (gauge, Body::Page))),
            EventKind::Life(life) => self.make_life(life, gauge),
        })
    }

    /// A tile for the event that was read last.
    pub fn tile(&self, (height, contact): (f64, f64), (gauge, body): (Gauge, Body)) -> Tile {
        let event = self.next - 1;
        let is_parallel = self.stage.history.events[event].parallel;
        Tile {
            event,
            gauge,
            height,
            contact,
            is_parallel,
            body,
            notes: Vec::new(),
        }
    }

    /// A tile on a row that nothing else joins.
    fn below(&mut self, size: (f64, f64), (gauge, body): (&Gauge, Body)) -> Tile {
        let gauge = Gauge::of_height(&mut self.stage.y, gauge.max, size.0);
        self.tile(size, (gauge, body))
    }

    fn make_message(
        &mut self,
        message: &'m Message,
        gauge: &Gauge,
    ) -> Result<Option<Tile>, RenderError> {
        let Some(body) = self.make_arrow(message)? else {
            return Ok(None);
        };
        let extent = self.measure_arrow(&body);
        let gauge = match self.stage.history.events[self.next - 1].parallel {
            true => gauge.parallel(&mut self.stage.y, extent),
            false => gauge.below(&mut self.stage.y, extent),
        };
        let mut tile = self.tile((extent.height, extent.contact), (gauge, body));
        for note in &message.notes {
            self.attach(&mut tile, note)?;
        }
        Ok(Some(tile))
    }

    fn make_arrow(&mut self, message: &Message) -> Result<Option<Body>, RenderError> {
        let ends = [message.from, message.to]
            .map(|end| end.participant().map(|name| self.stage.place_of(name)));
        Ok(match ends {
            [Some(Some(first)), Some(Some(last))] if first == last => {
                let arrow = Loop::set(self.studio, message)?;
                Some(Body::Loop(Box::new(LoopTile {
                    space: first,
                    arrow,
                })))
            }
            [Some(Some(first)), Some(Some(last))] => {
                Some(self.make_straight(message, (first, last))?)
            }
            [None, Some(Some(space))] | [Some(Some(space)), None] => {
                Some(self.make_outer(message, space)?)
            }
            _ => None,
        })
    }

    fn make_straight(
        &mut self,
        message: &Message,
        (first, last): (usize, usize),
    ) -> Result<Body, RenderError> {
        let turn = |is_turned: bool| match is_turned {
            true => Config::of(message).turned(),
            false => Config::of(message),
        };
        let arrow = Straight::set(self.studio, message, turn(first > last))?;
        let others = message
            .others
            .iter()
            .filter_map(|other| self.stage.place_of(*other));
        let others = others
            .map(|other| (other, arrow.bare(turn(other < first))))
            .collect();
        if message.life.creates {
            self.stage.spaces[last].is_created = true;
        }
        let creates = message.life.creates;
        Ok(Body::Straight(Box::new(StraightTile {
            first,
            last,
            arrow,
            others,
            creates,
        })))
    }

    fn make_outer(&mut self, message: &Message, space: usize) -> Result<Body, RenderError> {
        let outside = if message.from.participant().is_none() {
            message.from
        } else {
            message.to
        };
        let border = match outside {
            End::Left | End::NearLeft => Border::Left,
            _ => Border::Right,
        };
        let is_forward = (border == Border::Left) == message.from.participant().is_none();
        let config = Config::of(message);
        let config = if is_forward { config } else { config.turned() };
        let arrow = Straight::set(self.studio, message, config)?;
        let is_short = matches!(outside, End::NearLeft | End::NearRight);
        Ok(Body::Outer(Box::new(OuterTile {
            space,
            arrow,
            border,
            is_short,
        })))
    }

    fn measure_arrow(&self, body: &Body) -> Extent {
        match body {
            Body::Loop(tile) => Extent {
                contact: tile.arrow.contact(),
                height: tile.arrow.height(),
            },
            Body::Outer(tile) => Extent {
                contact: tile.arrow.contact(),
                height: tile.arrow.height(),
            },
            Body::Straight(tile) => {
                let head = match tile.creates {
                    true => self.stage.spaces[tile.last].head.height,
                    false => 0.,
                };
                Extent {
                    contact: tile.arrow.contact(),
                    height: tile.arrow.height().max(head),
                }
            }
            _ => Extent {
                contact: 0.,
                height: 0.,
            },
        }
    }

    fn attach(&mut self, tile: &mut Tile, note: &Note) -> Result<(), RenderError> {
        let Place::Beside(place) = note.place else {
            return Ok(());
        };
        let place = match &tile.body {
            Body::Outer(outer) if outer.border == Border::Left => Beside::Right,
            Body::Outer(_) => Beside::Left,
            _ => place,
        };
        let is_beside = matches!(place, Beside::Left | Beside::Right);
        let keeps_shape = is_beside && !matches!(tile.body, Body::Loop(_));
        let part = match keeps_shape {
            true => NotePart::set(self.studio, note)?,
            false => NotePart::set(self.studio, &NotePart::as_sheet(note))?,
        };
        let space = match (&tile.body, place) {
            (Body::Straight(straight), Beside::Left) => straight.first.min(straight.last),
            (Body::Straight(straight), _) => straight.first.max(straight.last),
            (Body::Loop(own), _) => own.space,
            (Body::Outer(outer), _) => outer.space,
            _ => 0,
        };
        let inner_height = tile.height;
        tile.height = match is_beside {
            true => tile.height.max(part.height),
            false => tile.height + part.height + NOTE_GAP,
        };
        tile.gauge = tile.gauge.resized(&mut self.stage.y, tile.height);
        tile.notes.push(Attached {
            part,
            place,
            space,
            inner_height,
        });
        Ok(())
    }

    fn make_note(&mut self, note: &Note, gauge: &Gauge) -> Result<Option<Tile>, RenderError> {
        let Some(tile) = NoteTile::set(self, note)? else {
            return Ok(None);
        };
        let height = tile.part.height;
        let extent = Extent {
            contact: height / 2.,
            height,
        };
        let anchor = (tile.first, tile.side);
        let axis = &mut self.stage.y;
        let known = gauge.anchors.clone().unwrap_or_default();
        let gauge = match (
            self.stage.history.events[self.next - 1].parallel,
            known.contains(&anchor),
        ) {
            (true, true) => gauge.passing(axis, height).with_anchors(known),
            (true, false) => gauge
                .parallel(axis, extent)
                .with_anchors([known, vec![anchor]].concat()),
            _ => gauge.below(axis, extent).with_anchors(vec![anchor]),
        };
        Ok(Some(self.tile(
            (height, extent.contact),
            (gauge, Body::Note(Box::new(tile))),
        )))
    }

    fn make_notes(&mut self, notes: &[Note], gauge: &Gauge) -> Result<Tile, RenderError> {
        let mut tiles: Vec<NoteTile> = Vec::new();
        for note in notes {
            self.studio.context.budget.charge(tiles.len() + 1)?;
            let Some(tile) = NoteTile::set(self, note)? else {
                continue;
            };
            let same = tiles
                .iter()
                .filter(|other| (other.first, other.side) == (tile.first, tile.side));
            let stacked = same.map(|other| other.part.width).sum();
            tiles.push(NoteTile { stacked, ..tile });
        }
        let height = tiles.iter().map(|tile| tile.part.height).fold(0., f64::max);
        let extent = Extent {
            contact: height / 2.,
            height,
        };
        let gauge = gauge.below(&mut self.stage.y, extent);
        Ok(self.tile((height, extent.contact), (gauge, Body::Notes(tiles))))
    }

    fn make_life(&mut self, life: &LifeEvent, gauge: &Gauge) -> Option<Tile> {
        let space = self.stage.place_of(life.participant)?;
        let has_cross = life.life == Life::Destroy && life.message.is_none();
        let height = if has_cross { CROSS } else { 0. };
        let gauge = gauge.passing(&mut self.stage.y, height);
        Some(self.tile(
            (height, 0.),
            (
                gauge,
                Body::Life(LifeTile {
                    space,
                    life: life.life,
                    has_cross,
                }),
            ),
        ))
    }

    fn make_reference(
        &mut self,
        reference: &Reference,
        gauge: &Gauge,
    ) -> Result<Option<Tile>, RenderError> {
        let part = ReferencePart::set(self.studio, reference)?;
        let Some(reach) = self.span(reference, part.width) else {
            return Ok(None);
        };
        let (mut left, mut right) = (None, None);
        for note in &reference.notes {
            let part = NotePart::set(self.studio, note)?;
            match note.place {
                Place::Beside(Beside::Right) => right = Some(part),
                _ => left = Some(part),
            }
        }
        let height = part.height;
        let tile = ReferenceTile {
            part,
            reach,
            left,
            right,
        };
        Ok(Some(self.below(
            (height, -1.),
            (gauge, Body::Reference(Box::new(tile))),
        )))
    }

    /// From the first to the last participant of a reference, at least `width` apart.
    fn span(&mut self, reference: &Reference, width: f64) -> Option<Reach> {
        let stage = &mut *self.stage;
        let mut reach: Option<Reach> = None;
        for space in reference
            .over
            .iter()
            .filter_map(|participant| stage.place_of(*participant))
        {
            let space = &stage.spaces[space];
            let (left, right) = reach.unwrap_or((space.left, space.right));
            let center = stage.x.value(space.center);
            // The original compares centers with the edges found so far.
            let left = if center < stage.x.value(left) {
                space.left
            } else {
                left
            };
            let right = if center > stage.x.value(right) {
                space.right
            } else {
                right
            };
            reach = Some((left, right));
        }
        let (left, right) = reach?;
        let right = if reference.over.len() == 1 {
            stage.x.after(right, 0.)
        } else {
            right
        };
        let least = stage.x.shifted(left, width);
        stage.x.ensure_after(right, least);
        Some((left, right))
    }
}
