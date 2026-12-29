//! Draws the rows of a sequence diagram at their places.
//! Translated from PlantUML MIT sequencediagram/teoz/{PlayingSpace,Blotter,CommunicationTile*,CommunicationExoTile} and sequencediagram/LinkAnchor.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    arrow::Straight,
    groups::{GroupTile, ROW_MARGIN},
    heads::Position,
    lives::Future,
    loops::Depth,
    model::{Beside, End, EventKind, Span},
    parts::{CROSS, draw_end, draw_rounded},
    spaces::{LEVEL, Stage},
    studio::{Studio, area, at, block_of, dashed, look_of_text, plain},
    tiles::{
        Attached, Body, Border, LoopTile, NOTE_GAP, NoteTile, OuterTile, ReferenceTile,
        StraightTile, Tile,
    },
};
use crate::{
    RenderError, draw,
    klimt::{Drawing, Limits, Paint},
    scene::{Brush, Stroke},
    sketch::Element,
    style::Alignment,
};

/// An element whose shapes have places relative to the body of the diagram.
pub(super) type Sketch = (Element, Drawing);

/// Where the frame around some rows is.
#[derive(Clone, Copy)]
pub(super) struct Place {
    /// Its index among the elements in front.
    element: usize,
    left: f64,
    right: f64,
}

struct Inks {
    /// From a message to the notes above and below it.
    leader: Option<Stroke>,
    page: Option<Stroke>,
    end: Option<Stroke>,
}

/// Draws rows from top to bottom.
pub(super) struct Painter<'p, 'm> {
    pub stage: &'p mut Stage<'m>,
    /// The left and the right edge of the whole diagram.
    pub borders: (f64, f64),
    inks: Inks,
    pub backgrounds: Vec<Sketch>,
    pub foreground: Vec<Sketch>,
    /// The heads of participants that a message creates.
    pub heads: Vec<(usize, Drawing)>,
    pub delays: Vec<(f64, f64)>,
    frames: usize,
    ends: usize,
}

impl<'p, 'm> Painter<'p, 'm> {
    pub fn new(stage: &'p mut Stage<'m>, studio: &Studio<'_, '_>) -> Self {
        let leader = plain(&draw::stroke(&studio.style(&[])), 1.);
        Self {
            stage,
            borders: (0., 0.),
            inks: Inks {
                leader: dashed(&leader, 1.),
                page: draw::stroke(&studio.style(&["newpage"])),
                end: draw::stroke(&studio.style(&["lifeLine", "destroy"])),
            },
            backgrounds: Vec::new(),
            foreground: Vec::new(),
            heads: Vec::new(),
            delays: Vec::new(),
            frames: 0,
            ends: 0,
        }
    }

    /// The height of what was drawn in front of the lifelines, from the top of the body.
    pub fn height(&self) -> f64 {
        let drawings = self.foreground.iter().map(|(_, drawing)| drawing);
        let drawings = drawings.chain(self.heads.iter().map(|(_, drawing)| drawing));
        drawings
            .map(|drawing| drawing.limits)
            .fold(Limits::ZERO, Limits::union)
            .height()
    }

    /// Draws `tiles`; dividers of a group go to the element of its frame.
    pub fn draw(&mut self, tiles: &[Tile], frame: Option<Place>) {
        for tile in tiles {
            self.draw_tile(tile, frame);
        }
    }

