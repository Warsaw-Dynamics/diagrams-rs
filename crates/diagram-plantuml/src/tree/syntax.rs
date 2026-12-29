//! The lines of a mind map or a work breakdown structure.
//! Based on PlantUML MIT CommandMindMapPlus and others. Copyright 2009-2024 Arnaud Roques.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    Mindmap,
    Wbs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
}

/// Where the branches of a mind map grow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Axis {
    #[default]
    Across,
    Down,
}

/// What stands between the marker of a node and its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark<'i> {
    /// `_`: no box around the text.
    Bare,
    Side(Side),
    Color(&'i str),
    Code(&'i str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Box,
    Bare,
    /// Neither box nor text, only the lines to its children.
    Pseudo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Node<'i> {
    /// Its `*`, `#`, `+` or `-` with the spaces before them, or `0`.
    pub marker: &'i str,
    pub label: String,
    pub shape: Shape,
    pub side: Option<Side>,
    pub color: Option<&'i str>,
    pub code: Option<&'i str>,
    pub stereotypes: Vec<&'i str>,
    /// What PlantUML writes above a work breakdown structure with marks in an old order.
    pub warning: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Link<'i> {
    pub from: &'i str,
    pub to: &'i str,
    pub color: Option<&'i str>,
    pub stereotypes: Vec<&'i str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Line<'i> {
    Node(Node<'i>),
    Link(Link<'i>),
    /// `left to right direction`
    Grow(Axis),
    /// `left side`: where the nodes that follow go.
    Turn(Side),
}

impl<'i> Node<'i> {
    pub fn new(marker: &'i str, marks: &[Mark<'i>], label: Option<String>) -> Self {
        let is_bare = marks.contains(&Mark::Bare);
        let find = |read: fn(&Mark<'i>) -> Option<&'i str>| marks.iter().rev().find_map(read);
        Self {
            marker,
            shape: match (is_bare, &label) {
                (false, _) => Shape::Box,
                (true, Some(_)) => Shape::Bare,
                (true, None) => Shape::Pseudo,
            },
            label: label.unwrap_or_default(),
            side: marks.iter().rev().find_map(|mark| match mark {
                Mark::Side(side) => Some(*side),
                _ => None,
            }),
            color: find(|mark| match mark {
                Mark::Color(color) => Some(*color),
                _ => None,
            }),
            code: find(|mark| match mark {
                Mark::Code(code) => Some(*code),
                _ => None,
            }),
            stereotypes: Vec::new(),
            warning: warn_of_order(marker, marks),
        }
    }
}

/// Colors and names in front of `_`, `<` or `>` are the old order.
fn warn_of_order(marker: &str, marks: &[Mark<'_>]) -> Option<String> {
    let is_late = |mark: &Mark<'_>| matches!(mark, Mark::Color(_) | Mark::Code(_));
    let is_old = marks
        .windows(2)
        .any(|pair| is_late(&pair[0]) && !is_late(&pair[1]));
    is_old.then(|| {
        let mut marks = marks.to_vec();
        marks.sort_by_key(|mark| match mark {
            Mark::Bare => 0,
            Mark::Side(_) => 1,
            Mark::Color(_) => 2,
            Mark::Code(_) => 3,
        });
        let marks: String = marks.iter().map(Mark::to_string).collect();
        let start = marker.trim();
        format!("Shape (_) and direction (< >) must come before color and id: start the line with '{start}{marks}'")
    })
}

impl std::fmt::Display for Mark<'_> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bare => out.write_str("_"),
            Self::Side(Side::Left) => out.write_str("<"),
            Self::Side(Side::Right) => out.write_str(">"),
            Self::Color(color) => write!(out, "[{color}]"),
            Self::Code(code) => write!(out, "({code})"),
        }
    }
}

/// The meaning of the words before `direction` or `side`; `None` when they name no side.
pub(crate) fn read_direction(words: &[&str]) -> Option<Line<'static>> {
    match words {
        ["left", "to", "right"] => return Some(Line::Grow(Axis::Across)),
        ["top", "to", "bottom"] => return Some(Line::Grow(Axis::Down)),
        _ => {}
    }
    words.iter().rev().find_map(|word| match *word {
        "left" | "top" => Some(Line::Turn(Side::Left)),
        "right" | "bottom" => Some(Line::Turn(Side::Right)),
        _ => None,
    })
}
