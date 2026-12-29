//! What one line of an activity diagram in the old syntax says.
use crate::graphs::Side;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Place {
    /// `(*)`, with what stands behind the star.
    Round(String),
    /// `===name===`
    Bar(String),
    Activity {
        code: String,
        title: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Look {
    Color(String),
    Stereotype(String),
    Link(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub place: Place,
    pub partition: Option<String>,
    pub looks: Vec<Look>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shaft {
    Solid,
    Dotted,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Arrow {
    pub shaft: Shaft,
    /// The number of dashes.
    pub length: usize,
    pub direction: Option<Direction>,
    /// What stands in brackets within the arrow.
    pub styles: Vec<String>,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Subject {
    /// The activity before the note.
    Last(Side),
    Of(Side, Place),
    Link,
    Nothing,
}

/// A missing start of an arrow is the activity before it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Step {
    Link {
        from: Option<Target>,
        arrow: Arrow,
        to: Target,
    },
    If {
        from: Option<Target>,
        arrow: Option<Arrow>,
        test: String,
    },
    Else,
    EndIf,
    Open {
        name: String,
        looks: Vec<Look>,
    },
    Close,
    Note {
        subject: Subject,
        looks: Vec<Look>,
        /// `None` when the lines below hold it.
        text: Option<String>,
    },
}
