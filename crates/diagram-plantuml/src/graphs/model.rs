//! The elements and links of a diagram, with every name resolved.
use super::syntax::{Arrow, Flow, Head, Keyword, Line, Middle, Side, Stacking};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    Class,
    Description,
    State,
    /// In the old syntax.
    Activity,
}

#[derive(Clone, Debug)]
pub(crate) struct Diagram {
    pub family: Family,
    pub flow: Flow,
    /// Parents come before their children.
    pub entities: Vec<Entity>,
    pub links: Vec<Link>,
    /// Between the regions of the whole diagram.
    pub regions: Vec<Stacking>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Not said yet: an actor or an interface of a description diagram.
    Unknown,
    Class(Keyword),
    Object,
    Map,
    Json,
    /// Elements of component, deployment and use case diagrams, and packages.
    Symbol(Keyword),
    State,
    Activity,
    Start,
    End,
    History,
    DeepHistory,
    Bar,
    Choice,
    EntryPoint,
    ExitPoint,
    Pin,
    OutputPin,
    Expansion,
    ExpansionOutput,
    SdlReceive,
    Note,
    /// The notes on members at one side of an element.
    Tips,
    /// Where an association class meets its association.
    Junction,
    /// The interface at the end of `()-`.
    Lollipop,
    /// The text of a transition between its two halves.
    Label,
    /// Keeps its members close together and is not drawn.
    Together,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    Leaf,
    Group,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Presence {
    Shown,
    /// Keeps its place.
    Invisible,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// Only mentioned, for example at the end of an arrow.
    Mentioned,
    Declared,
}

#[derive(Clone, Debug)]
pub(crate) struct Entity {
    /// Unique in the diagram.
    pub name: String,
    /// Without the names of the groups around it.
    pub short_name: String,
    /// When its name was met first; elements stand in this order.
    pub serial: usize,
    pub parent: Option<usize>,
    pub depth: usize,
    /// The region of the parent it lies in.
    pub region: usize,
    /// How the regions inside it follow each other: one less than there are regions.
    pub regions: Vec<Stacking>,
    pub kind: Kind,
    pub form: Form,
    pub presence: Presence,
    pub origin: Origin,
    /// Lines are separated by line feeds.
    pub title: String,
    pub generic: Option<String>,
    /// Whether a stereotype such as `<<package>>` chose the shape.
    pub is_shaped: bool,
    pub stereotypes: Vec<String>,
    pub tags: Vec<String>,
    /// As written after `#`.
    pub colors: Vec<String>,
    /// As written after `##`.
    pub outlines: Vec<String>,
    pub hyperlink: Option<String>,
    pub visibility: Option<char>,
    /// Members, the lines of a note or a state's description.
    pub body: Vec<String>,
    /// Of [`Kind::Tips`], from the top.
    pub tips: Vec<MemberNote>,
    /// The keys of qualified associations on its lower and on its upper side.
    pub keys: [Vec<String>; 2],
    pub line: usize,
}

impl Entity {
    pub fn is_group(&self) -> bool {
        self.form == Form::Group
    }

    pub fn is_shown(&self) -> bool {
        self.presence == Presence::Shown
    }

    pub fn is_present(&self) -> bool {
        self.presence != Presence::Gone
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct End {
    pub entity: usize,
    /// The field or method the link ends at.
    pub member: Option<String>,
    pub label: Option<String>,
    pub role: Option<String>,
    /// The key of a qualified association.
    pub qualifier: Option<String>,
}

/// Where a label points: `: owns >`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pointer {
    ToTail,
    ToHead,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LinkNote {
    pub lines: Vec<String>,
    pub colors: Vec<String>,
    pub side: Side,
}

/// A note on a field or method.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MemberNote {
    pub member: String,
    pub lines: Vec<String>,
    pub colors: Vec<String>,
    pub stereotypes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinkKind {
    Plain,
    /// Between a note and its subject.
    Note,
    /// Only keeps its ends in place.
    Unseen,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Link {
    pub kind: LinkKind,
    pub tail: End,
    pub head: End,
    /// Written from its end to its start, to the left or up.
    pub is_inverted: bool,
    pub tail_mark: Head,
    pub head_mark: Head,
    pub line: Line,
    pub middle: Option<Middle>,
    /// 1 keeps both ends in one rank.
    pub length: usize,
    pub label: Option<String>,
    pub pointer: Option<Pointer>,
    pub styles: Vec<String>,
    pub stereotypes: Vec<String>,
    pub hyperlink: Option<String>,
    pub note: Option<LinkNote>,
    pub weight: Option<u32>,
    pub presence: Presence,
    pub source_line: usize,
}

impl Link {
    pub fn new(tail: End, head: End, source_line: usize) -> Self {
        Self {
            kind: LinkKind::Plain,
            tail,
            head,
            is_inverted: false,
            tail_mark: Head::None,
            head_mark: Head::None,
            line: Line::Solid,
            middle: None,
            length: 2,
            label: None,
            pointer: None,
            styles: Vec::new(),
            stereotypes: Vec::new(),
            hyperlink: None,
            note: None,
            weight: None,
            presence: Presence::Shown,
            source_line,
        }
    }

    pub fn with_arrow(self, arrow: &Arrow<'_>) -> Self {
        Self {
            tail_mark: arrow.tail,
            head_mark: arrow.head,
            line: arrow.line,
            middle: arrow.middle,
            length: arrow.length,
            styles: arrow.styles.iter().map(ToString::to_string).collect(),
            ..self
        }
    }

    pub fn reversed(self) -> Self {
        Self {
            tail: self.head,
            head: self.tail,
            is_inverted: !self.is_inverted,
            tail_mark: self.head_mark,
            head_mark: self.tail_mark,
            middle: self.middle.map(|middle| match middle {
                Middle::SocketBefore => Middle::SocketAfter,
                Middle::SocketAfter => Middle::SocketBefore,
                other => other,
            }),
            pointer: self.pointer.map(|pointer| match pointer {
                Pointer::ToTail => Pointer::ToHead,
                Pointer::ToHead => Pointer::ToTail,
            }),
            ..self
        }
    }

    /// Whether `word`, for example `hidden`, stands in its brackets.
    pub fn has_style(&self, word: &str) -> bool {
        self.styles
            .iter()
            .any(|style| style.split([',', ';']).any(|part| part.trim() == word))
    }

    /// Whether its ends may stand in any order of ranks.
    pub fn is_free(&self) -> bool {
        self.has_style("norank")
    }

    pub fn is_loop(&self) -> bool {
        self.tail.entity == self.head.entity
    }

    pub fn joins(&self, first: usize, second: usize) -> bool {
        (self.tail.entity, self.head.entity) == (first, second)
            || (self.tail.entity, self.head.entity) == (second, first)
    }
}
