//! The lifelines with their heads, and the boxes around participants.
//! Translated from PlantUML MIT sequencediagram/teoz/{LivingSpace,LivingSpaces,MutingLine,Dolls} and sequencediagram/Doll.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    heads::Head,
    lives::{Future, History, Lives},
    parts::BoxPart,
    real::{Axis, Margin, Real, Way},
};

/// How far one more level of activity moves an arrow.
pub(super) const LEVEL: f64 = 5.;

/// The column of one participant.
#[derive(Debug)]
pub(super) struct Space {
    pub participant: usize,
    pub head: Head,
    pub left: Real,
    pub center: Real,
    pub right: Real,
    pub before: Margin,
    pub after: Margin,
    pub lives: Lives,
    /// Has no head at the top.
    pub is_created: bool,
    /// Heights at which the lifeline starts or ends, from top to bottom.
    changes: Vec<(f64, Change)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Start,
    End,
}

impl Space {
    pub fn new(
        axis: &mut Axis,
        (history, participant): (&History<'_>, usize),
        (left, head): (Real, Head),
    ) -> Self {
        Self {
            participant,
            left,
            center: axis.shifted(left, head.width / 2.),
            right: axis.shifted(left, head.width),
            before: axis.margin(),
            after: axis.margin(),
            lives: Lives::new(history, participant),
            head,
            is_created: false,
            changes: Vec::new(),
        }
    }

    fn change(&mut self, y: f64, change: Change) {
        let place = self.changes.partition_point(|(other, _)| *other < y);
        match self.changes.get_mut(place) {
            Some(same) if same.0 == y => same.1 = change,
            _ => self.changes.insert(place, (y, change)),
        }
    }

    pub fn start_at(&mut self, y: f64) {
        self.is_created = true;
        self.change(y, Change::Start);
    }

    pub fn end_at(&mut self, y: f64) {
        self.change(y, Change::End);
    }

    pub fn first_start(&self) -> f64 {
        let starts = self
            .changes
            .iter()
            .find(|(_, change)| *change == Change::Start);
        starts.map_or(0., |(y, _)| *y)
    }

    /// The parts of the page where the lifeline is drawn.
    pub fn find_ranges(&self, bottom: f64) -> Vec<(f64, f64)> {
        let mut since = (!self.is_created).then_some(0.);
        let mut ranges = Vec::new();
        for (y, change) in &self.changes {
            since = match (since, change) {
                (since, Change::Start) => since.or(Some(*y)),
                (since, Change::End) => {
                    ranges.extend(since.map(|start| (start, *y)));
                    None
                }
            };
        }
        ranges.extend(since.map(|start| (start, bottom)));
        ranges
    }
}

/// Everything that has a place on the page.
pub(super) struct Stage<'m> {
    pub x: Axis,
    pub y: Axis,
    pub origin: Real,
    /// From left to right.
    pub spaces: Vec<Space>,
    /// The place of each participant in `spaces`.
    places: Vec<Option<usize>>,
    pub history: History<'m>,
    /// Messages may be wider than the distance between their participants.
    pub has_loose_messages: bool,
}

impl<'m> Stage<'m> {
    pub fn new(history: History<'m>, heads: Vec<(usize, Head)>, participants: usize) -> Self {
        let mut x = Axis::default();
        let origin = x.origin();
        let mut left = x.after(origin, 0.);
        let mut places = vec![None; participants];
        let mut spaces: Vec<Space> = Vec::new();
        for (participant, head) in heads {
            places[participant] = Some(spaces.len());
            let space = Space::new(&mut x, (&history, participant), (left, head));
            left = x.after(space.right, 0.);
            spaces.push(space);
        }
        Self {
            x,
            y: Axis::default(),
            origin,
            spaces,
            places,
            history,
            has_loose_messages: false,
        }
    }

    pub fn place_of(&self, participant: usize) -> Option<usize> {
        self.places[participant]
    }

    pub fn level(&self, space: usize, (event, future): (usize, Future)) -> usize {
        self.spaces[space]
            .lives
            .level(&self.history, (event, future))
    }

    /// How far to the right activity moves something at `event`.
    pub fn indent(&self, space: usize, (event, future): (usize, Future)) -> f64 {
        self.level(space, (event, future)) as f64 * LEVEL
    }

    /// The right edge of the widest activation.
    pub fn active_edge(&mut self, space: usize) -> Real {
        let space = &self.spaces[space];
        self.x
            .shifted(space.center, LEVEL * space.lives.deepest as f64)
    }

    /// Where the column starts with the margin it has by now.
    pub fn outer_left(&mut self, space: usize) -> Real {
        let space = &self.spaces[space];
        let margin = self.x.margin_size(space.before);
        self.x.shifted(space.left, -margin)
    }

    pub fn outer_right(&mut self, space: usize) -> Real {
        let space = &self.spaces[space];
        let margin = self.x.margin_size(space.after);
        self.x.shifted(space.right, margin)
    }

