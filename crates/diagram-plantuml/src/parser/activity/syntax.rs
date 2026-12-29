//! What one line of an activity diagram says.
use crate::activity::model::{Join, Side, Symbol};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line {
    pub core: Core,
    /// Looks before the statement.
    pub lead: Vec<Extra>,
    pub extras: Vec<Extra>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Extra {
    Color(String),
    Stereotype(String),
    Link(String),
}

/// The labels of a condition, as written between brackets.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Asked {
    pub test: Option<String>,
    /// After `is` or `equals`.
    pub value: Option<String>,
    /// After `then`.
    pub then: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Core {
    Action(String),
    Spot(String),
    Start,
    Stop,
    End,
    Kill,
    Break,
    Label(String),
    Goto(String),
    /// The colours of the next arrow, and its text.
    Arrow {
        style: String,
        text: Option<String>,
    },
    ArrowColor,
    If(Asked),
    ElseIf {
        incoming: Option<String>,
        asked: Asked,
    },
    Else(Option<String>),
    EndIf,
    Switch(String),
    Case(String),
    EndSwitch,
    Repeat(Option<String>),
    RepeatWhile {
        asked: Asked,
        out: Option<String>,
        arrow: Option<(String, Option<String>)>,
    },
    Backward {
        incoming: Option<String>,
        text: String,
        outgoing: Option<String>,
    },
    While(Asked),
    EndWhile(Option<String>),
    Fork,
    ForkAgain,
    EndFork {
        join: Join,
        label: Option<String>,
    },
    Split,
    SplitAgain,
    EndSplit,
    Open {
        symbol: Symbol,
        title: String,
        /// The whole line when the brace that opens the group is missing.
        header: Option<String>,
    },
    Close,
    Lane {
        name: String,
        label: Option<String>,
    },
    Note {
        is_floating: bool,
        side: Option<Side>,
        /// `None` when the lines below hold it.
        text: Option<String>,
    },
    Nothing,
}
