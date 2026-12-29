//! What a rule or an expression is made of. Follows PlantUML MIT ebnf.ETile and its kinds.
//! Copyright 2009-2024 Arnaud Roques.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Frame {
    /// Rounded and filled.
    Name,
    /// The characters themselves.
    Literal,
    /// `? … ?`
    Special,
}

/// Comments that stand beside a tile.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Notes {
    pub above: Option<String>,
    pub below: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tile {
    Empty,
    Box(Frame, String, Notes),
    /// One of these characters.
    Group(Vec<String>),
    /// Any but these characters.
    AllBut(Vec<String>),
    Sequence(Vec<Tile>),
    Choice(Vec<Tile>),
    Optional(Box<Tile>, Notes),
    /// Once or more; the text says how often.
    Repeat(Box<Tile>, Option<String>),
    Not(Box<Tile>),
    Named(String, Box<Tile>),
    /// Looks ahead or behind.
    Look(String, Box<Tile>),
}

/// How often a tile comes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Count {
    AtMostOnce,
    Any,
    AtLeastOnce,
    /// As often as the text says, or not at all.
    MaybeTimes(String),
    Times(String),
}

impl Tile {
    pub fn named(frame: Frame, text: &str) -> Self {
        // A box without a text would look like a mistake.
        let text = if text.is_empty() { " " } else { text };
        Self::Box(frame, text.to_owned(), Notes::default())
    }

    pub fn follow(tiles: Vec<Self>) -> Self {
        Self::join(tiles, Joint::Row)
    }

    pub fn choose(tiles: Vec<Self>) -> Self {
        Self::join(tiles, Joint::Group)
    }

    /// Like [`Self::follow`], but neighbouring characters become one text.
    pub fn spell(tiles: Vec<Self>) -> Self {
        let mut joined: Vec<Self> = Vec::with_capacity(tiles.len());
        for tile in tiles {
            match (joined.last_mut(), tile) {
                (Some(Self::Box(Frame::Literal, text, _)), Self::Box(Frame::Literal, more, _)) => {
                    text.push_str(&more);
                }
                (_, tile) => joined.push(tile),
            }
        }
        if let [.., Self::Box(Frame::Literal, text, _), Self::Sequence(row)] = joined.as_mut_slice()
            && let Some(Self::Box(Frame::Literal, first, _)) = row.first_mut()
        {
            first.insert_str(0, text);
            joined.remove(joined.len() - 2);
        }
        Self::join(joined, Joint::Spelling)
    }

    /// Joins `tiles` from the last to the first as PlantUML does: a row or group takes in what comes before it, and
    /// stays a tile of its own in what comes after it.
    fn join(mut tiles: Vec<Self>, joint: Joint) -> Self {
        let Some(last) = tiles.pop() else {
            return Self::Empty;
        };
        let Some(next) = tiles.pop() else {
            return last;
        };
        let rest = match (joint, next, last) {
            (Joint::Row | Joint::Spelling, next, Self::Sequence(row)) => prepend(next, row),
            (Joint::Row, Self::Sequence(row), last) => row.into_iter().chain([last]).collect(),
            (Joint::Group, next, Self::Choice(group)) => prepend(next, group),
            // What follows a group goes above it.
            (Joint::Group, Self::Choice(group), last) => prepend(last, group),
            (_, next, last) => vec![next, last],
        };
        tiles.extend(rest);
        match joint {
            Joint::Group => Self::Choice(tiles),
            Joint::Row | Joint::Spelling => Self::Sequence(tiles),
        }
    }

    pub fn repeat(self, count: Count) -> Self {
        let inside = Box::new(self);
        let optional = |tile: Self| Self::Optional(Box::new(tile), Notes::default());
        match count {
            Count::AtMostOnce => Self::Optional(inside, Notes::default()),
            Count::Any => optional(Self::Repeat(inside, None)),
            Count::AtLeastOnce => Self::Repeat(inside, None),
            Count::MaybeTimes(text) => optional(Self::Repeat(inside, Some(text))),
            Count::Times(text) => Self::Repeat(inside, Some(text)),
        }
    }

    /// Puts comments beside a box or an optional part; others have no place for them.
    pub fn annotate(self, notes: Notes) -> Self {
        match self {
            Self::Box(frame, text, _) => Self::Box(frame, text, notes),
            Self::Optional(tile, _) => Self::Optional(tile, notes),
            tile => tile,
        }
    }
}

/// How tiles become one.
#[derive(Clone, Copy)]
enum Joint {
    /// One after the other.
    Row,
    /// One after the other in a regular expression, where a row stays a tile of its own.
    Spelling,
    /// Below each other.
    Group,
}

fn prepend(tile: Tile, tiles: Vec<Tile>) -> Vec<Tile> {
    [tile].into_iter().chain(tiles).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> Tile {
        Tile::named(Frame::Name, text)
    }

    fn letter(text: &str) -> Tile {
        Tile::named(Frame::Literal, text)
    }

    #[test]
    fn should_put_what_follows_a_group_above_it() {
        // given
        let group = || Tile::choose(vec![name("a"), name("b")]);
        // when
        let before = Tile::choose(vec![group(), name("c")]);
        let after = Tile::choose(vec![name("c"), group()]);
        let between = Tile::choose(vec![group(), name("c"), name("d")]);
        // then
        assert_eq!(before, Tile::Choice(vec![name("c"), name("a"), name("b")]));
        assert_eq!(after, before);
        assert_eq!(between, Tile::Choice(vec![group(), name("c"), name("d")]));
    }

    #[test]
    fn should_keep_a_row_before_other_tiles_whole() {
        // given
        let row = || Tile::follow(vec![name("a"), name("b")]);
        // when
        let last = Tile::follow(vec![row(), name("c")]);
        let first = Tile::follow(vec![row(), name("c"), name("d")]);
        // then
        assert_eq!(last, Tile::Sequence(vec![name("a"), name("b"), name("c")]));
        assert_eq!(first, Tile::Sequence(vec![row(), name("c"), name("d")]));
    }

    #[test]
    fn should_join_neighbouring_characters() {
        // given
        let row = Tile::Sequence(vec![letter("c"), name("d")]);
        // when
        let spelled = Tile::spell(vec![name("x"), letter("a"), letter("b"), row]);
        // then
        assert_eq!(
            spelled,
            Tile::Sequence(vec![name("x"), letter("abc"), name("d")])
        );
        assert_eq!(Tile::spell(vec![letter("a"), letter("b")]), letter("ab"));
    }
}