    fn draw_tile(&mut self, tile: &Tile, frame: Option<Place>) {
        let y = self.stage.y.value(tile.gauge.min);
        let element = |kind| Element::new(format!("event-{:05}", tile.event), kind);
        match &tile.body {
            Body::Straight(_) | Body::Loop(_) | Body::Outer(_) => self.draw_message(tile, y),
            Body::Note(note) => {
                let sketch = self.draw_note(note, (tile.event, note.width(self.stage)), y);
                self.add(
                    Element {
                        link: note.part.link.clone(),
                        ..element("note")
                    },
                    sketch,
                );
            }
            Body::Notes(notes) => {
                for note in notes {
                    let sketch = self.draw_note(note, (tile.event, note.part.width), y);
                    self.add(
                        Element {
                            link: note.part.link.clone(),
                            ..element("note")
                        },
                        sketch,
                    );
                }
            }
            Body::Life(life) if life.has_cross => {
                let x = self.stage.x.value(self.stage.spaces[life.space].center);
                let participant = self.stage.spaces[life.space].participant;
                let sketch = draw_end(at(x, y + CROSS / 2.), self.inks.end.clone());
                self.add_end(participant, sketch);
            }
            Body::Group(group) => self.draw_group(group, tile.event, y),
            Body::Else(part) => {
                if let Some(Place {
                    element,
                    left,
                    right,
                }) = frame
                {
                    self.foreground[element]
                        .1
                        .add(part.draw(right - left), at(left, y));
                }
            }
            Body::Reference(part) => self.draw_reference(part, element("reference"), y),
            Body::Divider(part) => {
                let sketch = part.draw(self.borders.1 - self.borders.0);
                self.add_at(element("divider"), sketch, (self.borders.0, y));
            }
            Body::Delay(text) => {
                let left = tile.reach(self.stage).0;
                let x = self.stage.x.value(left);
                self.add_at(element("delay"), text.drawing.clone(), (x, y));
                self.delays.push((y, y + tile.height));
            }
            Body::Page => {
                let mut sketch = Drawing::default();
                sketch.line(
                    &[at(self.borders.0, y + 10.), at(self.borders.1, y + 10.)],
                    self.inks.page.clone(),
                );
                self.add(element("newpage"), sketch);
            }
            Body::Life(_) | Body::Space => {}
        }
    }

    fn add(&mut self, element: Element, drawing: Drawing) {
        self.foreground.push((element, drawing));
    }

    fn add_at(&mut self, element: Element, drawing: Drawing, (x, y): (f64, f64)) {
        let mut moved = Drawing::default();
        moved.add(drawing, at(x, y));
        self.add(element, moved);
    }

    fn add_end(&mut self, participant: usize, drawing: Drawing) {
        let mut element = Element::new(format!("destroy-{}", self.ends), "destroy");
        element.owner = format!("p{participant}");
        self.ends += 1;
        self.add(element, drawing);
    }
}

/// Messages.
impl Painter<'_, '_> {
    fn draw_message(&mut self, tile: &Tile, y: f64) {
        let Some(message) = self.stage.history.message(tile.event) else {
            return;
        };
        let name = |end: End| {
            end.participant()
                .map_or(String::new(), |index| format!("p{index}"))
        };
        let mut element = Element::new(format!("event-{:05}", tile.event), "message");
        element.owner = name(message.from);
        element.target = name(message.to);
        element.name = message.text.clone();
        element.link = message.link.clone();
        let mut drawing = Drawing::default();
        let is_top = |note: &&Attached| note.place == Beside::Top;
        let above: f64 = tile
            .notes
            .iter()
            .filter(is_top)
            .map(|note| note.part.height + NOTE_GAP)
            .sum();
        if !message.is_anchored {
            self.draw_arrow(&mut drawing, tile, y + above);
        }
        let mut y = y + above;
        for (index, note) in tile.notes.iter().enumerate() {
            if note.place == Beside::Top {
                y -= note.part.height + NOTE_GAP;
            }
            self.draw_attached(&mut drawing, (tile, index), y);
        }
        self.add(element, drawing);
    }

    fn draw_arrow(&mut self, drawing: &mut Drawing, tile: &Tile, y: f64) {
        match &tile.body {
            Body::Straight(straight) => self.draw_straight(drawing, (straight, tile.event), y),
            Body::Loop(own) => self.draw_loop(drawing, (own, tile), y),
            Body::Outer(outer) => self.draw_outer(drawing, (outer, tile.event), y),
            _ => {}
        }
    }

