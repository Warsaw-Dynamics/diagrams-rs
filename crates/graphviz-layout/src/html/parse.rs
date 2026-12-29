/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/htmlparse.y.
//!
//! The generated parser is replaced by one with a stack of open elements that accepts the same labels.

use std::sync::Arc;

use super::expat::XmlEncoding;
use super::lex::{FontElement, Lexer, Token, mk_font};
use super::{
    HtmlCell, HtmlChild, HtmlImage, HtmlLabel, HtmlRow, HtmlTable, HtmlText, HtmlTextSpan,
    UNSET_ALIGN,
};
use crate::model::TextSpan;
use crate::shapes::utils::lossy;
use crate::text::TextFont;

/// The original has no limit but its stack.
const MAX_TABLE_DEPTH: usize = 256;

/// A label that is not HTML-like as Graphviz wants it.
#[derive(Debug)]
pub(super) struct SyntaxError;

/// What an element that holds text or a table has so far.
enum Content {
    Empty,
    Text,
    /// Only spaces may follow.
    Table(Box<HtmlTable>),
    /// A table within <B> or the like, which nothing may follow.
    WrappedTable(Box<HtmlTable>),
    Image(HtmlImage),
}

enum Frame {
    Html(Content),
    Font(FontElement, Content),
    Table {
        tbl: Box<HtmlTable>,
        after_rule: bool,
    },
    Row {
        after_rule: bool,
    },
    Cell(Box<HtmlCell>, Content),
}

struct Parser<'a> {
    lexer: Lexer<'a>,
    frames: Vec<Frame>,
    table_depth: usize,
    /// Whether text was read that is not in "fitems" yet.
    has_string: bool,
    fontstack: Vec<TextFont>,
    /// Pieces of the current line.
    fitems: Vec<TextSpan>,
    /// Lines of the current text.
    fspans: Vec<HtmlTextSpan>,
}

/// "parseHTML": the label, and whether something in it was ignored or wrong.
pub(super) fn parse_html(
    text: &[u8],
    encoding: XmlEncoding,
) -> Result<(HtmlLabel, bool), SyntaxError> {
    let mut parser = Parser {
        lexer: Lexer::new(text, encoding),
        frames: Vec::new(),
        table_depth: 0,
        has_string: false,
        fontstack: Vec::new(),
        fitems: Vec::new(),
        fspans: Vec::new(),
    };
    if parser.lexer.next_token() != Token::Html {
        return Err(SyntaxError);
    }
    parser.frames.push(Frame::Html(Content::Empty));
    let label = loop {
        let token = parser.lexer.next_token();
        if let Some(label) = parser.read_token(token)? {
            break label;
        }
    };
    if parser.lexer.next_token() != Token::Eof {
        return Err(SyntaxError);
    }
    Ok((
        label,
        parser.lexer.has_error() || parser.lexer.has_warning(),
    ))
}

fn has_non_space(s: &[u8]) -> bool {
    s.iter().any(|&c| c != b' ')
}

