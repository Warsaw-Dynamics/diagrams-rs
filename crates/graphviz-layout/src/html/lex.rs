/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/htmllex.c.

use super::expat::{Attributes, XmlEncoding, XmlHandler, XmlParser};
use super::{
    BALIGN_LEFT, BALIGN_RIGHT, BORDER_BOTTOM, BORDER_LEFT, BORDER_MASK, BORDER_RIGHT, BORDER_SET,
    BORDER_TOP, FIXED_FLAG, HALIGN_LEFT, HALIGN_RIGHT, HALIGN_TEXT, HtmlCell, HtmlData, HtmlImage,
    HtmlTable, PAD_SET, SPACE_SET, UNSET_ALIGN, VALIGN_BOTTOM, VALIGN_TOP,
};
use crate::label::charset::scan_entity;
use crate::model::AgStr;
use crate::shapes::utils::strtol;
use crate::text::{HTML_BF, HTML_IF, HTML_OL, HTML_S, HTML_SUB, HTML_SUP, HTML_UL, TextFont};

/// The elements that set a font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FontElement {
    Font,
    Italic,
    Bold,
    Underline,
    Overline,
    Sup,
    Sub,
    Strike,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Token {
    Html,
    EndHtml,
    Table(Box<HtmlTable>),
    EndTable,
    Row,
    EndRow,
    Cell(Box<HtmlCell>),
    EndCell,
    Font(FontElement, TextFont),
    EndFont(FontElement),
    /// <BR>, with the alignment of the line it ends.
    Br(u8),
    EndBr,
    /// <BR/>
    EmptyBr(u8),
    Hr,
    EndHr,
    EmptyHr,
    Vr,
    EndVr,
    EmptyVr,
    Img(HtmlImage),
    EndImg,
    EmptyImg(HtmlImage),
    String,
    Error,
    Eof,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Start,
    Text,
    End,
}

/// "htmllexstate_t"
pub(super) struct Lexer<'a> {
    parser: XmlParser,
    rest: &'a [u8],
    mode: Mode,
    state: LexState,
}

/// What the callbacks of the XML parser change.
struct LexState {
    /// Only the last token of a piece counts.
    tok: Option<Token>,
    /// The text of the "Token::String" tokens so far.
    str: Vec<u8>,
    warn: bool,
    error: bool,
    /// Whether text counts here, as in <TD>.
    in_cell: bool,
}

impl<'a> Lexer<'a> {
    pub(super) fn new(src: &'a [u8], encoding: XmlEncoding) -> Self {
        Self {
            parser: XmlParser::new(encoding),
            rest: src,
            mode: Mode::Start,
            state: LexState {
                tok: None,
                str: Vec::new(),
                warn: false,
                error: false,
                in_cell: true,
            },
        }
    }

    pub(super) fn has_error(&self) -> bool {
        self.state.error
    }

    pub(super) fn has_warning(&self) -> bool {
        self.state.warn
    }

    /// Takes the text collected so far.
    pub(super) fn take_string(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.state.str)
    }

    /// "htmllex"
    pub(super) fn next_token(&mut self) -> Token {
        self.state.tok = None;
        loop {
            if self.mode == Mode::End {
                return Token::Eof;
            }
            let piece = self.next_piece();
            let result = self.parser.parse(&piece, &mut self.state);
            if result.is_err() && !self.state.error {
                self.state.error = true;
                self.state.tok = Some(Token::Error);
            }
            if let Some(tok) = self.state.tok.take() {
                return tok;
            }
        }
    }

    fn next_piece(&mut self) -> Vec<u8> {
        if self.mode == Mode::Start {
            self.mode = Mode::Text;
            return b"<HTML>".to_vec();
        }
        if self.rest.is_empty() {
            self.mode = Mode::End;
            return b"</HTML>".to_vec();
        }
        let (piece, length) = self.find_next();
        self.rest = &self.rest[length..];
        piece
    }

    /// The next XML unit, with entities as numbers, and its length: "<...>", a comment or the text up to the next "<".
    fn find_next(&mut self) -> (Vec<u8>, usize) {
        let s = self.rest;
        if s[0] == b'<' {
            let end = if s[1..].starts_with(b"!--") {
                self.eat_comment(4)
            } else {
                s.iter().position(|&c| c == b'>').unwrap_or(s.len())
            };
            if end == s.len() {
                self.state.warn = true;
            }
            let length = (end + 1).min(s.len());
            return (s[..length].to_vec(), length);
        }
        let mut xb = Vec::new();
        let mut at = 0;
        while at < s.len() && s[at] != b'<' {
            if s[at] == b'&' && s.get(at + 1) != Some(&b'#') {
                at += 1 + scan_entity(&s[at + 1..], &mut xb);
            } else {
                xb.push(s[at]);
                at += 1;
            }
        }
        protect_rsqb(&mut xb);
        (xb, at)
    }

    /// Position of the ">" that closes the comment whose text starts at "first"; "<" and ">" are matched within it.
    fn eat_comment(&mut self, first: usize) -> usize {
        let s = self.rest;
        let mut depth = 1;
        for (at, &c) in s.iter().enumerate().skip(first) {
            match c {
                b'<' => depth += 1,
                b'>' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                self.state.warn |= !s[first..at].ends_with(b"--");
                return at;
            }
        }
        s.len()
    }
}