    fn draw_straight(
        &mut self,
        drawing: &mut Drawing,
        (tile, event): (&StraightTile, usize),
        y: f64,
    ) {
        let center = |space: usize| self.stage.x.value(self.stage.spaces[space].center);
        let source = center(tile.first);
        for (index, (other, arrow)) in tile.others.iter().enumerate() {
            let target = center(*other);
            let top = y + tile.arrow.line_top() + 2. * (index + 1) as f64;
            drawing.add(
                arrow.draw((target - source).abs(), 0.),
                at(source.min(target), top),
            );
        }
        let levels = [tile.first, tile.last]
            .map(|space| self.stage.level(space, (event, Future::WithoutEnds)));
        let target = self.stage.x.value(tile.target(self.stage));
        let (start, end) = match tile.is_reversed() {
            true => (
                target + LEVEL * levels[1] as f64,
                source + near_edge(levels[0]),
            ),
            false => (
                source + LEVEL * levels[0] as f64,
                target + near_edge(levels[1]),
            ),
        };
        if tile.creates {
            let space = &self.stage.spaces[tile.last];
            let x = if tile.is_reversed() {
                start - space.head.width
            } else {
                end
            };
            let mut head = Drawing::default();
            head.add(space.head.drawing(Position::Top).clone(), at(x, y));
            self.heads.push((space.participant, head));
        }
        drawing.add(tile.arrow.draw(end - start, 0.), at(start, y));
    }

    fn draw_loop(&mut self, drawing: &mut Drawing, (own, tile): (&LoopTile, &Tile), y: f64) {
        let level = |future| self.stage.level(own.space, (tile.event, future));
        let (level, after) = (level(Future::WithoutActivations), level(Future::Everything));
        let left = tile.reach_with(self.stage, 0).0;
        let mut x = self.stage.x.value(left);
        if !own.arrow.config.is_reversed {
            x += LEVEL * level.max(after) as f64;
        }
        let shift = (level as f64 - after as f64) * LEVEL;
        drawing.add(own.arrow.draw(Depth { level, shift }), at(x, y));
    }

    fn draw_outer(&mut self, drawing: &mut Drawing, (tile, event): (&OuterTile, usize), y: f64) {
        let reach = tile.reach(self.stage);
        let own = (self.stage.x.value(reach.0), self.stage.x.value(reach.1));
        let (mut left, mut right) = match (tile.border, tile.is_short) {
            (_, true) => own,
            (Border::Left, false) => (self.borders.0, own.1),
            (Border::Right, false) => (own.0, self.borders.1),
        };
        let shift = if tile.border == Border::Left {
            own.0 - left
        } else {
            own.1 - right
        };
        let level = self.stage.level(tile.space, (event, Future::WithoutEnds));
        match tile.border {
            _ if level == 0 => {}
            Border::Right => left += LEVEL * level as f64,
            Border::Left => right += LEVEL * (level as f64 - 2.),
        }
        const CIRCLE_ROOM: f64 = 6.;
        match tile.border {
            Border::Left if tile.arrow.has_circle(Border::Left) => left += CIRCLE_ROOM,
            Border::Right if tile.arrow.has_circle(Border::Right) => right -= CIRCLE_ROOM,
            _ => {}
        }
        drawing.add(tile.arrow.draw(right - left, shift), at(left, y));
    }

    /// Draws one of the notes of a message, which starts at `y` together with the notes before it.
    fn draw_attached(&mut self, drawing: &mut Drawing, (tile, index): (&Tile, usize), y: f64) {
        let note = &tile.notes[index];
        let inner = tile.reach_with(self.stage, index);
        let left = note.left(self.stage, (tile, inner));
        let value = |real| self.stage.x.value(real);
        let (x, message) = (value(left), (value(inner.0) + value(inner.1)) / 2.);
        let part = &note.part;
        let middle = x + part.width / 2.;
        match note.place {
            Beside::Left | Beside::Right => drawing.add(part.draw(part.width), at(x, y)),
            Beside::Top => {
                drawing.add(part.draw(part.width), at(x, y));
                let start = at(message, y + tile.contact + part.height + NOTE_GAP);
                drawing.line(
                    &[start, at(middle, y + part.height - 10.)],
                    self.inks.leader.clone(),
                );
            }
            Beside::Bottom => {
                let top = y + note.inner_height + NOTE_GAP;
                drawing.add(part.draw(part.width), at(x, top));
                drawing.line(
                    &[at(message, y + tile.contact), at(middle, top + 5.)],
                    self.inks.leader.clone(),
                );
            }
        }
    }
}

