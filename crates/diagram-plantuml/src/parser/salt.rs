//! The braces, bars and widgets of a Salt wireframe. Behaviour follows PlantUML MIT salt.DataSourceImpl
//! and salt.factory.*. Copyright 2009-2024 Arnaud Roques.
use crate::{
    kit::report::Statement,
    salt::syntax::{Bars, Border, Cell, Choice, End, Mark, Side, Widget, trim},
};
use lalrpop_util::ParseError;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Token {
    Table(Border),
    Titled(String),
    Tree(Border),
    Scroll(Bars),
    Compass,
    Side(Side),
    Tabs,
    Menu,
    Pixels(Option<String>),
    Close(End),
    /// A widget without parts.
    Widget(Cell),
    /// Text that is never a widget, such as the name of a tab.
    Raw(Cell<String>),
}

type Spanned = (usize, Token, usize);

/// A wireframe, and the lines whose text has no place in it.
#[derive(Debug)]
pub(crate) struct Wireframe {
    pub root: Widget,
    pub lost: Vec<(usize, String)>,
}

/// The wireframe in `statements`, its panels at most `depth` deep, or the line and what is wrong with it.
pub(crate) fn parse(
    statements: &[Statement<'_>],
    depth: usize,
) -> Result<Wireframe, (usize, String)> {
    let pieces: Vec<Piece> = statements.iter().flat_map(|line| split(line)).collect();
    let last = statements.last().map_or(1, |line| line.line);
    let Lexer { tokens, lost, .. } = Lexer::read(&pieces, depth)?;
    let result = super::generated_salt::WireframeParser::new()
        .parse(tokens.into_iter().map(Ok::<Spanned, String>));
    let root = result.map_err(|error| describe(error, last))?;
    Ok(Wireframe { root, lost })
}

fn describe(error: ParseError<usize, Token, String>, last: usize) -> (usize, String) {
    match error {
        ParseError::UnrecognizedToken {
            token: (line, token, _),
            ..
        }
        | ParseError::ExtraToken {
            token: (line, token, _),
        } => (line, format!("{token:?} is not expected there")),
        ParseError::InvalidToken { location } | ParseError::UnrecognizedEof { location, .. } => {
            (location.max(1), "a wireframe needs a { … } panel".into())
        }
        ParseError::User { error } => (last, error),
    }
}

/// A part of a line between bars and braces.
#[derive(Clone, Debug, PartialEq)]
struct Piece {
    text: String,
    end: End,
    line: usize,
    /// Whether it opens or closes a panel, rather than being text.
    is_brace: bool,
}

/// A character and whether a backslash stood before it.
type Letter = (char, bool);

fn split(statement: &Statement<'_>) -> Vec<Piece> {
    let letters = read_escapes(trim(statement.text));
    let breaks = |letter: &Letter| matches!(letter, ('|' | '}', false));
    let mut pieces = Vec::new();
    let mut rest = letters.as_slice();
    while !rest.is_empty() {
        let length = rest.iter().position(breaks).unwrap_or(rest.len()).max(1);
        let (part, tail) = rest.split_at(length);
        rest = tail;
        if part == [('|', false)] {
            continue;
        }
        let end = if tail.is_empty() {
            End::Row
        } else {
            End::Column
        };
        pieces.extend(
            split_openers(part, end)
                .into_iter()
                .map(|(text, end, opens)| Piece {
                    is_brace: opens || part == [('}', false)],
                    text,
                    end,
                    line: statement.line,
                }),
        );
    }
    pieces
}

fn read_escapes(text: &str) -> Vec<Letter> {
    let mut letters = Vec::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        let escaped = (ch == '\\')
            .then(|| chars.next_if(|next| matches!(next, '|' | '{' | '}')))
            .flatten();
        letters.push(escaped.map_or((ch, false), |next| (next, true)));
    }
    letters
}

/// Cuts `part` before and after each `{` and the mark that belongs to it; says which parts are such marks.
fn split_openers(part: &[Letter], end: End) -> Vec<(String, End, bool)> {
    let mut cuts = vec![0];
    for (index, letter) in part.iter().enumerate() {
        if *letter == ('{', false) {
            cuts.extend([index, index + 1 + measure_mark(&part[index + 1..])]);
        }
    }
    cuts.push(part.len());
    let read = |(index, cut): (usize, &[usize])| {
        let text: String = part[cut[0]..cut[1]].iter().map(|(ch, _)| ch).collect();
        let is_last = cut[1] == part.len();
        let end = if is_last { end } else { End::Column };
        // Every other cut is an opener.
        (trim(&text).to_owned(), end, index % 2 == 1)
    };
    let parts = cuts.windows(2).enumerate().map(read);
    parts.filter(|(text, ..)| !text.is_empty()).collect()
}