impl Parser<'_> {
    fn read_token(&mut self, token: Token) -> Result<Option<HtmlLabel>, SyntaxError> {
        let mut frame = self.frames.pop().ok_or(SyntaxError)?;
        match &mut frame {
            Frame::Table { tbl, after_rule } => match token {
                Token::Row => {
                    *after_rule = false;
                    tbl.rows.push(HtmlRow {
                        cells: Vec::new(),
                        ruled: tbl.hrule,
                    });
                    self.frames.push(frame);
                    self.frames.push(Frame::Row { after_rule: false });
                    return Ok(None);
                }
                Token::Hr | Token::EmptyHr if !*after_rule => {
                    if token == Token::Hr {
                        self.expect(&Token::EndHr)?;
                    }
                    tbl.rows.last_mut().ok_or(SyntaxError)?.ruled = true;
                    *after_rule = true;
                }
                Token::EndTable if !*after_rule && !tbl.rows.is_empty() => {
                    return self.close_table(frame);
                }
                _ => return Err(SyntaxError),
            },
            Frame::Row { after_rule } => {
                let cells = self.current_cells()?;
                match token {
                    Token::Cell(cell) => {
                        *after_rule = false;
                        self.frames.push(frame);
                        self.frames.push(Frame::Cell(cell, Content::Empty));
                        return Ok(None);
                    }
                    Token::Vr | Token::EmptyVr if !*after_rule => {
                        cells.last_mut().ok_or(SyntaxError)?.vruled = true;
                        if token == Token::Vr {
                            self.expect(&Token::EndVr)?;
                        }
                        *after_rule = true;
                    }
                    Token::EndRow if !*after_rule && !cells.is_empty() => return Ok(None),
                    _ => return Err(SyntaxError),
                }
            }
            Frame::Html(_) | Frame::Font(..) | Frame::Cell(..) => {
                return self.read_content(frame, token);
            }
        }
        self.frames.push(frame);
        Ok(None)
    }

    fn expect(&mut self, token: &Token) -> Result<(), SyntaxError> {
        if self.lexer.next_token() == *token {
            return Ok(());
        }
        Err(SyntaxError)
    }

    /// The cells of the row being read, whose table is on top of the stack.
    fn current_cells(&mut self) -> Result<&mut Vec<HtmlCell>, SyntaxError> {
        let Some(Frame::Table { tbl, .. }) = self.frames.last_mut() else {
            return Err(SyntaxError);
        };
        Ok(&mut tbl.rows.last_mut().ok_or(SyntaxError)?.cells)
    }

    fn read_content(
        &mut self,
        mut frame: Frame,
        token: Token,
    ) -> Result<Option<HtmlLabel>, SyntaxError> {
        let (content, may_hold_table, may_hold_image) = match &mut frame {
            Frame::Html(content) => (content, true, false),
            Frame::Cell(_, content) => (content, true, true),
            Frame::Font(element, content) => {
                let is_script = matches!(
                    element,
                    FontElement::Sup | FontElement::Sub | FontElement::Strike
                );
                (content, !is_script, false)
            }
            Frame::Table { .. } | Frame::Row { .. } => return Err(SyntaxError),
        };
        match token {
            Token::String => {
                if matches!(content, Content::Image(_) | Content::WrappedTable(_)) {
                    return Err(SyntaxError);
                }
                self.has_string = true;
                self.frames.push(frame);
                return Ok(None);
            }
            Token::Table(tbl) => {
                if !(may_hold_table && matches!(content, Content::Empty)) {
                    return Err(SyntaxError);
                }
                self.frames.push(frame);
                self.open_table(tbl)?;
                return Ok(None);
            }
            _ => self.finish_string(content)?,
        }
        match (token, &content) {
            (Token::EmptyBr(just), Content::Empty | Content::Text) => {
                self.append_line(just);
                *content = Content::Text;
            }
            (Token::Br(just), Content::Empty | Content::Text) => {
                self.expect(&Token::EndBr)?;
                self.append_line(just);
                *content = Content::Text;
            }
            (Token::Font(element, font), Content::Empty | Content::Text) => {
                self.push_font(font);
                self.frames.push(frame);
                self.frames.push(Frame::Font(element, Content::Empty));
                return Ok(None);
            }
            (Token::EmptyImg(img), Content::Empty) if may_hold_image => {
                *content = Content::Image(img);
            }
            (Token::Img(img), Content::Empty) if may_hold_image => {
                self.expect(&Token::EndImg)?;
                *content = Content::Image(img);
            }
            (token, _) => return self.close_content(frame, &token),
        }
        self.frames.push(frame);
        Ok(None)
    }

    /// Ends a text that "Token::String" tokens made, when another token follows.
    fn finish_string(&mut self, content: &mut Content) -> Result<(), SyntaxError> {
        let had_string = std::mem::take(&mut self.has_string);
        match content {
            Content::Table(_) => {
                if has_non_space(&self.lexer.take_string()) {
                    return Err(SyntaxError);
                }
            }
            Content::Empty | Content::Text if had_string => {
                let text = self.lexer.take_string();
                self.fitems.push(TextSpan {
                    str: lossy(&text),
                    font: self.current_font(),
                    ..TextSpan::default()
                });
                *content = Content::Text;
            }
            _ => {}
        }
        Ok(())
    }

    fn open_table(&mut self, mut tbl: Box<HtmlTable>) -> Result<(), SyntaxError> {
        self.has_string = false;
        if has_non_space(&self.lexer.take_string()) || self.table_depth == MAX_TABLE_DEPTH {
            return Err(SyntaxError);
        }
        self.table_depth += 1;
        tbl.font = self.fontstack.last().cloned();
        self.frames.push(Frame::Table {
            tbl,
            after_rule: false,
        });
        Ok(())
    }

    fn close_table(&mut self, frame: Frame) -> Result<Option<HtmlLabel>, SyntaxError> {
        let Frame::Table { tbl, .. } = frame else {
            return Err(SyntaxError);
        };
        self.table_depth -= 1;
        self.set_parent_content(Content::Table(tbl))?;
        Ok(None)
    }

    /// Hands what an element held to the element around it, which is on top of the stack.
    fn set_parent_content(&mut self, new: Content) -> Result<(), SyntaxError> {
        match (self.frames.last_mut(), new) {
            (Some(Frame::Font(..)), Content::WrappedTable(_)) => return Err(SyntaxError),
            (
                Some(Frame::Html(content) | Frame::Font(_, content) | Frame::Cell(_, content)),
                new,
            ) => match (&content, &new) {
                (Content::Empty, _) | (Content::Text, Content::Text) => *content = new,
                _ => return Err(SyntaxError),
            },
            _ => return Err(SyntaxError),
        }
        Ok(())
    }

    fn close_content(
        &mut self,
        frame: Frame,
        token: &Token,
    ) -> Result<Option<HtmlLabel>, SyntaxError> {
        match (frame, token) {
            (Frame::Html(content), Token::EndHtml) => match content {
                Content::Text => Ok(Some(HtmlLabel::Text(self.mk_text()))),
                Content::Table(tbl) | Content::WrappedTable(tbl) => Ok(Some(HtmlLabel::Table(tbl))),
                Content::Empty | Content::Image(_) => Err(SyntaxError),
            },
            (Frame::Font(element, content), Token::EndFont(end)) if element == *end => {
                self.fontstack.pop();
                let content = match content {
                    Content::Text => Content::Text,
                    Content::Table(tbl) => Content::WrappedTable(tbl),
                    _ => return Err(SyntaxError),
                };
                self.set_parent_content(content)?;
                Ok(None)
            }
            (Frame::Cell(cell, content), Token::EndCell) => {
                self.set_cell(*cell, content)?;
                Ok(None)
            }
            _ => Err(SyntaxError),
        }
    }

    fn set_cell(&mut self, mut cell: HtmlCell, content: Content) -> Result<(), SyntaxError> {
        cell.child = match content {
            Content::Empty | Content::Text => HtmlChild::Text(self.mk_text()),
            Content::Table(tbl) | Content::WrappedTable(tbl) => HtmlChild::Table(tbl),
            Content::Image(img) => HtmlChild::Image(img),
        };
        let Some(Frame::Row { .. }) = self.frames.last() else {
            return Err(SyntaxError);
        };
        let table = self.frames.iter_mut().nth_back(1);
        let Some(Frame::Table { tbl, .. }) = table else {
            return Err(SyntaxError);
        };
        cell.vruled = tbl.vrule;
        tbl.rows.last_mut().ok_or(SyntaxError)?.cells.push(cell);
        Ok(())
    }

    /// The font of a piece of text; without a <FONT> or the like around it, one that sets nothing.
    fn current_font(&self) -> Arc<TextFont> {
        Arc::new(self.fontstack.last().cloned().unwrap_or_else(|| mk_font(0)))
    }

    /// "appendFLineList"
    fn append_line(&mut self, just: u8) {
        let mut items = std::mem::take(&mut self.fitems);
        if items.is_empty() {
            items.push(TextSpan {
                font: self.current_font(),
                ..TextSpan::default()
            });
        }
        self.fspans.push(HtmlTextSpan {
            items,
            just,
            size: 0.0,
            lfsize: 0.0,
        });
    }

    fn mk_text(&mut self) -> HtmlText {
        if !self.fitems.is_empty() {
            self.append_line(UNSET_ALIGN);
        }
        HtmlText {
            spans: std::mem::take(&mut self.fspans),
            ..HtmlText::default()
        }
    }

    /// Fonts inherit from the element around them what they do not set.
    fn push_font(&mut self, font: TextFont) {
        let mut f = font;
        if let Some(curfont) = self.fontstack.last() {
            f.color = f.color.or_else(|| curfont.color.clone());
            if f.size < 0.0 && curfont.size >= 0.0 {
                f.size = curfont.size;
            }
            f.name = f.name.or_else(|| curfont.name.clone());
            f.flags |= curfont.flags;
        }
        self.fontstack.push(f);
    }
}