/// Where an arrow from the left ends on activations this deep.
fn near_edge(level: usize) -> f64 {
    if level == 0 {
        0.
    } else {
        LEVEL * (level as f64 - 2.)
    }
}

/// Notes, references and frames.
impl Painter<'_, '_> {
    fn draw_note(&mut self, note: &NoteTile, (event, width): (usize, f64), y: f64) -> Drawing {
        let left = note.left(self.stage, (event, width));
        let mut drawing = Drawing::default();
        drawing.add(note.part.draw(width), at(self.stage.x.value(left), y));
        drawing
    }

    fn draw_reference(&mut self, tile: &ReferenceTile, element: Element, y: f64) {
        let (left, right) = (
            self.stage.x.value(tile.reach.0),
            self.stage.x.value(tile.reach.1),
        );
        let mut drawing = Drawing::default();
        drawing.add(tile.part.draw(right - left), at(left, y));
        if let Some(note) = &tile.right {
            drawing.add(note.draw(note.width), at(right, y));
        }
        if let Some(note) = &tile.left {
            drawing.add(note.draw(note.width), at(left - note.width, y));
        }
        self.add(
            Element {
                link: tile.part.link.clone(),
                ..element
            },
            drawing,
        );
    }

    fn draw_group(&mut self, group: &GroupTile, event: usize, y: f64) {
        let index = self.frames;
        self.frames += 1;
        let (left, right) = (
            self.stage.x.value(group.frame.0),
            self.stage.x.value(group.frame.1),
        );
        let across = if group.part.is_partition {
            self.borders
        } else {
            (left, right)
        };
        let (top, size) = (y + ROW_MARGIN, (across.1 - across.0, group.frame_height));
        let mut back = Drawing::default();
        back.add(self.draw_background(group, size, top), at(across.0, top));
        self.backgrounds.push((
            Element::new(format!("frame-back-{index}"), "frame-background"),
            back,
        ));
        let mut element = Element::new(format!("frame-{index}"), "frame");
        if let EventKind::Open(frame) = &self.stage.history.events[event].kind {
            element.name = frame.title.clone();
        }
        let place = self.foreground.len();
        self.add_at(element, group.part.draw(size), (across.0, top));
        self.draw(
            &group.tiles,
            Some(Place {
                element: place,
                left,
                right,
            }),
        );
        let mut x = right;
        let mut notes = Drawing::default();
        for note in &group.right_notes {
            notes.add(note.draw(note.width), at(x, top));
            x += note.width;
        }
        x = left;
        for note in &group.left_notes {
            x -= note.width;
            notes.add(note.draw(note.width), at(x, top));
        }
        self.foreground[place].1.add(notes, at(0., 0.));
    }

    /// The colours of a group, which change at each `else`.
    fn draw_background(&self, group: &GroupTile, (width, height): (f64, f64), top: f64) -> Drawing {
        let mut changes: Vec<(f64, Option<Brush>)> = vec![(0., group.part.fill.clone())];
        for tile in group.tiles.iter().filter(|_| !group.part.is_partition) {
            let Body::Else(part) = &tile.body else {
                continue;
            };
            let fill = part
                .fill
                .clone()
                .and_then(draw::visible)
                .or_else(|| group.part.fill.clone());
            if changes.last().is_none_or(|(_, last)| *last != fill) {
                changes.push((self.stage.y.value(tile.gauge.min) - top + 1., fill));
            }
        }
        let mut drawing = Drawing::default();
        let count = changes.len();
        for (index, (start, fill)) in changes.iter().enumerate() {
            let end = changes.get(index + 1).map_or(height, |next| next.0);
            let Some(brush) = fill.clone() else {
                continue;
            };
            let stroke = Stroke {
                brush: brush.clone(),
                width: 1.,
                dash: Vec::new(),
            };
            let paint = Paint {
                fill: Some(brush),
                stroke: Some(stroke),
            };
            let bounds = area(0., *start, width, end - start);
            let corners = (index == 0, index + 1 == count);
            draw_rounded(&mut drawing, bounds, (group.part.corner, corners, paint));
        }
        drawing
    }
}