fn measure_mark(after: &[Letter]) -> usize {
    match (after.first(), after.get(1)) {
        (Some(('S', _)), Some(('-' | 'I', _))) => 2,
        (Some(('-' | '+' | '^' | '#' | '!' | '*' | '/' | 'S', false)), _) => 1,
        _ => 0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Widgets,
    /// Its rows begin with a label.
    Tree,
    /// Its cells are preceded by the name of a side.
    Compass,
    /// Its cells are plain text.
    Text,
    /// Ends with `>>`.
    Pixels,
}

struct Lexer {
    tokens: Vec<Spanned>,
    open: Vec<Panel>,
    lost: Vec<(usize, String)>,
    /// Whether the next piece begins a row.
    row: bool,
}

impl Lexer {
    fn read(pieces: &[Piece], depth: usize) -> Result<Self, (usize, String)> {
        let mut lexer = Self {
            tokens: Vec::new(),
            open: Vec::new(),
            lost: Vec::new(),
            row: true,
        };
        let mut rest = pieces;
        while let Some(piece) = rest.first() {
            let used = lexer.take(piece, rest.get(1));
            if lexer.open.len() > depth {
                let reason = format!("the nesting depth of panels exceeds {depth}");
                return Err((piece.line, reason));
            }
            rest = &rest[used..];
            if lexer.open.is_empty() && !lexer.tokens.is_empty() {
                break;
            }
        }
        rest.iter().for_each(|piece| lexer.lose(piece));
        let last = pieces.last().map_or(1, |piece| piece.line);
        while lexer.open.pop().is_some() {
            lexer.tokens.push((last, Token::Close(End::Row), last));
        }
        Ok(lexer)
    }

    /// Reads `piece` and says how many pieces that took.
    fn take(&mut self, piece: &Piece, next: Option<&Piece>) -> usize {
        let panel = self.open.last().copied();
        let text = piece.text.as_str();
        let ends_pixels = panel == Some(Panel::Pixels) && text == ">>";
        if ends_pixels || piece.is_brace && text == "}" && panel.is_some() {
            self.open.pop();
            self.push(Token::Close(piece.end), piece);
            return 1;
        }
        match panel {
            Some(Panel::Text | Panel::Pixels) => self.push_raw(piece),
            Some(Panel::Tree) if self.row && !piece.is_brace => self.push_raw(piece),
            _ if piece.is_brace && text != "}" => return self.open(piece, next),
            None => self.lose(piece),
            Some(Panel::Compass) if self.expects_side() => self.push_side(piece),
            Some(_) => self.push_widget(piece),
        }
        1
    }

    fn push(&mut self, token: Token, piece: &Piece) {
        self.row = piece.end == End::Row;
        self.tokens.push((piece.line, token, piece.line));
    }

    fn lose(&mut self, piece: &Piece) {
        self.lost.push((piece.line, piece.text.clone()));
    }

    fn push_raw(&mut self, piece: &Piece) {
        let cell = Cell {
            content: piece.text.clone(),
            end: piece.end,
        };
        self.push(Token::Raw(cell), piece);
    }

    fn push_side(&mut self, piece: &Piece) {
        let side = match piece.text.chars().next() {
            Some('N') => Side::North,
            Some('S') => Side::South,
            Some('E') => Side::East,
            Some('W') => Side::West,
            Some('C') => Side::Center,
            _ => return self.lose(piece),
        };
        self.push(Token::Side(side), piece);
    }

    fn expects_side(&self) -> bool {
        !matches!(self.tokens.last(), Some((_, Token::Side(_), _)))
    }

    fn push_widget(&mut self, piece: &Piece) {
        if let Some(name) = read_pixels_opener(&piece.text) {
            self.open.push(Panel::Pixels);
            let name = Some(name.to_owned()).filter(|name| !name.is_empty());
            return self.push(Token::Pixels(name), piece);
        }
        let cell = Cell {
            content: read_widget(&piece.text),
            end: piece.end,
        };
        self.push(Token::Widget(cell), piece);
    }

    fn open(&mut self, piece: &Piece, next: Option<&Piece>) -> usize {
        let next_text = next.map_or("", |piece| piece.text.as_str());
        let mark = &piece.text[1..];
        let tree = next_text.strip_prefix('T').and_then(Border::read);
        let (token, panel, used) = match (mark, tree) {
            ("", Some(border)) => (Token::Tree(border), Panel::Tree, 2),
            ("*", _) => (Token::Menu, Panel::Text, 1),
            ("/", _) => (Token::Tabs, Panel::Text, 1),
            ("S", _) => (Token::Scroll(Bars::Both), Panel::Widgets, 1),
            ("SI", _) => (Token::Scroll(Bars::Vertical), Panel::Widgets, 1),
            ("S-", _) => (Token::Scroll(Bars::Horizontal), Panel::Widgets, 1),
            ("^", _) if piece.end == End::Column && next_text != "}" => {
                let title = read_enclosed(next_text, "\"", "\"")
                    .unwrap_or(next_text)
                    .to_owned();
                (Token::Titled(title), Panel::Widgets, 2)
            }
            _ if is_side(next_text) => (Token::Compass, Panel::Compass, 1),
            _ => {
                let border = Border::read(mark).unwrap_or(Border::None);
                (Token::Table(border), Panel::Widgets, 1)
            }
        };
        self.open.push(panel);
        self.push(token, piece);
        // What follows an opener on its line begins a row.
        self.row = true;
        used
    }
}

fn is_side(text: &str) -> bool {
    matches!(text, "N=" | "S=" | "E=" | "W=")
}

/// The name in `<<name`, empty in a bare `<<`.
fn read_pixels_opener(text: &str) -> Option<&str> {
    let name = text.strip_prefix("<<")?;
    is_word(name).then_some(name)
}

fn is_word(text: &str) -> bool {
    text.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
}

/// Text between `open` and `close`, which may not be the same character.
fn read_enclosed<'t>(text: &'t str, open: &str, close: &str) -> Option<&'t str> {
    text.strip_prefix(open)?.strip_suffix(close)
}

