//! Frames around rows: their heights, and the room they need beside their participants.
//! Translated from PlantUML MIT sequencediagram/teoz/{GroupingTile,PartitionTile,ElseTile}.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    gauge::Gauge,
    model::{Beside, EventKind, Frame, FrameKind, Note, Place},
    parts::{GroupPart, NotePart},
    real::Real,
    spaces::Stage,
    tiles::{Body, Maker, Reach, Tile},
};
use crate::RenderError;

const LEFT_MARGIN: f64 = 3.;
const RIGHT_MARGIN: f64 = 9.;
/// Above and below the frame.
pub(super) const ROW_MARGIN: f64 = 4.;
/// Left and right within the frame.
const PADDING: f64 = 16.;
/// Below the title and below the last row together.
const SPARE: f64 = 20.;
const CLEARANCE: f64 = PADDING + RIGHT_MARGIN;
/// Frames in frames; each takes a part of the stack.
const DEEPEST: usize = 100;

/// A frame with the rows inside it.
pub(super) struct GroupTile {
    pub part: GroupPart,
    pub tiles: Vec<Tile>,
    /// The left and the right line of the frame.
    pub frame: Reach,
    /// The height of the frame itself.
    pub frame_height: f64,
    pub left_notes: Vec<NotePart>,
    pub right_notes: Vec<NotePart>,
}

fn sum_widths(notes: &[NotePart]) -> f64 {
    notes.iter().map(|note| note.width).sum()
}

impl GroupTile {
    /// The room the frame and its notes need.
    pub fn outer_reach(&self, stage: &mut Stage<'_>) -> Reach {
        let left = stage
            .x
            .shifted(self.frame.0, -LEFT_MARGIN - sum_widths(&self.left_notes));
        let right = stage
            .x
            .shifted(self.frame.1, RIGHT_MARGIN + sum_widths(&self.right_notes));
        (left, right)
    }

    /// Ties the places of what is inside, and keeps the participants beside the frame out of it.
    pub fn separate(&self, stage: &mut Stage<'_>) {
        for tile in &self.tiles {
            tile.separate(stage);
        }
        let Some((first, last)) = find_columns(&self.tiles, stage) else {
            return;
        };
        if let Some(next) = stage.spaces.get(last + 1).map(|space| space.center) {
            let least = stage.x.shifted(stage.spaces[last].center, CLEARANCE);
            stage.x.ensure_after(next, least);
            self.keep_before(stage, (next, CLEARANCE));
        }
        if let Some(previous) = first
            .checked_sub(1)
            .map(|previous| stage.spaces[previous].center)
        {
            let least = stage.x.shifted(previous, CLEARANCE);
            stage.x.ensure_after(stage.spaces[first].center, least);
            self.keep_after(stage, (previous, CLEARANCE));
        }
    }

    fn keep_before(&self, stage: &mut Stage<'_>, (next, margin): (Real, f64)) {
        self.keep_title_before(stage, (next, margin));
        for tile in &self.tiles {
            if let Body::Group(group) = &tile.body {
                let margin = margin + CLEARANCE + sum_widths(&group.right_notes);
                group.keep_before(stage, (next, margin));
                continue;
            }
            for edge in find_right_edges(tile, stage) {
                let least = stage.x.shifted(edge, margin);
                stage.x.ensure_after(next, least);
            }
        }
    }

    fn keep_title_before(&self, stage: &mut Stage<'_>, (next, margin): (Real, f64)) {
        let Some((first, _)) = find_columns(&self.tiles, stage) else {
            return;
        };
        let overhangs = self.tiles.iter().filter_map(|tile| match &tile.body {
            Body::Note(note) if note.first == first => Some(note.overhang(stage)),
            _ => None,
        });
        let overhang = overhangs.fold(0., f64::max);
        let width = self.part.width + 16. - PADDING - PADDING - overhang + margin;
        let least = stage.x.shifted(stage.spaces[first].center, width);
        stage.x.ensure_after(next, least);
    }

    fn keep_after(&self, stage: &mut Stage<'_>, (previous, margin): (Real, f64)) {
        for tile in &self.tiles {
            if let Body::Group(group) = &tile.body {
                let margin = margin + CLEARANCE + sum_widths(&group.left_notes);
                group.keep_after(stage, (previous, margin));
                continue;
            }
            for edge in find_left_edges(tile, stage) {
                let least = stage.x.shifted(previous, margin);
                stage.x.ensure_after(edge, least);
            }
        }
    }
}

/// The first and the last participant that the rows have to do with.
fn find_columns(tiles: &[Tile], stage: &Stage<'_>) -> Option<(usize, usize)> {
    let columns = tiles.iter().filter_map(|tile| match &tile.body {
        Body::Group(group) => find_columns(&group.tiles, stage),
        _ => {
            let touched = tile.touched(stage);
            Some((
                touched.iter().copied().min()?,
                touched.iter().copied().max()?,
            ))
        }
    });
    columns.reduce(|all, columns| (all.0.min(columns.0), all.1.max(columns.1)))
}

/// Whether the outermost of the notes tied to a message is on this side.
fn ends_with(tile: &Tile, side: Beside) -> bool {
    tile.notes.last().is_some_and(|note| note.place == side)
}

/// Whether the edges of `tile` on one side do not depend on the participants beside it.
fn has_firm_edge(tile: &Tile, side: Beside) -> bool {
    match &tile.body {
        Body::Straight(_) => ends_with(tile, side),
        Body::Loop(_) => tile.notes.is_empty() || ends_with(tile, side),
        Body::Life(_) | Body::Reference(_) => true,
        Body::Divider(_) => side == Beside::Right,
        _ => false,
    }
}