/// The distances between messages with anchors.
impl Painter<'_, '_> {
    pub fn draw_spans(
        &mut self,
        (tiles, spans): (&[Tile], &[Span]),
        studio: &mut Studio<'_, '_>,
    ) -> Result<(), RenderError> {
        for (index, span) in spans.iter().enumerate() {
            studio
                .context
                .budget
                .charge(self.stage.history.events.len())?;
            let ends = [&span.from, &span.to].map(|name| self.find_anchor(tiles, name));
            if let [Some(first), Some(last)] = ends {
                let drawing = draw_span((first, last), &span.text, studio)?;
                let event = self.stage.history.events.len() + index;
                self.add(
                    Element::new(format!("event-{event:05}"), "duration"),
                    drawing,
                );
            }
        }
        Ok(())
    }

    /// The middle of the message with this anchor and the height of its arrow.
    fn find_anchor(&mut self, tiles: &[Tile], name: &str) -> Option<(f64, f64)> {
        for tile in tiles {
            let found = match &tile.body {
                Body::Group(group) => self.find_anchor(&group.tiles, name),
                _ => {
                    let anchor = self
                        .stage
                        .history
                        .message(tile.event)
                        .and_then(|message| message.anchor.as_deref());
                    (anchor == Some(name)).then(|| {
                        (
                            self.find_middle(tile),
                            self.stage.y.value(tile.gauge.min) + tile.contact,
                        )
                    })
                }
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }

    fn find_middle(&mut self, tile: &Tile) -> f64 {
        if let Body::Outer(outer) = &tile.body
            && outer.border == Border::Left
            && !outer.is_short
        {
            return self.borders.0 + outer.arrow.width() / 2.;
        }
        let reach = tile.reach(self.stage);
        (self.stage.x.value(reach.0) + self.stage.x.value(reach.1)) / 2.
    }
}

fn draw_span(
    (first, last): ((f64, f64), (f64, f64)),
    text: &str,
    studio: &mut Studio<'_, '_>,
) -> Result<Drawing, RenderError> {
    let style = studio.style(&["arrow"]);
    let x = (first.0 + last.0) / 2.;
    let (top, bottom) = (first.1.min(last.1) + 2., first.1.max(last.1) - 2.);
    let stroke = plain(&draw::stroke(&style), 1.);
    let head = Paint {
        fill: stroke.as_ref().map(|stroke| stroke.brush.clone()),
        stroke: stroke.clone(),
    };
    let mut drawing = Drawing::default();
    drawing.line(&[at(x, top), at(x, bottom)], stroke);
    for (tip, way) in [(top, 1.), (bottom, -1.)] {
        let corners =
            [(-4., 10.), (0., 0.), (4., 10.), (0., 6.)].map(|(dx, dy)| at(x + dx, tip + way * dy));
        drawing.polygon(&corners, head.clone());
    }
    let label = block_of(&studio.text(text, look_of_text(&style).on(Alignment::Center))?);
    let y = (top + bottom) / 2. - label.height / 2.;
    drawing.add(label.drawing, at(x + 4., y));
    Ok(drawing)
}

impl Straight {
    /// Whether there is a circle at the end beside a border.
    fn has_circle(&self, border: Border) -> bool {
        match border {
            Border::Left => self.config.first.has_circle,
            Border::Right => self.config.last.has_circle,
        }
    }
}
