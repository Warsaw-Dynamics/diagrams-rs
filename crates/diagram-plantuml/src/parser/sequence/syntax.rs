//! One line of a sequence diagram as written: names are not resolved yet.
use crate::sequence::model::{Body, Head, Kind, NoteShape};

/// A participant's name, and the text to show when the line gives one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Name {
    pub code: String,
    pub label: Option<String>,
}
impl Name {
    pub fn plain(code: String) -> Self {
        Self { code, label: None }
    }
    pub fn shown(code: String, label: String) -> Self {
        Self {
            code,
            label: Some(label),
        }
    }
}

/// Everything that may follow a name; which of them a statement uses is its own matter.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Extra {
    Stereotype(String),
    Color(String),
    Link(String),
    Order(i64),
    Anchor(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Extras {
    pub stereotype: Option<String>,
    /// The first is the main colour.
    pub colors: Vec<String>,
    pub link: Option<String>,
    pub order: Option<i64>,
    pub anchor: Option<String>,
}
impl From<Vec<Extra>> for Extras {
    fn from(list: Vec<Extra>) -> Self {
        list.into_iter().fold(Self::default(), |mut extras, extra| {
            match extra {
                Extra::Stereotype(text) => {
                    extras.stereotype = Some(match extras.stereotype {
                        Some(first) => format!("{first}>><<{text}"),
                        None => text,
                    });
                }
                Extra::Color(text) => extras.colors.push(text),
                Extra::Link(text) => extras.link = Some(text),
                Extra::Order(order) => extras.order = Some(order),
                Extra::Anchor(name) => extras.anchor = extras.anchor.or(Some(name)),
            }
            extras
        })
    }
}

/// Tells what follows a message's names apart.
pub(crate) fn split_tail(tail: Vec<Result<Shorthand, Extra>>) -> (Vec<Shorthand>, Vec<Extra>) {
    let mut shorthands = Vec::new();
    let mut extras = Vec::new();
    for item in tail {
        match item {
            Ok(shorthand) => shorthands.push(shorthand),
            Err(extra) => extras.push(extra),
        }
    }
    (shorthands, extras)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum EndText {
    Name(Name),
    /// `[`
    Left,
    /// `]`
    Right,
    /// `?`
    Near,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ArrowText {
    pub left: Head,
    pub right: Head,
    pub body: Body,
    pub color: Option<String>,
}

/// `++`, `--`, `**` or `!!` after a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shorthand {
    Activate,
    Deactivate,
    Create,
    Destroy,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MessageText {
    pub parallel: bool,
    pub from: EndText,
    pub arrow: ArrowText,
    pub to: EndText,
    pub others: Vec<Name>,
    pub shorthands: Vec<Shorthand>,
    /// An end has an anchor of its own.
    pub is_anchored: bool,
    pub extras: Extras,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SideWord {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PlaceText {
    Side(SideWord, Option<Name>),
    Over(Vec<Name>),
    Across,
}

/// How a note stands to the event before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Joining {
    Apart,
    /// `& note`
    Beside,
    /// `/ note`
    Merged,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NoteText {
    pub joining: Joining,
    pub shape: NoteShape,
    pub place: PlaceText,
    pub extras: Extras,
    /// `None` when the text is on the lines that follow.
    pub text: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GroupWord {
    Open(&'static str),
    Also,
    Else,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LifeWord {
    Activate,
    Deactivate,
    Destroy,
    Create,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Numbering {
    Start {
        start: Option<String>,
        step: Option<i64>,
        format: Option<String>,
    },
    Stop,
    Resume {
        step: Option<i64>,
        format: Option<String>,
    },
    /// Raises the part named by a letter, `A` being the first.
    Raise(Option<char>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Statement {
    Declare {
        creates: bool,
        kind: Option<Kind>,
        name: Name,
        extras: Extras,
        /// The label is on the lines that follow.
        opens: bool,
    },
    Message(Box<MessageText>),
    Note(NoteText),
    Reference {
        names: Vec<Name>,
        extras: Extras,
        text: Option<String>,
    },
    Group {
        parallel: bool,
        word: GroupWord,
        colors: Vec<String>,
        text: String,
    },
    Life(LifeWord, Name, Extras),
    /// Of the participant that was activated last.
    LifeOfLast(LifeWord),
    Return(Extras, String),
    Number(Numbering),
    AutoActivate(bool),
    Divider(String),
    Delay(String),
    /// `None` is `|||`.
    Space(Option<f64>),
    Page(String),
    IgnorePages,
    Box {
        title: String,
        extras: Extras,
    },
    EndBox,
    Footbox(bool),
    HideUnlinked(bool),
    Span {
        from: String,
        to: String,
        text: String,
    },
    Link(Name, String),
    /// Understood, but it changes nothing here.
    Nothing,
}
