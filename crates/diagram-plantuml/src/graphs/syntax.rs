//! What one statement of a class, object, component, deployment, use case or state diagram says.

/// The word that starts a declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Keyword {
    Class,
    Abstract,
    Static,
    Interface,
    Enum,
    Annotation,
    Entity,
    Protocol,
    Struct,
    Exception,
    Metaclass,
    Stereotype,
    Dataclass,
    Record,
    Object,
    Map,
    Json,
    Diamond,
    State,
    Frame,
    Package,
    Namespace,
    Together,
    Circle,
    Actor,
    BusinessActor,
    Usecase,
    BusinessUsecase,
    Person,
    Artifact,
    Folder,
    Card,
    File,
    Rectangle,
    Hexagon,
    Label,
    Node,
    Cloud,
    Action,
    Process,
    Database,
    Queue,
    Stack,
    Storage,
    Agent,
    Component,
    Boundary,
    Control,
    Collections,
    Port,
    PortIn,
    PortOut,
    Archimate,
    Requirement,
    Domain,
}

impl Keyword {
    pub fn find(word: &str) -> Option<Self> {
        KEYWORDS
            .iter()
            .find(|(name, _)| *name == word)
            .map(|(_, keyword)| *keyword)
    }

    /// Drawn as a box with a header and members.
    pub fn is_class(self) -> bool {
        use Keyword::*;
        matches!(
            self,
            Class
                | Abstract
                | Static
                | Interface
                | Enum
                | Annotation
                | Entity
                | Protocol
                | Struct
                | Exception
                | Metaclass
                | Stereotype
                | Dataclass
                | Record
        )
    }

    /// The braces after it hold text, not other elements.
    pub fn has_members(self) -> bool {
        self.is_class() || matches!(self, Self::Object | Self::Map | Self::Json)
    }
}

const KEYWORDS: [(&str, Keyword); 55] = [
    ("class", Keyword::Class),
    ("abstract", Keyword::Abstract),
    ("static", Keyword::Static),
    ("interface", Keyword::Interface),
    ("enum", Keyword::Enum),
    ("annotation", Keyword::Annotation),
    ("entity", Keyword::Entity),
    ("protocol", Keyword::Protocol),
    ("struct", Keyword::Struct),
    ("exception", Keyword::Exception),
    ("metaclass", Keyword::Metaclass),
    ("stereotype", Keyword::Stereotype),
    ("dataclass", Keyword::Dataclass),
    ("record", Keyword::Record),
    ("object", Keyword::Object),
    ("map", Keyword::Map),
    ("json", Keyword::Json),
    ("diamond", Keyword::Diamond),
    ("state", Keyword::State),
    ("frame", Keyword::Frame),
    ("package", Keyword::Package),
    ("namespace", Keyword::Namespace),
    ("together", Keyword::Together),
    ("circle", Keyword::Circle),
    ("actor/", Keyword::BusinessActor),
    ("actor", Keyword::Actor),
    ("usecase/", Keyword::BusinessUsecase),
    ("usecase", Keyword::Usecase),
    ("person", Keyword::Person),
    ("artifact", Keyword::Artifact),
    ("folder", Keyword::Folder),
    ("card", Keyword::Card),
    ("file", Keyword::File),
    ("rectangle", Keyword::Rectangle),
    ("hexagon", Keyword::Hexagon),
    ("label", Keyword::Label),
    ("node", Keyword::Node),
    ("cloud", Keyword::Cloud),
    ("action", Keyword::Action),
    ("process", Keyword::Process),
    ("database", Keyword::Database),
    ("queue", Keyword::Queue),
    ("stack", Keyword::Stack),
    ("storage", Keyword::Storage),
    ("agent", Keyword::Agent),
    ("component", Keyword::Component),
    ("boundary", Keyword::Boundary),
    ("control", Keyword::Control),
    ("collections", Keyword::Collections),
    ("port", Keyword::Port),
    ("portin", Keyword::PortIn),
    ("portout", Keyword::PortOut),
    ("archimate", Keyword::Archimate),
    ("requirement", Keyword::Requirement),
    ("domain", Keyword::Domain),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Flow {
    #[default]
    Down,
    Right,
}

/// How concurrent regions of a state follow each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stacking {
    Below,
    Beside,
}

/// How a name is written, which tells what an element is when no keyword does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Quoting {
    Plain,
    Quoted,
    /// `[component]`
    Component,
    /// `(use case)`
    Usecase,
    BusinessUsecase,
    /// `:actor:`
    Actor,
    BusinessActor,
    /// `() interface`
    Interface,
    /// `==bar==`
    Bar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Name<'s> {
    pub text: &'s str,
    pub quoting: Quoting,
}

/// Points of a state diagram without a name of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pseudo {
    /// `[*]`: a start or an end, by the side of the arrow.
    Circle,
    History,
    DeepHistory,
}

