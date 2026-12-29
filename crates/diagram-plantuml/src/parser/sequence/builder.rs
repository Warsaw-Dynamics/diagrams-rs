//! Turns the statements of a sequence diagram into its model.
//! Based on PlantUML MIT FactorySequenceNoteAcrossCommand and others. Copyright 2009-2024 Arnaud Roques.
use super::{numbering::Counter, syntax::*};
use crate::{
    parser::colors::{read_brush, read_color, read_link, read_stereotype},
    sequence::model::*,
};
use std::collections::HashMap;

/// Why a line that can be read cannot be used.
pub(super) type Refusal = &'static str;

#[derive(Default)]
pub(super) struct Builder {
    /// The one-based line of the next statement.
    pub line: usize,
    model: Sequence,
    codes: HashMap<String, usize>,
    counter: Counter,
    is_autoactivate: bool,
    ignores_pages: bool,
    /// The `create` events of participants that wait for the message that creates them.
    created: HashMap<usize, usize>,
    open_box: Option<usize>,
    /// The frames that are open, and whether a row of theirs is an `also`.
    frames: Vec<Frame>,
    /// The event that life events are tied to: a message, a divider or the end of a group.
    last_tie: Option<usize>,
    /// The messages of open activations.
    calls: Vec<usize>,
}

/// PlantUML's words about `/ note`.
const MERGE_WARNING: &str = "The leading '/' note-merge syntax is deprecated; use '&' to place notes on the same row instead.";

impl Builder {
    pub fn apply(&mut self, statement: Statement) -> Result<(), Refusal> {
        match statement {
            Statement::Declare {
                creates,
                kind,
                name,
                extras,
                ..
            } => self.declare((creates, kind), name, extras),
            Statement::Message(message) => self.message(*message)?,
            Statement::Note(note) => self.note(note)?,
            Statement::Reference {
                names,
                extras,
                text,
            } => self.reference(&names, extras, text),
            Statement::Group {
                parallel,
                word,
                colors,
                text,
            } => self.group((parallel, word), &colors, &text)?,
            Statement::Life(word, name, extras) => self.life(word, &name, &extras),
            Statement::LifeOfLast(LifeWord::Deactivate) => {
                let last = *self.calls.last().ok_or("nothing is active to deactivate")?;
                let called = self.message_at(last).and_then(|message| message.receiver());
                self.push_life(
                    called.ok_or("nothing is active to deactivate")?,
                    Life::Deactivate,
                );
            }
            Statement::LifeOfLast(_) => return Err("a participant's name is missing"),
            Statement::Return(extras, text) => self.reply(&extras, &text)?,
            Statement::Number(command) => {
                self.counter = std::mem::take(&mut self.counter).applied(command);
            }
            Statement::AutoActivate(on) => self.is_autoactivate = on,
            Statement::Divider(text) => {
                self.push(EventKind::Divider(text));
                self.last_tie = Some(self.model.events.len() - 1);
            }
            Statement::Delay(text) => self.push(EventKind::Delay(text)),
            Statement::Space(height) => self.push(EventKind::Space(height.unwrap_or(25.))),
            Statement::IgnorePages => self.ignores_pages = true,
            Statement::Page(_) if self.ignores_pages => {}
            Statement::Page(_) => self.push(EventKind::Page),
            Statement::Box { title, extras } => self.open_box(title, &extras),
            Statement::EndBox => {
                self.open_box = self
                    .open_box
                    .and_then(|index| self.model.boxes[index].parent);
            }
            Statement::Footbox(shown) => self.model.hidden.footbox = !shown,
            Statement::HideUnlinked(hidden) => self.model.hidden.unlinked = hidden,
            Statement::Span { from, to, text } => self.model.spans.push(Span { from, to, text }),
            Statement::Link(name, link) => {
                let index = self.find(&name);
                self.model.participants[index].link = read_link(&link);
            }
            Statement::Nothing => {}
        }
        Ok(())
    }

    /// How many frames are open.
    pub fn depth(&self) -> usize {
        self.frames.len()
    }

    pub fn finish(mut self) -> Sequence {
        while self.frames.pop().is_some() {
            self.push(EventKind::Close(Vec::new()));
        }
        self.model
    }