/// Keeps expat from waiting for the rest of a "]]>" when the text ends with "]".
fn protect_rsqb(xb: &mut Vec<u8>) {
    if xb.last() == Some(&b']') {
        xb.pop();
        xb.extend_from_slice(b"&#93;");
    }
}

impl XmlHandler for LexState {
    fn start_element(&mut self, name: &str, atts: Attributes) {
        let font = |element, flags| Token::Font(element, mk_font(flags));
        let tok = match name.to_ascii_uppercase().as_str() {
            "TABLE" => {
                self.in_cell = false;
                Token::Table(Box::new(self.mk_tbl(&atts)))
            }
            "TR" | "TH" => {
                self.in_cell = false;
                Token::Row
            }
            "TD" => {
                self.in_cell = true;
                Token::Cell(Box::new(self.mk_cell(&atts)))
            }
            "FONT" => Token::Font(FontElement::Font, self.mk_font_with(&atts)),
            "B" => font(FontElement::Bold, HTML_BF),
            "S" => font(FontElement::Strike, HTML_S),
            "U" => font(FontElement::Underline, HTML_UL),
            "O" => font(FontElement::Overline, HTML_OL),
            "I" => font(FontElement::Italic, HTML_IF),
            "SUP" => font(FontElement::Sup, HTML_SUP),
            "SUB" => font(FontElement::Sub, HTML_SUB),
            "BR" => Token::Br(self.mk_br(&atts)),
            "HR" => Token::Hr,
            "VR" => Token::Vr,
            "IMG" => Token::Img(self.mk_img(&atts)),
            "HTML" => Token::Html,
            _ => self.lex_error(),
        };
        self.tok = Some(tok);
    }

    fn end_element(&mut self, name: &str) {
        let tok = match (name.to_ascii_uppercase().as_str(), self.tok.take()) {
            ("TABLE", _) => {
                self.in_cell = true;
                Token::EndTable
            }
            ("TR" | "TH", _) => Token::EndRow,
            ("TD", _) => {
                self.in_cell = false;
                Token::EndCell
            }
            ("HTML", _) => Token::EndHtml,
            ("FONT", _) => Token::EndFont(FontElement::Font),
            ("B", _) => Token::EndFont(FontElement::Bold),
            ("U", _) => Token::EndFont(FontElement::Underline),
            ("O", _) => Token::EndFont(FontElement::Overline),
            ("I", _) => Token::EndFont(FontElement::Italic),
            ("SUP", _) => Token::EndFont(FontElement::Sup),
            ("SUB", _) => Token::EndFont(FontElement::Sub),
            ("S", _) => Token::EndFont(FontElement::Strike),
            ("BR", Some(Token::Br(just))) => Token::EmptyBr(just),
            ("BR", _) => Token::EndBr,
            ("HR", Some(Token::Hr)) => Token::EmptyHr,
            ("HR", _) => Token::EndHr,
            ("VR", Some(Token::Vr)) => Token::EmptyVr,
            ("VR", _) => Token::EndVr,
            ("IMG", Some(Token::Img(img))) => Token::EmptyImg(img),
            ("IMG", _) => Token::EndImg,
            _ => self.lex_error(),
        };
        self.tok = Some(tok);
    }

