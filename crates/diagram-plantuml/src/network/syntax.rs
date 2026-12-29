//! The statements of a network diagram.
//! Based on PlantUML MIT CommandNwDiagInit and others. Copyright 2009-2024 Arnaud Roques.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Address,
    Color,
    Description,
    Shape,
    Width,
    /// Read, but without a meaning here.
    Other,
}

pub(crate) type Attribute<'i> = (Key, &'i str);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Statement<'i> {
    /// `nwdiag {`
    Diagram,
    Network(Option<&'i str>),
    Group(Option<&'i str>),
    Close,
    /// About the open network or group.
    Property(Attribute<'i>),
    Server(&'i str, Vec<Attribute<'i>>),
    /// Servers that are linked without a network between them.
    Peers(Vec<&'i str>),
}