    fn push(&mut self, kind: EventKind) {
        self.push_beside(kind, false);
    }

    fn push_beside(&mut self, kind: EventKind, parallel: bool) {
        let parallel = parallel && !self.model.events.is_empty();
        self.model.events.push(Event {
            kind,
            parallel,
            line: self.line,
        });
    }

    /// The participant called `name`, which is added when nothing declared it.
    fn find(&mut self, name: &Name) -> usize {
        match self.codes.get(&name.code) {
            Some(index) => *index,
            None => self.add(name, 0),
        }
    }

    fn add(&mut self, name: &Name, order: i64) -> usize {
        let index = self.model.participants.len();
        self.codes.insert(name.code.clone(), index);
        self.model.participants.push(Participant {
            line: self.line,
            code: name.code.clone(),
            label: name.label.clone().unwrap_or_else(|| name.code.clone()),
            kind: Kind::Participant,
            stereotype: Stereotype::default(),
            order,
            color: None,
            link: None,
            group: self.open_box,
        });
        self.put(index);
        index
    }

    /// Puts a participant behind those with the same or a lower order.
    fn put(&mut self, index: usize) {
        let participants = &self.model.participants;
        let order = participants[index].order;
        let place = self
            .model
            .order
            .iter()
            .position(|other| order < participants[*other].order);
        self.model
            .order
            .insert(place.unwrap_or(self.model.order.len()), index);
    }

    /// A participant that is declared again only moves to the end.
    fn move_to_end(&mut self, index: usize) {
        self.model.order.retain(|known| *known != index);
        self.put(index);
        self.model.participants[index].group = self.open_box;
    }

    fn declare(&mut self, what: (bool, Option<Kind>), name: Name, extras: Extras) {
        let (creates, kind) = what;
        if let Some(index) = self.codes.get(&name.code) {
            return self.move_to_end(*index);
        }
        let index = self.add(&name, extras.order.unwrap_or(0));
        let participant = &mut self.model.participants[index];
        participant.kind = kind.unwrap_or(participant.kind);
        if let Some(text) = &extras.stereotype {
            participant.stereotype = read_stereotype(text);
        }
        participant.color = extras.colors.first().and_then(|color| read_brush(color));
        participant.link = extras.link.as_deref().and_then(read_link);
        if creates {
            self.push_life(index, Life::Create);
        }
    }

    fn resolve(&mut self, end: &EndText, is_left: bool) -> End {
        match end {
            EndText::Name(name) => End::At(self.find(name)),
            EndText::Left => End::Left,
            EndText::Right => End::Right,
            EndText::Near if is_left => End::NearLeft,
            EndText::Near => End::NearRight,
        }
    }

    fn message(&mut self, text: MessageText) -> Result<(), Refusal> {
        let from = self.resolve(&text.from, true);
        let first = self.resolve(&text.to, false);
        if from.participant().or(first.participant()).is_none() {
            return Err("an arrow without a participant");
        }
        self.send(&text, (from, first));
        Ok(())
    }

    fn send(&mut self, text: &MessageText, ends: (End, End)) {
        let reversed =
            is_reversed(&text.arrow) && ends.0.participant().and(ends.1.participant()).is_some();
        let goes_back = is_reversed(&text.arrow);
        let (from, to) = if goes_back { (ends.1, ends.0) } else { ends };
        if text.shorthands.contains(&Shorthand::Create)
            && let Some(target) = to.participant().or(from.participant())
        {
            self.push_life(target, Life::Create);
        }
        let message = Message {
            from,
            to,
            arrow: read_look(&text.arrow),
            text: text.text.clone(),
            number: None,
            notes: Vec::new(),
            life: Deeds::default(),
            others: text.others.iter().map(|name| self.find(name)).collect(),
            is_anchored: text.is_anchored && from.participant().and(to.participant()).is_some(),
            anchor: text.extras.anchor.clone(),
            link: text.extras.link.as_deref().and_then(read_link),
            stereotype: text
                .extras
                .stereotype
                .as_deref()
                .map(read_stereotype)
                .unwrap_or_default(),
            reversed,
        };
        self.push_message(message, text.parallel);
        self.change_lives(text, (from, to));
    }