    /// Keeps spaces but drops tabs and line ends.
    fn character_data(&mut self, s: &[u8]) {
        if !self.in_cell {
            return;
        }
        let before = self.str.len();
        self.str.extend(s.iter().filter(|&&c| c >= b' '));
        if self.str.len() > before {
            self.tok = Some(Token::String);
        }
    }
}

/// Whether an attribute was understood.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Fine,
    Ignored,
}

use Verdict::{Fine, Ignored};

impl LexState {
    fn lex_error(&mut self) -> Token {
        self.error = true;
        Token::Error
    }

    fn do_attrs(&mut self, atts: &Attributes, mut action: impl FnMut(&str, &str) -> Verdict) {
        for (name, value) in atts {
            self.warn |= action(&name.to_ascii_lowercase(), value) == Ignored;
        }
    }

    fn mk_br(&mut self, atts: &Attributes) -> u8 {
        let mut just = UNSET_ALIGN;
        self.do_attrs(atts, |name, v| {
            just = match (name, v.to_ascii_uppercase().as_str()) {
                ("align", "RIGHT") => b'r',
                ("align", "LEFT") => b'l',
                ("align", "CENTER") => b'n',
                _ => return Ignored,
            };
            Fine
        });
        just
    }

    fn mk_img(&mut self, atts: &Attributes) -> HtmlImage {
        let mut img = HtmlImage::default();
        self.do_attrs(atts, |name, v| {
            match name {
                "scale" => img.scale = Some(v.to_owned()),
                "src" => img.src = Some(v.to_owned()),
                _ => return Ignored,
            }
            Fine
        });
        img
    }

    fn mk_font_with(&mut self, atts: &Attributes) -> TextFont {
        let mut tf = mk_font(0);
        self.do_attrs(atts, |name, v| {
            match name {
                "color" => tf.color = Some(AgStr::text(v)),
                "face" => tf.name = Some(AgStr::text(v)),
                "point-size" => return do_int(v, 0..=255, |u: u8| tf.size = f64::from(u)),
                _ => return Ignored,
            }
            Fine
        });
        tf
    }

    fn mk_cell(&mut self, atts: &Attributes) -> HtmlCell {
        let mut cell = HtmlCell {
            colspan: 1,
            rowspan: 1,
            ..HtmlCell::default()
        };
        self.do_attrs(atts, |name, v| match name {
            "align" => match v.to_ascii_uppercase().as_str() {
                "TEXT" => set_flags(&mut cell.data, HALIGN_TEXT),
                _ => halignfn(&mut cell.data, v),
            },
            "balign" => match v.to_ascii_uppercase().as_str() {
                "LEFT" => set_flags(&mut cell.data, BALIGN_LEFT),
                "RIGHT" => set_flags(&mut cell.data, BALIGN_RIGHT),
                "CENTER" => Fine,
                _ => Ignored,
            },
            "colspan" => do_int(v, 1..=65535, |u| cell.colspan = u),
            "rowspan" => do_int(v, 1..=65535, |u| cell.rowspan = u),
            _ => set_common(&mut cell.data, name, v),
        });
        cell
    }

    fn mk_tbl(&mut self, atts: &Attributes) -> HtmlTable {
        let mut tbl = HtmlTable {
            cellborder: -1,
            ..HtmlTable::default()
        };
        self.do_attrs(atts, |name, v| match name {
            "align" => halignfn(&mut tbl.data, v),
            "cellborder" => do_int(v, 0..=127, |u| tbl.cellborder = u),
            "columns" | "rows" if !v.starts_with('*') => Ignored,
            "columns" => {
                tbl.vrule = true;
                Fine
            }
            "rows" => {
                tbl.hrule = true;
                Fine
            }
            _ => set_common(&mut tbl.data, name, v),
        });
        tbl
    }
}

pub(super) fn mk_font(flags: u32) -> TextFont {
    TextFont {
        name: None,
        color: None,
        size: -1.0,
        flags,
    }
}

fn set_flags(p: &mut HtmlData, flags: u16) -> Verdict {
    p.flags |= flags;
    Fine
}

