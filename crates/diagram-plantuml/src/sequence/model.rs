//! What a sequence diagram says, in the order it says it.
//! Follows MIT net/sourceforge/plantuml/sequencediagram. Copyright 2009-2024 Arnaud Roques.
use crate::{scene::Brush, style::Color};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Participant,
    Actor,
    Boundary,
    Control,
    Entity,
    Database,
    Collections,
    Queue,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Participant => "participant",
            Self::Actor => "actor",
            Self::Boundary => "boundary",
            Self::Control => "control",
            Self::Entity => "entity",
            Self::Database => "database",
            Self::Collections => "collections",
            Self::Queue => "queue",
        }
    }
}

/// `<<(C,#red) name>>`; the names keep the spaces around them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Stereotype {
    pub names: Vec<String>,
    pub spot: Option<(char, Color)>,
}

#[derive(Clone, Debug)]
pub(crate) struct Participant {
    /// Where it is first named; only the styles above hold for it.
    pub line: usize,
    pub code: String,
    pub label: String,
    pub kind: Kind,
    pub stereotype: Stereotype,
    pub order: i64,
    pub color: Option<Brush>,
    pub link: Option<String>,
    /// An index into [`Sequence::boxes`].
    pub group: Option<usize>,
}

#[derive(Clone, Debug)]
pub(crate) struct BoxGroup {
    pub parent: Option<usize>,
    pub title: String,
    pub color: Option<Brush>,
    pub stereotype: Stereotype,
}

/// Where an arrow starts or ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    At(usize),
    /// The left edge of the diagram.
    Left,
    /// The right edge of the diagram.
    Right,
    /// Just beside the other end, on its left.
    NearLeft,
    /// Just beside the other end, on its right.
    NearRight,
}
impl End {
    pub fn participant(self) -> Option<usize> {
        match self {
            Self::At(index) => Some(index),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Upper,
    Lower,
    Whole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tip {
    Filled(Side),
    Open(Side),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Circle,
    Cross,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Head {
    pub tip: Option<Tip>,
    pub mark: Option<Mark>,
    /// How much lower this end is than the other.
    pub slant: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Body {
    Solid,
    Dashed,
    Dotted,
    Hidden,
}

#[derive(Clone, Debug)]
pub(crate) struct Arrow {
    pub start: Head,
    pub finish: Head,
    pub body: Body,
    pub color: Option<Color>,
}

#[derive(Clone, Debug)]
pub(crate) struct Message {
    pub from: End,
    pub to: End,
    pub arrow: Arrow,
    pub text: String,
    pub number: Option<String>,
    pub notes: Vec<Note>,
    /// What the life events tied to this message do.
    pub life: Deeds,
    /// Further targets of `A -> B & C`, whose arrows have no text.
    pub others: Vec<usize>,
    /// Starts or ends at an anchor in the page and stays undrawn.
    pub is_anchored: bool,
    pub anchor: Option<String>,
    pub link: Option<String>,
    pub stereotype: Stereotype,
    /// Drawn towards the left when both ends are the same participant.
    pub reversed: bool,
}

impl Message {
    pub fn deals_with(&self, participant: usize) -> bool {
        [self.from, self.to].contains(&End::At(participant))
    }

    /// Its second participant: the only one when the other end is a border.
    pub fn receiver(&self) -> Option<usize> {
        self.to.participant().or(self.from.participant())
    }
}

/// The kinds of life events that a message has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Deeds {
    pub activates: bool,
    pub deactivates: bool,
    pub destroys: bool,
    pub creates: bool,
}

impl Deeds {
    pub fn note(&mut self, life: Life) {
        match life {
            Life::Create => self.creates = true,
            Life::Activate(_) => self.activates = true,
            Life::Deactivate => self.deactivates = true,
            Life::Destroy => self.destroys = true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoteShape {
    Folded,
    Hexagon,
    Rectangle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    LeftOf(usize),
    RightOf(usize),
    Over(usize),
    OverSeveral(usize, usize),
    Across,
    /// Beside, above or below the message it belongs to.
    Beside(Beside),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Beside {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Debug)]
pub(crate) struct Note {
    pub shape: NoteShape,
    pub place: Place,
    pub text: String,
    pub color: Option<Brush>,
    pub stereotype: Stereotype,
    pub link: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Reference {
    pub over: Vec<usize>,
    pub notes: Vec<Note>,
    pub text: String,
    pub header: Option<Brush>,
    pub background: Option<Brush>,
    pub link: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Frame {
    /// The word in the corner.
    pub title: String,
    pub comment: String,
    pub header: Option<Brush>,
    pub background: Option<Brush>,
    pub kind: FrameKind,
    /// Notes tied to an `else`, which PlantUML does not draw.
    pub notes: Vec<Note>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrameKind {
    Group,
    /// Its rows stand side by side.
    Parallel,
    /// As wide as the picture, with its title in the middle.
    Partition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Life {
    Create,
    Activate(Shades),
    Deactivate,
    Destroy,
}

/// The colours of an activation, where the document gives them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Shades {
    pub fill: Option<Color>,
    pub line: Option<Color>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LifeEvent {
    pub participant: usize,
    pub life: Life,
    /// The event of the message it is tied to.
    pub message: Option<usize>,
}

#[derive(Clone, Debug)]
pub(crate) enum EventKind {
    Message(Box<Message>),
    Note(Note),
    /// Notes joined on one row.
    Notes(Vec<Note>),
    Reference(Reference),
    Open(Frame),
    Else(Frame),
    Close(Vec<Note>),
    Divider(String),
    Delay(String),
    Space(f64),
    Page,
    Life(LifeEvent),
}

/// The distance between two anchored messages.
#[derive(Clone, Debug)]
pub(crate) struct Span {
    pub from: String,
    pub to: String,
    pub text: String,
}

#[derive(Clone, Debug)]
pub(crate) struct Event {
    pub kind: EventKind,
    /// Stands beside the event before it.
    pub parallel: bool,
    /// Where it is written; only the styles above hold for it.
    pub line: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Sequence {
    pub participants: Vec<Participant>,
    /// Indexes into `participants`, from left to right.
    pub order: Vec<usize>,
    pub boxes: Vec<BoxGroup>,
    pub events: Vec<Event>,
    pub spans: Vec<Span>,
    /// What PlantUML warns about above the picture.
    pub warnings: Vec<String>,
    /// Commands in the text that hide parts of the drawing.
    pub hidden: Hidden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Hidden {
    pub footbox: bool,
    pub unlinked: bool,
}