    /// Follows `++`, `--` and `!!`, or `autoactivate` without them.
    fn change_lives(&mut self, text: &MessageText, (from, to): (End, End)) {
        let color = text.extras.colors.first().and_then(|name| read_color(name));
        let shades = Shades {
            fill: color,
            line: None,
        };
        let source = from.participant().or(to.participant());
        let target = to.participant().or(from.participant());
        let (Some(source), Some(target)) = (source, target) else {
            return;
        };
        for shorthand in &text.shorthands {
            match shorthand {
                Shorthand::Activate => self.push_life(target, Life::Activate(shades)),
                Shorthand::Deactivate => self.push_life(source, Life::Deactivate),
                Shorthand::Destroy => self.push_life(target, Life::Destroy),
                Shorthand::Create => {}
            }
        }
        if !self.is_autoactivate || !text.shorthands.is_empty() {
            return;
        }
        match text.arrow.body {
            Body::Dashed | Body::Dotted => self.push_life(source, Life::Deactivate),
            _ => self.push_life(target, Life::Activate(shades)),
        }
    }

    fn push_message(&mut self, message: Message, parallel: bool) {
        let number = self.counter.take();
        let text = fill_number(&message.text, number.as_deref());
        let event = self.model.events.len();
        let creation = match (message.from, message.to) {
            (from, End::At(target)) if from != message.to => self.created.remove(&target),
            _ => None,
        };
        let life = Deeds {
            creates: creation.is_some(),
            ..message.life
        };
        let message = Message {
            number,
            text,
            life,
            ..message
        };
        self.push_beside(EventKind::Message(Box::new(message)), parallel);
        if let Some(EventKind::Life(creation)) =
            creation.map(|index| &mut self.model.events[index].kind)
        {
            creation.message = Some(event);
        }
        self.last_tie = Some(event);
    }

    fn push_life(&mut self, participant: usize, life: Life) {
        let event = self.model.events.len();
        let message = match life {
            Life::Create => {
                self.created.insert(participant, event);
                None
            }
            _ => self.tie(participant, life),
        };
        self.push(EventKind::Life(LifeEvent {
            participant,
            life,
            message,
        }));
    }

    /// The last message, when it has to do with `participant` and nothing cuts it off.
    fn tie(&mut self, participant: usize, life: Life) -> Option<usize> {
        let last = self.last_tie?;
        let message = self.message_at(last)?;
        if !message.deals_with(participant) {
            return None;
        }
        if message.from != message.to || message.from == End::At(participant) {
            message.life.note(life);
        }
        match life {
            Life::Activate(_) => self.calls.push(last),
            Life::Deactivate => {
                self.calls.pop();
            }
            _ => {}
        }
        Some(last)
    }

    fn message_at(&mut self, index: usize) -> Option<&mut Message> {
        match &mut self.model.events.get_mut(index)?.kind {
            EventKind::Message(message) => Some(message),
            _ => None,
        }
    }

    fn life(&mut self, word: LifeWord, name: &Name, extras: &Extras) {
        let participant = self.find(name);
        let color = |index: usize| extras.colors.get(index).and_then(|name| read_color(name));
        let life = match word {
            LifeWord::Activate => Life::Activate(Shades {
                fill: color(0),
                line: color(1),
            }),
            LifeWord::Deactivate => Life::Deactivate,
            LifeWord::Destroy => Life::Destroy,
            LifeWord::Create => Life::Create,
        };
        self.push_life(participant, life);
    }

    fn reply(&mut self, extras: &Extras, text: &str) -> Result<(), Refusal> {
        let open = self.calls.last().copied();
        let call = open
            .or(self.last_tie)
            .and_then(|index| self.message_at(index))
            .cloned();
        let call = call.ok_or("a return without a call to answer")?;
        let color = extras.colors.first().and_then(|name| read_color(name));
        let called = call.receiver();
        let message = Message {
            from: call.to,
            to: call.from,
            arrow: Arrow {
                body: Body::Dashed,
                color: color.or(call.arrow.color),
                ..call.arrow
            },
            text: text.to_owned(),
            number: None,
            notes: Vec::new(),
            life: Deeds::default(),
            others: Vec::new(),
            is_anchored: false,
            anchor: extras.anchor.clone(),
            link: None,
            stereotype: Stereotype::default(),
            reversed: call.reversed,
        };
        self.push_message(message, false);
        if let Some(called) = called.filter(|_| open.is_some()) {
            self.push_life(called, Life::Deactivate);
        }
        Ok(())
    }