/// The attributes that tables and cells share.
fn set_common(p: &mut HtmlData, name: &str, v: &str) -> Verdict {
    let text = || Some(v.to_owned());
    match name {
        "bgcolor" => p.bgcolor = text(),
        "border" => {
            return do_int(v, 0..=255, |u| {
                p.border = u;
                p.flags |= BORDER_SET;
            });
        }
        "cellpadding" => {
            return do_int(v, 0..=255, |u| {
                p.pad = u;
                p.flags |= PAD_SET;
            });
        }
        "cellspacing" => {
            return do_int(v, -128..=127, |u| {
                p.space = u;
                p.flags |= SPACE_SET;
            });
        }
        "color" => p.pencolor = text(),
        "fixedsize" => return fixedsizefn(p, v),
        "gradientangle" => return do_int(v, 0..=360, |u| p.gradientangle = u),
        "height" => return do_int(v, 0..=65535, |u| p.height = u),
        "href" => p.href = text(),
        "id" => p.id = text(),
        "port" => p.port = text(),
        "sides" => sidesfn(p, v),
        "style" => return stylefn(p, v),
        "target" => p.target = text(),
        "title" | "tooltip" => p.title = text(),
        "valign" => return valignfn(p, v),
        "width" => return do_int(v, 0..=65535, |u| p.width = u),
        _ => return Ignored,
    }
    Fine
}

/// Reads a number and hands it to "set", unless it is out of range.
fn do_int<T: TryFrom<i64>>(
    v: &str,
    range: std::ops::RangeInclusive<i64>,
    set: impl FnOnce(T),
) -> Verdict {
    let (b, length) = strtol(v.as_bytes());
    if length == 0 || !range.contains(&b) {
        return Ignored;
    }
    let Ok(value) = T::try_from(b) else {
        return Ignored;
    };
    set(value);
    Fine
}

fn sidesfn(p: &mut HtmlData, v: &str) {
    let flags = v.bytes().fold(0, |flags, c| {
        flags
            | match c.to_ascii_lowercase() {
                b'l' => BORDER_LEFT,
                b't' => BORDER_TOP,
                b'r' => BORDER_RIGHT,
                b'b' => BORDER_BOTTOM,
                _ => 0,
            }
    });
    if flags != BORDER_MASK {
        p.flags |= flags;
    }
}

fn stylefn(p: &mut HtmlData, v: &str) -> Verdict {
    let mut verdict = Fine;
    let mut previous_empty = false;
    for (at, tk) in v.split([' ', ',']).enumerate() {
        // separators in a row count as one
        let repeated = previous_empty && tk.is_empty();
        previous_empty = tk.is_empty() && at > 0;
        if repeated {
            continue;
        }
        match tk.to_ascii_uppercase().as_str() {
            "ROUNDED" => p.style.rounded = true,
            "RADIAL" => p.style.radial = true,
            "SOLID" => {
                p.style.dotted = false;
                p.style.dashed = false;
            }
            "INVISIBLE" | "INVIS" => p.style.invisible = true,
            "DOTTED" => p.style.dotted = true,
            "DASHED" => p.style.dashed = true,
            _ => verdict = Ignored,
        }
    }
    verdict
}

fn fixedsizefn(p: &mut HtmlData, v: &str) -> Verdict {
    match v.to_ascii_uppercase().as_str() {
        "TRUE" => set_flags(p, FIXED_FLAG),
        "FALSE" => Fine,
        _ => Ignored,
    }
}

fn valignfn(p: &mut HtmlData, v: &str) -> Verdict {
    match v.to_ascii_uppercase().as_str() {
        "BOTTOM" => set_flags(p, VALIGN_BOTTOM),
        "TOP" => set_flags(p, VALIGN_TOP),
        "MIDDLE" => Fine,
        _ => Ignored,
    }
}

fn halignfn(p: &mut HtmlData, v: &str) -> Verdict {
    match v.to_ascii_uppercase().as_str() {
        "LEFT" => set_flags(p, HALIGN_LEFT),
        "RIGHT" => set_flags(p, HALIGN_RIGHT),
        "CENTER" => Fine,
        _ => Ignored,
    }
}