/// What follows a name in a declaration or relation, in any order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Attribute<'s> {
    Stereotype(&'s str),
    Tag(&'s str),
    Link(&'s str),
    /// The part after `#`.
    Color(&'s str),
    /// The part after `##`.
    Outline(&'s str),
    Generic(&'s str),
    Name(Name<'s>),
    /// The other name of the element, after `as`.
    Alias(Name<'s>),
    Extends(Name<'s>),
    Implements(Name<'s>),
    /// Everything after a colon.
    Text(&'s str),
}

/// How a statement goes on in the lines below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ending<'s> {
    None,
    /// `{`
    Open,
    /// `{ }`
    Empty,
    /// Text up to a line that ends in `]`; this is the text on the first line.
    Bracket(&'s str),
    /// Text up to the closing quote.
    Quote(&'s str),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Declaration<'s> {
    pub keyword: Option<Keyword>,
    pub visibility: Option<char>,
    pub attributes: Vec<Attribute<'s>>,
    pub ending: Ending<'s>,
}

impl<'s> Declaration<'s> {
    pub fn names(&self) -> impl Iterator<Item = Name<'s>> + '_ {
        self.attributes
            .iter()
            .filter_map(|attribute| match attribute {
                Attribute::Name(name) => Some(*name),
                _ => None,
            })
    }

    pub fn alias(&self) -> Option<Name<'s>> {
        self.attributes
            .iter()
            .find_map(|attribute| match attribute {
                Attribute::Alias(name) => Some(*name),
                _ => None,
            })
    }

    pub fn text(&self) -> Option<&'s str> {
        self.attributes
            .iter()
            .find_map(|attribute| match attribute {
                Attribute::Text(text) => Some(*text),
                _ => None,
            })
    }
}

/// The end of an arrow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Head {
    #[default]
    None,
    Arrow,
    Triangle,
    Extends,
    Redefines,
    DefinedBy,
    Composition,
    Aggregation,
    NotNavigable,
    Crowfoot,
    CircleCrowfoot,
    CircleLine,
    DoubleLine,
    LineCrowfoot,
    Circle,
    FilledCircle,
    /// `()`: the interface itself.
    Lollipop,
    /// A ball in a socket.
    CircleConnect,
    Socket,
    Square,
    Plus,
    HalfUp,
    HalfDown,
    /// `-->o` of states.
    ArrowCircle,
    /// `x-->` of states.
    CircleCross,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    Solid,
    Dashed,
    Dotted,
    Bold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Turn {
    Left,
    Right,
    Up,
    Down,
}

/// A symbol halfway an arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Middle {
    Circle,
    Socket,
    SocketBefore,
    SocketAfter,
}

/// One piece of an arrow between its heads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shaft<'s> {
    Body(&'s str),
    /// The inside of `[#red,dashed]`.
    Style(&'s str),
    Turn(Turn),
    Middle(Middle),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Arrow<'s> {
    pub tail: Head,
    pub head: Head,
    pub line: Line,
    /// The number of line characters, which says how many ranks the arrow spans.
    pub length: usize,
    pub turn: Option<Turn>,
    pub middle: Option<Middle>,
    pub styles: Vec<&'s str>,
}

impl<'s> Arrow<'s> {
    pub fn new(tail: Head, shaft: &[Shaft<'s>], head: Head) -> Self {
        let bodies: String = shaft
            .iter()
            .filter_map(|piece| match piece {
                Shaft::Body(body) => Some(*body),
                _ => None,
            })
            .collect();
        Self {
            tail,
            head,
            line: read_line(&bodies),
            length: bodies.chars().count(),
            turn: shaft.iter().find_map(|piece| match piece {
                Shaft::Turn(turn) => Some(*turn),
                _ => None,
            }),
            middle: shaft.iter().find_map(|piece| match piece {
                Shaft::Middle(middle) => Some(*middle),
                _ => None,
            }),
            styles: shaft
                .iter()
                .filter_map(|piece| match piece {
                    Shaft::Style(style) => Some(*style),
                    _ => None,
                })
                .collect(),
        }
    }
}

fn read_line(body: &str) -> Line {
    if body.contains('.') {
        return Line::Dashed;
    }
    if body.contains('~') {
        return Line::Dotted;
    }
    if body.contains('=') {
        return Line::Bold;
    }
    Line::Solid
}

/// Something beside an arrow: its end, or a text near that end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Point<'s> {
    Name(Name<'s>),
    Pseudo(Pseudo),
    /// A history point of the named state.
    Inner(&'s str, Pseudo),
    /// `/role`
    Role(&'s str),
    Stereotype(&'s str),
    Keyword(Keyword),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Relation<'s> {
    pub weight: Option<&'s str>,
    pub before: Vec<Point<'s>>,
    pub arrow: Arrow<'s>,
    pub after: Vec<Point<'s>>,
    pub attributes: Vec<Attribute<'s>>,
}

/// What a note belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Subject<'s> {
    /// The element declared last.
    Last(Side),
    Of(Side, Name<'s>),
    /// The link declared last.
    Link(Side),
    /// A floating note with a name.
    Named(Name<'s>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Note<'s> {
    pub subject: Subject<'s>,
    /// The quoted text of `note "text" as N`.
    pub quoted: Option<&'s str>,
    pub attributes: Vec<Attribute<'s>>,
    pub ending: Ending<'s>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verb {
    Hide,
    Show,
    Remove,
    Restore,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Statement<'s> {
    Declaration(Declaration<'s>),
    Close,
    Relation(Relation<'s>),
    /// `Name : text`
    Member(Name<'s>, &'s str),
    /// `Name <<stereotype>>`
    Restyle(Name<'s>, Vec<Attribute<'s>>),
    Note(Note<'s>),
    Region(Stacking),
    Flow(Flow),
    Visibility(Verb, Vec<&'s str>),
    /// `set separator x`
    Separator(&'s str),
    /// `url of X is [[address]]`
    Link(Name<'s>, &'s str),
    /// Accepted, and without a meaning here.
    Nothing,
}