    fn note(&mut self, note: NoteText) -> Result<(), Refusal> {
        let place = self.find_place(&note.place)?;
        if note.text.is_none() && !matches!(place, Place::Beside(_)) {
            return Ok(());
        }
        let built = Note {
            shape: note.shape,
            place,
            text: note.text.unwrap_or_default(),
            color: note.extras.colors.first().and_then(|name| read_brush(name)),
            stereotype: note
                .extras
                .stereotype
                .as_deref()
                .map(read_stereotype)
                .unwrap_or_default(),
            link: note.extras.link.as_deref().and_then(read_link),
        };
        match (place, note.joining) {
            (Place::Beside(_), _) => return self.attach(built),
            (_, Joining::Merged) => self.merge(built),
            (_, joining) => self.push_beside(EventKind::Note(built), joining == Joining::Beside),
        }
        Ok(())
    }

    fn find_place(&mut self, place: &PlaceText) -> Result<Place, Refusal> {
        Ok(match place {
            PlaceText::Side(SideWord::Left, Some(name)) => Place::LeftOf(self.find(name)),
            PlaceText::Side(SideWord::Right, Some(name)) => Place::RightOf(self.find(name)),
            PlaceText::Side(side, None) => Place::Beside(match side {
                SideWord::Left => Beside::Left,
                SideWord::Right => Beside::Right,
                SideWord::Top => Beside::Top,
                SideWord::Bottom => Beside::Bottom,
            }),
            PlaceText::Side(..) => return Err("a note above or below a participant"),
            PlaceText::Over(names) => match names.as_slice() {
                [name] => Place::Over(self.find(name)),
                names => {
                    let over = self.find_all(names);
                    let (Some(first), Some(last)) = (over.first(), over.last()) else {
                        return Err("a note over nothing");
                    };
                    Place::OverSeveral(*first, *last)
                }
            },
            PlaceText::Across => Place::Across,
        })
    }

    /// Joins a note with the one before it.
    fn merge(&mut self, note: Note) {
        if !self
            .model
            .warnings
            .iter()
            .any(|warning| warning == MERGE_WARNING)
        {
            self.model.warnings.push(MERGE_WARNING.to_owned());
        }
        match self.model.events.last_mut().map(|event| &mut event.kind) {
            Some(EventKind::Notes(notes)) => notes.push(note),
            Some(kind @ EventKind::Note(_)) => {
                if let EventKind::Note(first) =
                    std::mem::replace(kind, EventKind::Notes(Vec::new()))
                {
                    *kind = EventKind::Notes(vec![first, note]);
                }
            }
            _ => self.push(EventKind::Note(note)),
        }
    }

    /// Ties a note to the last message, reference or row of a group.
    fn attach(&mut self, note: Note) -> Result<(), Refusal> {
        let last = self
            .model
            .events
            .iter_mut()
            .rev()
            .find_map(|event| match &mut event.kind {
                EventKind::Message(message) => {
                    Some((message.number.as_deref(), &mut message.notes))
                }
                EventKind::Reference(reference) => Some((None, &mut reference.notes)),
                EventKind::Close(notes) => Some((None, notes)),
                EventKind::Else(frame) => Some((None, &mut frame.notes)),
                _ => None,
            });
        let (number, notes) = last.ok_or("a note beside no message")?;
        let text = fill_number(&note.text, number);
        notes.push(Note { text, ..note });
        Ok(())
    }

    fn find_all(&mut self, names: &[Name]) -> Vec<usize> {
        names.iter().map(|name| self.find(name)).collect()
    }

    fn reference(&mut self, names: &[Name], extras: Extras, text: Option<String>) {
        let over = self.find_all(names);
        let mut colors = extras.colors.iter().map(|name| read_brush(name));
        let header = colors.next().flatten();
        let background = colors.next().flatten();
        self.push(EventKind::Reference(Reference {
            over,
            notes: Vec::new(),
            text: text.unwrap_or_default(),
            header,
            background,
            link: extras.link.as_deref().and_then(read_link),
        }));
    }

