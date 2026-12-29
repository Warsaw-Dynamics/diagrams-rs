//! What an activity diagram says, nested as its blocks are.
//! Based on PlantUML MIT AbstractInstruction and others. Copyright 2009-2024 Arnaud Roques.
use crate::{scene::Brush, style::Color};

#[derive(Clone, Debug, Default)]
pub(crate) struct Activity {
    pub root: Block,
    /// Empty when the diagram has no swimlanes. Everything refers to them by place.
    pub lanes: Vec<Lane>,
    /// What to write instead of outdated statements.
    pub warnings: Vec<String>,
}

impl Activity {
    /// Whether a step is written as `:text;`, which no other kind of diagram has.
    pub fn has_actions(&self) -> bool {
        self.root
            .steps
            .iter()
            .any(|step| matches!(step.what, What::Action { .. }))
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Lane {
    pub name: String,
    pub label: String,
    pub color: Option<Brush>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Block {
    pub steps: Vec<Step>,
    /// The arrow that leaves the block.
    pub out: Option<Link>,
    /// Where an empty block is.
    pub lane: Option<usize>,
    /// Notes that stand before the first step.
    pub notes: Vec<Note>,
}

impl Block {
    pub fn has_break(&self) -> bool {
        self.steps.iter().any(|step| match &step.what {
            What::Break => true,
            What::If(condition) => condition.list_arms().any(|arm| arm.block.has_break()),
            What::Switch(switch) => switch.cases.iter().any(|arm| arm.block.has_break()),
            What::Parallel(parallel) => parallel.branches.iter().any(Self::has_break),
            What::Group(group) => group.block.has_break(),
            What::While(repeated) => repeated.block.has_break(),
            What::Repeat(repeated) => repeated.block.has_break(),
            _ => false,
        })
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub what: What,
    /// The arrow towards the step.
    pub link: Link,
    pub lane: Option<usize>,
    pub notes: Vec<Note>,
    pub looks: Looks,
    pub fate: Fate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fate {
    Flows,
    /// Nothing follows, after `kill` or `detach`.
    Detached,
}

#[derive(Clone, Debug)]
pub(crate) enum What {
    Action { shape: Outline, text: String },
    Start,
    Stop,
    End,
    Spot(String),
    Break,
    Label(String),
    Goto(String),
    If(Box<If>),
    Switch(Box<Switch>),
    While(Box<While>),
    Repeat(Box<Repeat>),
    Parallel(Parallel),
    Group(Group),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct If {
    pub arms: Vec<Arm>,
    /// The `else`, which has no test.
    pub last: Arm,
    /// The arrow that is written right after the condition.
    pub exit: Link,
}

impl If {
    pub fn list_arms(&self) -> impl Iterator<Item = &Arm> {
        self.arms.iter().chain([&self.last])
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Switch {
    pub test: Option<String>,
    pub cases: Vec<Arm>,
    /// For the diamond where the cases meet.
    pub end_looks: Looks,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Arm {
    pub test: Option<String>,
    pub fill: Option<Brush>,
    /// On the arrow into the block.
    pub guard: Link,
    /// On the arrow from the test before.
    pub incoming: Link,
    /// On the arrow out of the block.
    pub out: Link,
    /// The arrow that waits when the next arm starts.
    pub after: Option<Link>,
    pub block: Block,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct While {
    pub test: String,
    pub yes: Option<String>,
    pub out: Link,
    pub block: Block,
    pub backward: Option<Backward>,
    /// The arrows into and out of the way back.
    pub back: [Link; 2],
    /// A `stop` or `end` right after the loop.
    pub finish: Option<Box<Step>>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Repeat {
    pub entry: Option<String>,
    pub entry_shape: Outline,
    pub test: Option<String>,
    pub test_looks: Looks,
    pub yes: Option<String>,
    pub out: Option<String>,
    /// The arrow from the block to the test.
    pub last: Link,
    pub block: Block,
    pub backward: Option<Backward>,
    /// The arrows into and out of the way back.
    pub back: [Link; 2],
    pub lane_out: Option<usize>,
    /// Nothing follows in the whole diagram.
    pub is_final: bool,
}

/// An action on the way back.
#[derive(Clone, Debug, Default)]
pub(crate) struct Backward {
    pub shape: Outline,
    pub text: String,
    pub looks: Looks,
    pub lane: Option<usize>,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug)]
pub(crate) struct Parallel {
    pub kind: ParallelKind,
    pub branches: Vec<Block>,
    pub label: Option<String>,
    pub lane_out: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ParallelKind {
    Fork(Join),
    Split,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Join {
    Bar,
    Diamond,
}

#[derive(Clone, Debug)]
pub(crate) struct Group {
    pub symbol: Symbol,
    pub title: String,
    pub block: Block,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Symbol {
    Partition,
    Package,
    Rectangle,
    Card,
    Group,
}

impl Symbol {
    pub fn name(self) -> &'static str {
        match self {
            Self::Partition => "partition",
            Self::Package => "package",
            Self::Rectangle => "rectangle",
            Self::Card => "card",
            Self::Group => "group",
        }
    }

    pub fn find(name: &str) -> Option<Self> {
        let all = [
            Self::Partition,
            Self::Package,
            Self::Rectangle,
            Self::Card,
            Self::Group,
        ];
        all.into_iter().find(|symbol| symbol.name() == name)
    }
}

/// The outline of an action, from SDL and UML.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Outline {
    #[default]
    Plain,
    Input,
    Output,
    Procedure,
    Load,
    Save,
    Continuous,
    Task,
    Object,
    ObjectSignal,
    Trigger,
    SendSignal,
    AcceptEvent,
    TimeEvent,
}

impl Outline {
    /// The stereotype that asks for it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Plain => "",
            Self::Input => "input",
            Self::Output => "output",
            Self::Procedure => "procedure",
            Self::Load => "load",
            Self::Save => "save",
            Self::Continuous => "continuous",
            Self::Task => "task",
            Self::Object => "object",
            Self::ObjectSignal => "objectSignal",
            Self::Trigger => "trigger",
            Self::SendSignal => "sendSignal",
            Self::AcceptEvent => "acceptEvent",
            Self::TimeEvent => "timeEvent",
        }
    }

    pub fn find(name: &str) -> Option<Self> {
        let name: String = name.chars().filter(|ch| *ch != '-').collect();
        Some(match name.to_ascii_lowercase().as_str() {
            "input" => Self::Input,
            "output" => Self::Output,
            "procedure" => Self::Procedure,
            "load" => Self::Load,
            "save" => Self::Save,
            "continuous" => Self::Continuous,
            "task" => Self::Task,
            "object" => Self::Object,
            "objectsignal" => Self::ObjectSignal,
            "trigger" => Self::Trigger,
            "sendsignal" => Self::SendSignal,
            "acceptevent" => Self::AcceptEvent,
            "timeevent" => Self::TimeEvent,
            _ => return None,
        })
    }
}

/// What a single element sets for itself.
#[derive(Clone, Debug, Default)]
pub(crate) struct Looks {
    pub stereotypes: Vec<String>,
    pub fill: Option<Brush>,
    pub line: Option<Color>,
    pub text: Option<Color>,
    pub link: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
}

#[derive(Clone, Debug)]
pub(crate) struct Note {
    pub text: String,
    pub side: Side,
    pub hold: Hold,
    pub lane: Option<usize>,
    pub looks: Looks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hold {
    /// Points at what it belongs to.
    Attached,
    Floating,
}

/// The look and text of an arrow.
#[derive(Clone, Debug, Default)]
pub(crate) struct Link {
    /// Drawn side by side; empty for an ordinary arrow.
    pub strands: Vec<Strand>,
    pub label: Option<String>,
}

impl Link {
    pub fn is_none(&self) -> bool {
        self.strands.is_empty() && self.label.is_none()
    }

    pub fn of_label(label: Option<String>) -> Self {
        Self {
            strands: Vec::new(),
            label,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Strand {
    pub color: Option<Color>,
    pub stroke: Stroke,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Stroke {
    #[default]
    Normal,
    Bold,
    Dashed,
    Dotted,
    Hidden,
}