fn read_widget(text: &str) -> Widget {
    let line = ["-", "=", "~", "."].into_iter().find(|mark| {
        let ends = mark.repeat(2);
        text.starts_with(&ends) && text.ends_with(&ends)
    });
    if let Some(mark) = line {
        return Widget::Line(mark.chars().next().unwrap_or('-'));
    }
    if let Some(label) = read_enclosed(text, "\"", "\"") {
        return Widget::Field(label.to_owned());
    }
    if let Some(choice) = read_choice(text) {
        return choice;
    }
    let is_link = text.starts_with("[[");
    if let Some(label) = read_enclosed(text, "[", "]").filter(|_| !is_link) {
        return Widget::Button(label.to_owned());
    }
    if let Some(list) = read_enclosed(text, "^", "^") {
        let (label, choices) = list.split_once('^').unwrap_or((list, ""));
        let choices = choices.split('^').filter(|choice| !choice.is_empty());
        return Widget::Droplist(label.to_owned(), choices.map(str::to_owned).collect());
    }
    let reference = read_enclosed(text, "<<", ">>");
    if let Some(name) = reference.filter(|name| !name.is_empty() && is_word(name)) {
        return Widget::Reference(name.to_owned());
    }
    Widget::Text(text.to_owned())
}

fn read_choice(text: &str) -> Option<Widget> {
    let marks = [
        ("[X]", Choice::Checkbox, Mark::On),
        ("[]", Choice::Checkbox, Mark::Off),
        ("[ ]", Choice::Checkbox, Mark::Off),
        ("(X)", Choice::Radio, Mark::On),
        ("()", Choice::Radio, Mark::Off),
        ("( )", Choice::Radio, Mark::Off),
    ];
    marks.into_iter().find_map(|(mark, choice, state)| {
        let label = trim(text.strip_prefix(mark)?);
        Some(Widget::Choice(choice, state, label.to_owned()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::salt::syntax::{Menu, Table};

    fn read(source: &str) -> Widget {
        let statements: Vec<_> = source
            .lines()
            .enumerate()
            .map(|(index, text)| Statement {
                text,
                line: index + 1,
            })
            .collect();
        parse(&statements, 9).unwrap().root
    }

    fn table(widget: &Widget) -> &Table {
        match widget {
            Widget::Table(table) | Widget::Scrolled(_, table) => table,
            other => panic!("{other:?} is no table"),
        }
    }

    #[test]
    fn should_place_cells_by_what_ends_them() {
        // given
        let source = "{+\n{ A } | B | *\n{ C }\nD | \nE\n}";
        // when
        let widget = read(source);
        // then
        let places: Vec<_> = table(&widget)
            .cells
            .iter()
            .map(|cell| (cell.row, cell.first_column, cell.last_column))
            .collect();
        assert_eq!(
            places,
            [(0, 0, 0), (0, 1, 2), (1, 0, 0), (2, 0, 0), (2, 1, 1)]
        );
    }

    #[test]
    fn should_tell_every_widget_apart() {
        let text = |text: &str| text.to_owned();
        for (source, expected) in [
            ("[OK]", Widget::Button(text("OK"))),
            ("[[http://x]]", Widget::Text(text("[[http://x]]"))),
            ("\"in  \"", Widget::Field(text("in  "))),
            (
                "[X] a",
                Widget::Choice(Choice::Checkbox, Mark::On, text("a")),
            ),
            (
                "[] a",
                Widget::Choice(Choice::Checkbox, Mark::Off, text("a")),
            ),
            ("(X)", Widget::Choice(Choice::Radio, Mark::On, text(""))),
            (
                "^a^b^^c^",
                Widget::Droplist(text("a"), vec![text("b"), text("c")]),
            ),
            ("^a^", Widget::Droplist(text("a"), vec![])),
            ("..", Widget::Line('.')),
            ("=====", Widget::Line('=')),
            ("<<cross>>", Widget::Reference(text("cross"))),
            ("a \\| \\{b\\}", Widget::Text(text("a | {b}"))),
            ("^", Widget::Text(text("^"))),
        ] {
            // when
            let widget = read(&format!("{{\n{source}\n}}"));
            // then
            assert_eq!(table(&widget).cells[0].widget, expected, "{source}");
        }
    }

    #[test]
    fn should_read_panels_with_their_own_rules() {
        // given
        let source = "{\n{* File | Edit\nFile | New | - | Open }\n{/ <b>One | Two }\n{T#\n+A | [b]\n++C\n}\n{S-\nx\n}\n{^\"Box\"\ny }\n{ N= | [Top] | S= | low }\n<<dot\nX.\n>>\n}";
        // when
        let widget = read(source);
        // then
        let cells = &table(&widget).cells;
        let Widget::Menu(Menu { entries, lists }) = &cells[0].widget else {
            panic!("{cells:?}")
        };
        assert_eq!((entries.len(), lists[0].1.len()), (2, 3));
        assert!(matches!(&cells[1].widget, Widget::Tabs(tabs) if tabs.len() == 2));
        let Widget::Tree(Border::All, branches) = &cells[2].widget else {
            panic!("{cells:?}")
        };
        assert_eq!(
            (
                branches[0].level,
                branches[0].cells.len(),
                branches[1].level
            ),
            (1, 1, 2)
        );
        assert!(matches!(
            cells[3].widget,
            Widget::Scrolled(Bars::Horizontal, _)
        ));
        assert_eq!(table(&cells[4].widget).title.as_deref(), Some("Box"));
        assert!(matches!(&cells[5].widget, Widget::Compass(sides) if sides.len() == 2));
        assert!(
            matches!(&cells[6].widget, Widget::Pixels(Some(name), rows) if name == "dot" && rows.len() == 1)
        );
    }

    #[test]
    fn should_tell_what_stands_outside_the_wireframe() {
        // given
        let line = |line, text| Statement { text, line };
        let lines = [line(1, "before"), line(2, "{ a }"), line(3, "[after]")];
        // when
        let wireframe = parse(&lines, 9).unwrap();
        // then
        assert_eq!(
            wireframe.lost,
            [(1, "before".to_owned()), (3, "[after]".to_owned())]
        );
    }

    #[test]
    fn should_close_open_panels_and_refuse_text_without_any() {
        // given
        let line = |text| Statement { text, line: 3 };
        // when
        let open = parse(&[line("{ {+ a")], 9);
        let none = parse(&[line("just words")], 9);
        let bottomless = parse(&[line("{ { { {")], 3);
        // then
        assert!(open.is_ok());
        assert!(none.unwrap_err().1.contains("panel"));
        assert_eq!(bottomless.unwrap_err().0, 3);
    }
}