fn find_right_edges(tile: &Tile, stage: &mut Stage<'_>) -> Vec<Real> {
    match &tile.body {
        Body::Note(note) => note.edges(stage, tile.event).1,
        _ if has_firm_edge(tile, Beside::Right) => vec![tile.drawn_reach(stage).1],
        _ => Vec::new(),
    }
}

fn find_left_edges(tile: &Tile, stage: &mut Stage<'_>) -> Vec<Real> {
    match &tile.body {
        Body::Note(note) => note.edges(stage, tile.event).0,
        _ if has_firm_edge(tile, Beside::Left) => vec![tile.drawn_reach(stage).0],
        _ => Vec::new(),
    }
}

/// The height of rows; those that stand side by side have their arrows at one height.
fn measure_rows(tiles: &[Tile]) -> f64 {
    let mut total = 0.;
    let mut row: Vec<&Tile> = Vec::new();
    let mut is_shared = false;
    for tile in tiles {
        if tile.is_parallel {
            is_shared = true;
        } else if !matches!(tile.body, Body::Life(_)) {
            total += measure_row(&row, is_shared);
            row.clear();
            is_shared = false;
        }
        row.push(tile);
    }
    total + measure_row(&row, is_shared)
}

fn measure_row(row: &[&Tile], is_shared: bool) -> f64 {
    if is_shared {
        let above = row.iter().map(|tile| tile.contact).fold(0., f64::max);
        let below = row
            .iter()
            .map(|tile| tile.height - tile.contact)
            .fold(0., f64::max);
        return above + below;
    }
    row.iter().map(|tile| tile.height).sum()
}

impl<'m> Maker<'_, 'm, '_, '_> {
    /// A frame with everything up to its end.
    pub fn make_group(&mut self, frame: &'m Frame, gauge: &Gauge) -> Result<Tile, RenderError> {
        if self.depth == DEEPEST {
            let message = format!("PlantUML sequence groups more than {DEEPEST} deep");
            return Err(RenderError::UnsupportedFeature(message));
        }
        let part = match frame.kind {
            FrameKind::Partition => GroupPart::set_partition(self.studio, frame)?,
            _ => GroupPart::set(self.studio, frame)?,
        };
        let event = self.next - 1;
        let is_parallel = self.stage.history.events[event].parallel;
        let top = if is_parallel { gauge.min } else { gauge.max };
        let start = self
            .stage
            .y
            .after(top, part.height + SPARE / 2. + ROW_MARGIN);
        let start = Gauge::of_height(&mut self.stage.y, start, 0.);
        self.depth += 1;
        let tiles = self.make_rows(start)?;
        self.depth -= 1;
        let (left_notes, right_notes) = self.end_group()?;
        let body = measure_rows(&tiles);
        let height = part.height + body + SPARE + 2. * ROW_MARGIN;
        let shift = LEFT_MARGIN + sum_widths(&left_notes);
        let group = GroupTile {
            frame: self.frame_rows(&tiles, (part.width, shift)),
            frame_height: body + part.height + SPARE / 2.,
            part,
            tiles,
            left_notes,
            right_notes,
        };
        let bottom = self.stage.y.after(top, height);
        if is_parallel {
            self.stage.y.ensure_after(bottom, gauge.max);
        }
        let gauge = Gauge::new(top, bottom);
        let tile = self.tile((height, 0.), (gauge, Body::Group(Box::new(group))));
        Ok(Tile {
            event,
            is_parallel,
            ..tile
        })
    }

    /// The lines left and right of the rows; `shift` is how far the elses start before the frame.
    fn frame_rows(&mut self, tiles: &[Tile], (width, shift): (f64, f64)) -> Reach {
        let stage = &mut *self.stage;
        let (mut left, mut right, mut elses) = (Vec::new(), Vec::new(), Vec::new());
        for tile in tiles {
            match &tile.body {
                Body::Else(part) => elses.push(part.width),
                Body::Space => {}
                _ => {
                    let reach = tile.drawn_reach(stage);
                    left.push(stage.x.shifted(reach.0, -PADDING));
                    right.push(stage.x.shifted(reach.1, PADDING));
                }
            }
        }
        if left.is_empty() {
            left.push(stage.origin);
        }
        let left = stage.x.least(left);
        right.extend(
            elses
                .into_iter()
                .map(|width| stage.x.shifted(left, width - shift)),
        );
        right.push(stage.x.shifted(left, width + 16.));
        (left, stage.x.most(right))
    }

    /// Goes past the end of a group and takes the notes left and right of it.
    fn end_group(&mut self) -> Result<(Vec<NotePart>, Vec<NotePart>), RenderError> {
        let events: &'m [super::model::Event] = self.stage.history.events;
        let Some(EventKind::Close(notes)) = events.get(self.next).map(|event| &event.kind) else {
            return Ok((Vec::new(), Vec::new()));
        };
        self.next += 1;
        let is_left = |note: &&Note| note.place == Place::Beside(Beside::Left);
        let (left, right): (Vec<_>, Vec<_>) = notes.iter().partition(is_left);
        let mut set = |notes: Vec<&Note>| -> Result<Vec<_>, RenderError> {
            notes
                .into_iter()
                .map(|note| NotePart::set(self.studio, note))
                .collect()
        };
        Ok((set(left)?, set(right)?))
    }
}
