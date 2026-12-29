//! The words of one statement, as the grammar `graph.lalrpop` reads them.
use super::syntax::{Flow, Head, Keyword, Middle, Pseudo, Side, Stacking, Turn, Verb};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Token<'s> {
    Keyword(Keyword),
    Visibility(char),
    As,
    Extends,
    Implements,
    Note,
    Side(Side),
    Of,
    /// `on link`, `of link`
    OnLink,
    Word(&'s str),
    Quoted(&'s str),
    /// `[name]`
    Bracketed(&'s str),
    /// `(name)`
    Round(&'s str),
    RoundSlash(&'s str),
    /// `:name:`
    Colons(&'s str),
    ColonsSlash(&'s str),
    /// `()`
    Ring,
    /// `==name==`
    Bar(&'s str),
    Pseudo(Pseudo),
    /// The state before `[H]`.
    Owner(&'s str),
    Role(&'s str),
    Stereotype(&'s str),
    /// A stereotype of the element before the arrow.
    PointStereotype(&'s str),
    Tag(&'s str),
    Link(&'s str),
    Color(&'s str),
    Outline(&'s str),
    Generic(&'s str),
    Text(&'s str),
    Weight(&'s str),
    Tail(Head),
    Body(&'s str),
    Style(&'s str),
    Turn(Turn),
    Middle(Middle),
    Head(Head),
    OpenBrace,
    CloseBrace,
    OpenBracket(&'s str),
    OpenQuote(&'s str),
    Region(Stacking),
    Flow(Flow),
    Verb(Verb),
    /// A word of a command that is read elsewhere.
    RestWord(&'s str),
    SetSeparator,
    UrlOf,
    Ignored,
}

pub(crate) type Spanned<'s> = (usize, Token<'s>, usize);