    fn group(
        &mut self,
        what: (bool, GroupWord),
        colors: &[String],
        text: &str,
    ) -> Result<(), Refusal> {
        let (parallel, word) = what;
        let color = |index: usize| colors.get(index).and_then(|name| read_brush(name));
        match word {
            GroupWord::Open(name) => {
                let frame = open_frame(name, text, (color(0), color(1)));
                self.frames.push(frame.clone());
                self.push_beside(EventKind::Open(frame), parallel);
            }
            GroupWord::Else | GroupWord::Also => {
                let frame = self.frames.last().ok_or("an else outside every group")?;
                let row = Frame {
                    comment: text.to_owned(),
                    background: color(1).or(color(0)),
                    header: None,
                    ..frame.clone()
                };
                self.push(EventKind::Else(row));
            }
            GroupWord::End => {
                self.frames.pop().ok_or("an end without a group")?;
                self.push(EventKind::Close(Vec::new()));
                self.last_tie = Some(self.model.events.len() - 1);
            }
        }
        Ok(())
    }

    fn open_box(&mut self, title: String, extras: &Extras) {
        let parent = self.open_box;
        self.open_box = Some(self.model.boxes.len());
        self.model.boxes.push(BoxGroup {
            parent,
            title,
            color: extras.colors.first().and_then(|name| read_brush(name)),
            stereotype: extras
                .stereotype
                .as_deref()
                .map(read_stereotype)
                .unwrap_or_default(),
        });
    }
}

/// Whether the arrow is written from its target to its source.
fn is_reversed(arrow: &ArrowText) -> bool {
    let crosses = [arrow.left, arrow.right].map(|head| head.mark == Some(Mark::Cross));
    arrow.right.tip.is_none() && arrow.left.tip.is_some() && crosses != [true, true]
}

/// The arrow in the direction of its message; it always has a head or a cross at its end.
fn read_look(arrow: &ArrowText) -> Arrow {
    let (start, finish) = match is_reversed(arrow) {
        true => (arrow.right, arrow.left),
        false => (arrow.left, arrow.right),
    };
    let is_bare = finish.tip.is_none() && finish.mark != Some(Mark::Cross);
    let tip = if is_bare {
        Some(Tip::Filled(Side::Whole))
    } else {
        finish.tip
    };
    Arrow {
        start,
        finish: Head { tip, ..finish },
        body: arrow.body,
        color: arrow.color.as_ref().and_then(|name| read_color(name)),
    }
}

/// Puts the number of a message, without its format, where the text asks for it.
fn fill_number(text: &str, number: Option<&str>) -> String {
    let Some(number) = number else {
        return text.to_owned();
    };
    let parts = number.split('<').enumerate();
    let plain = parts.map(|(index, part)| match index {
        0 => part,
        _ => part.split_once('>').map_or(part, |(_, rest)| rest),
    });
    text.replace("%autonumber%", &plain.collect::<String>())
}

type Paints = (Option<crate::scene::Brush>, Option<crate::scene::Brush>);

/// `group name [comment]` has a name of its own; other frames are named after their keyword.
fn open_frame(name: &str, text: &str, paints: Paints) -> Frame {
    let kind = match name {
        "par2" => FrameKind::Parallel,
        "partition" => FrameKind::Partition,
        _ => FrameKind::Group,
    };
    let (title, comment) = match name {
        "group" if text.is_empty() => (name, ""),
        "group" => split_comment(text).unwrap_or((text, "")),
        "partition" => (text, ""),
        _ => (name, text),
    };
    let (header, background) = match kind {
        FrameKind::Partition => (None, paints.1.or(paints.0)),
        _ => paints,
    };
    Frame {
        title: title.to_owned(),
        comment: comment.to_owned(),
        header,
        background,
        kind,
        notes: Vec::new(),
    }
}

fn split_comment(text: &str) -> Option<(&str, &str)> {
    let text = text.strip_suffix(']')?;
    // A link in the title keeps its brackets.
    let start = text
        .find("]]")
        .filter(|_| text.contains("[["))
        .map_or(0, |end| end + 2);
    let place = start + text.get(start..)?.find('[')?;
    let (title, comment) = (&text[..place], &text[place + 1..]);
    Some((title, comment))
}
