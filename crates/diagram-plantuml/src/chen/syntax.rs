//! What a line of a Chen diagram says.
//! Based on PlantUML MIT ChenEerDiagram and others. Copyright 2009-2024 Arnaud Roques.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Flow {
    Down,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Entity,
    Relationship,
    Attribute,
    /// Between a class and its subclasses.
    Circle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Weight {
    Plain,
    /// Total participation.
    Bold,
}

/// What stands in the middle of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Middle<'i> {
    Nothing,
    Cardinality(&'i str),
    /// The left side holds the right one.
    Superset,
    Subset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tie<'i> {
    pub weight: Weight,
    pub middle: Middle<'i>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Name<'i> {
    pub code: &'i str,
    pub display: Option<&'i str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Declaration<'i> {
    pub kind: Kind,
    pub name: Name<'i>,
    /// With `<<` and `>>`.
    pub stereotypes: Option<&'i str>,
    pub color: Option<&'i str>,
}

/// A line between two names, or from one name to several through a circle with a letter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Relation<'i> {
    pub from: &'i str,
    pub tie: Tie<'i>,
    pub to: Target<'i>,
    pub color: Option<&'i str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target<'i> {
    One(&'i str),
    Several(&'i str, Vec<&'i str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Statement<'i> {
    Flow(Flow),
    /// Attributes of the declared element follow.
    Open(Declaration<'i>),
    Attribute(Declaration<'i>),
    Relation(Relation<'i>),
    Close,
}