    /// Makes room for something that starts at `left` within the column.
    pub fn clear_left(&mut self, space: usize, left: Real) {
        let space = &self.spaces[space];
        let excess = self.x.value(space.left) - self.x.value(left);
        self.x.widen(space.before, excess);
    }

    pub fn clear_right(&mut self, space: usize, right: Real) {
        let space = &self.spaces[space];
        let excess = self.x.value(right) - self.x.value(space.right);
        self.x.widen(space.after, excess);
    }

    pub fn separate_columns(&mut self) {
        const GAP: f64 = 10.;
        for next in 1..self.spaces.len() {
            let end = self.outer_right(next - 1);
            let start = self.outer_left(next);
            let least = self.x.shifted(end, GAP);
            self.x.ensure_after(start, least);
        }
    }
}

/// A box around neighbouring participants.
#[derive(Debug)]
pub(super) struct Doll {
    pub group: usize,
    parent: Option<usize>,
    part: BoxPart,
    first: usize,
    last: usize,
}

/// The boxes in the order in which their first participants stand, outer ones first.
#[derive(Debug, Default)]
pub(super) struct Dolls {
    list: Vec<Doll>,
}

impl Dolls {
    /// Takes the boxes, from the outermost to the innermost, around the column at `place`.
    pub fn add(&mut self, place: usize, around: Vec<(usize, BoxPart)>) {
        let mut parent = None;
        for (group, part) in around {
            let known = self.list.iter().position(|doll| doll.group == group);
            match known {
                Some(known) => self.list[known].last = place,
                None => self.list.push(Doll {
                    group,
                    parent,
                    part,
                    first: place,
                    last: place,
                }),
            }
            parent = known.or(Some(self.list.len() - 1));
        }
    }

    /// The titles above and including that of a box.
    fn title_height(&self, index: usize) -> f64 {
        let next = |index: &usize| self.list[*index].parent;
        std::iter::successors(Some(index), next)
            .map(|index| self.list[index].part.height)
            .sum()
    }

    pub fn title_room(&self) -> f64 {
        (0..self.list.len())
            .map(|index| self.title_height(index))
            .fold(0., f64::max)
    }

    /// Keeps boxes apart from each other; `padding` is on both of their sides.
    pub fn separate(&self, stage: &mut Stage<'_>, padding: f64) {
        for doll in &self.list {
            doll.fit_title(stage);
        }
        for doll in &self.list {
            doll.keep_from_previous(stage, padding);
        }
        for doll in &self.list {
            doll.keep_from_next(stage, padding);
        }
    }

    pub fn reaches(&self, stage: &mut Stage<'_>) -> Vec<(Real, Real)> {
        let reach = |doll: &Doll| {
            let right = stage.outer_right(doll.last);
            (stage.outer_left(doll.first), stage.x.shifted(right, 10.))
        };
        self.list.iter().map(reach).collect()
    }

    /// The boxes with their places, `height` including the titles.
    pub fn draw(&self, stage: &mut Stage<'_>, height: f64) -> Vec<(usize, crate::klimt::Drawing)> {
        const SIDE: f64 = 4.;
        let draw = |(index, doll): (usize, &Doll)| {
            let (left, right) = (stage.outer_left(doll.first), stage.outer_right(doll.last));
            let (left, right) = (stage.x.value(left) - SIDE, stage.x.value(right) + SIDE);
            let above = self.title_height(index) - doll.part.height;
            let mut drawing = crate::klimt::Drawing::default();
            let inner = doll.part.draw((right - left, height - above));
            drawing.add(inner, super::studio::at(left, 1. + above));
            (doll.group, drawing)
        };
        self.list.iter().enumerate().map(draw).collect()
    }
}

impl Doll {
    fn fit_title(&self, stage: &mut Stage<'_>) {
        let (first, last) = (&stage.spaces[self.first], &stage.spaces[self.last]);
        let width = stage.x.value(last.right) - stage.x.value(first.left);
        let margin = (self.part.width + 10. - width) / 2.;
        let (before, after) = (first.before, last.after);
        stage.x.widen(before, margin);
        stage.x.widen(after, margin);
    }

    fn keep_from_previous(&self, stage: &mut Stage<'_>, padding: f64) {
        let space = &stage.spaces[self.first];
        let start = stage.x.beside(space.left, space.before, Way::Before);
        let previous = self
            .first
            .checked_sub(1)
            .map_or(stage.origin, |previous| stage.spaces[previous].right);
        let least = stage.x.shifted(previous, 10. + padding);
        stage.x.ensure_after(start, least);
    }

    fn keep_from_next(&self, stage: &mut Stage<'_>, padding: f64) {
        let Some(next) = stage.spaces.get(self.last + 1) else {
            return;
        };
        let start = stage.x.beside(next.left, next.before, Way::Before);
        let space = &stage.spaces[self.last];
        let end = stage.x.beside(space.right, space.after, Way::After);
        let least = stage.x.shifted(end, 20. + 2. * padding);
        stage.x.ensure_after(start, least);
    }
}
