/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/htmltable.c and htmltable.h: HTML-like labels.
mod expat;
mod lex;
mod parse;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::label::charset::Charset;
use crate::label::{LabelEnv, LabelObject, set_metrics, strdup_and_subst_obj};
use crate::model::{AgStr, LabelBody, TextLabel, TextSpan};
use crate::model::{BOTTOM, LEFT, PolygonStyle, RIGHT, TOP};
use crate::shapes::draw::{Anchor, DrawOp, DrawText, Drawing, Fill, find_stop_color};
use crate::shapes::geom::{Boxf, Pointf, fmax, max_macro, pointf, round};
use crate::shapes::utils::lossy;
use crate::shapes::{NO_STYLE, round_corners};
use crate::text::TextFont;
use expat::XmlEncoding;
use parse::parse_html;

pub const FIXED_FLAG: u16 = 1;
pub const HALIGN_RIGHT: u16 = 1 << 1;
pub const HALIGN_LEFT: u16 = 1 << 2;
pub const HALIGN_MASK: u16 = HALIGN_RIGHT | HALIGN_LEFT;
pub const HALIGN_TEXT: u16 = HALIGN_MASK;
pub const VALIGN_TOP: u16 = 1 << 3;
pub const VALIGN_BOTTOM: u16 = 1 << 4;
pub const VALIGN_MASK: u16 = VALIGN_TOP | VALIGN_BOTTOM;
pub const BORDER_SET: u16 = 1 << 5;
pub const PAD_SET: u16 = 1 << 6;
pub const SPACE_SET: u16 = 1 << 7;
pub const BALIGN_RIGHT: u16 = 1 << 8;
pub const BALIGN_LEFT: u16 = 1 << 9;
pub const BALIGN_MASK: u16 = BALIGN_RIGHT | BALIGN_LEFT;
pub const BORDER_LEFT: u16 = 1 << 10;
pub const BORDER_TOP: u16 = 1 << 11;
pub const BORDER_RIGHT: u16 = 1 << 12;
pub const BORDER_BOTTOM: u16 = 1 << 13;
pub const BORDER_MASK: u16 = BORDER_LEFT | BORDER_TOP | BORDER_RIGHT | BORDER_BOTTOM;

pub(crate) const UNSET_ALIGN: u8 = 0;

const DEFAULT_BORDER: u8 = 1;
const DEFAULT_CELLPADDING: u8 = 2;
const DEFAULT_CELLSPACING: i8 = 2;
const DEFAULT_COLOR: &str = "black";

/// "htmllabel_t": the whole label. Boxes are relative to the centre of the label.
#[derive(Clone, Debug, PartialEq)]
pub enum HtmlLabel {
    Table(Box<HtmlTable>),
    Text(HtmlText),
}

/// What a cell holds.
#[derive(Clone, Debug, PartialEq)]
pub enum HtmlChild {
    Table(Box<HtmlTable>),
    Text(HtmlText),
    Image(HtmlImage),
}

/// "htextspan_t": one line of text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HtmlTextSpan {
    /// The pieces of the line in different fonts, from left to right.
    pub items: Vec<TextSpan>,
    /// b'l', b'n' for centred or b'r'
    pub just: u8,
    pub size: f64,
    /// Distance from the previous baseline to this one.
    pub lfsize: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HtmlText {
    pub spans: Vec<HtmlTextSpan>,
    /// One piece in each line, all in one font without flags.
    pub simple: bool,
    pub boxf: Boxf,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HtmlImage {
    pub boxf: Boxf,
    pub src: Option<String>,
    pub scale: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HtmlStyle {
    pub radial: bool,
    pub rounded: bool,
    pub invisible: bool,
    pub dotted: bool,
    pub dashed: bool,
}

/// What tables and cells have in common.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HtmlData {
    pub href: Option<String>,
    pub port: Option<String>,
    pub target: Option<String>,
    pub title: Option<String>,
    pub id: Option<String>,
    pub bgcolor: Option<String>,
    pub pencolor: Option<String>,
    pub gradientangle: i32,
    pub space: i8,
    pub border: u8,
    pub pad: u8,
    /// The sides of the node that this touches: LEFT, TOP, RIGHT, BOTTOM.
    pub sides: u8,
    /// FIXED_FLAG, HALIGN_RIGHT, ...
    pub flags: u16,
    pub width: u16,
    pub height: u16,
    pub style: HtmlStyle,
    pub boxf: Boxf,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HtmlRow {
    cells: Vec<HtmlCell>,
    /// Whether a horizontal rule follows.
    ruled: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HtmlTable {
    pub data: HtmlData,
    /// Rows as parsed; sizing the table moves their cells to "cells".
    pub(crate) rows: Vec<HtmlRow>,
    pub cells: Vec<HtmlCell>,
    /// -1 when not given.
    pub cellborder: i8,
    /// Upper edges of the rows, and one more below them.
    pub heights: Vec<f64>,
    /// Left edges of the columns, and one more behind them.
    pub widths: Vec<f64>,
    pub row_count: usize,
    pub column_count: usize,
    pub font: Option<TextFont>,
    pub hrule: bool,
    pub vrule: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HtmlCell {
    pub data: HtmlData,
    pub colspan: u16,
    pub rowspan: u16,
    pub col: u16,
    pub row: u16,
    pub child: HtmlChild,
    /// Whether a vertical rule follows.
    pub vruled: bool,
    /// Whether a horizontal rule is below.
    pub hruled: bool,
}

impl Default for HtmlCell {
    fn default() -> Self {
        Self {
            data: HtmlData::default(),
            colspan: 1,
            rowspan: 1,
            col: 0,
            row: 0,
            child: HtmlChild::Text(HtmlText::default()),
            vruled: false,
            hruled: false,
        }
    }
}

/// Whether everything in the label was understood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HtmlStatus {
    Fine,
    Faulty,
}

/// A table with more rows or columns than the original can number; it aborts there.
struct TableTooLarge;

/// The font in force. "saved" is a static variable in the original, one for all tables, so a table within a table
/// overwrites the font to go back to.
struct FontEnv {
    finfo: TextFont,
    saved: TextFont,
}

impl FontEnv {
    fn new(lp: &TextLabel) -> Self {
        Self {
            finfo: TextFont {
                name: Some(lp.fontname.clone()),
                color: Some(lp.fontcolor.clone()),
                size: lp.fontsize,
                flags: 0,
            },
            saved: TextFont::default(),
        }
    }

    fn push_font_info(&mut self, fp: &TextFont) {
        self.saved.name = None;
        if fp.name.is_some() {
            self.saved.name = std::mem::replace(&mut self.finfo.name, fp.name.clone());
        }
        self.saved.color = None;
        if fp.color.is_some() {
            self.saved.color = std::mem::replace(&mut self.finfo.color, fp.color.clone());
        }
        if self.finfo.size >= 0.0 {
            self.saved.size = -1.0;
            if fp.size >= 0.0 {
                self.saved.size = self.finfo.size;
                self.finfo.size = fp.size;
            }
        }
    }

    fn pop_font_info(&mut self) {
        if self.saved.name.is_some() {
            self.finfo.name.clone_from(&self.saved.name);
        }
        if self.saved.color.is_some() {
            self.finfo.color.clone_from(&self.saved.color);
        }
        if self.saved.size >= 0.0 {
            self.finfo.size = self.saved.size;
        }
    }

    /// The font of a piece of text, with what it does not set taken from the font in force.
    fn resolve(&self, font: &TextFont) -> TextFont {
        TextFont {
            name: font.name.clone().or_else(|| self.finfo.name.clone()),
            color: font.color.clone().or_else(|| self.finfo.color.clone()),
            size: if font.size > 0.0 {
                font.size
            } else {
                self.finfo.size
            },
            flags: font.flags,
        }
    }
}

struct SizeEnv<'a> {
    env: &'a LabelEnv<'a>,
    obj: &'a LabelObject<'a>,
    fonts: FontEnv,
    status: HtmlStatus,
}

/// Reads, sizes and positions the label in "text". Without a label that can be read, "lp" becomes an empty one.
/// "pencolor" is the colour of the object, which tables take over.
pub(crate) fn make_html_label(
    env: &LabelEnv,
    obj: &LabelObject,
    lp: &mut TextLabel,
    text: &[u8],
    pencolor: Option<&str>,
) -> HtmlStatus {
    let encoding = match env.charset {
        Charset::Utf8 => XmlEncoding::Utf8,
        Charset::Latin1 => XmlEncoding::Latin1,
        Charset::Big5 => {
            // expat does not know this encoding
            lp.html = false;
            return HtmlStatus::Faulty;
        }
    };
    /// Roughly what a byte of the source becomes in memory.
    const GROWTH: usize = 40;
    env.spend(text.len().saturating_mul(GROWTH));
    let Ok((mut label, faulty)) = parse_html(text, encoding) else {
        lp.html = false;
        return HtmlStatus::Faulty;
    };
    let mut senv = SizeEnv {
        env,
        obj,
        fonts: FontEnv::new(lp),
        status: if faulty {
            HtmlStatus::Faulty
        } else {
            HtmlStatus::Fine
        },
    };
    let centered = |size: Pointf| {
        let (wd2, ht2) = (size.x / 2.0, size.y / 2.0);
        Boxf {
            ll: pointf(-wd2, -ht2),
            ur: pointf(wd2, ht2),
        }
    };
    let b = match &mut label {
        HtmlLabel::Table(tbl) => {
            if tbl.data.pencolor.is_none() {
                tbl.data.pencolor = pencolor.map(str::to_owned);
            }
            if size_html_tbl(tbl, &mut senv).is_err() {
                return HtmlStatus::Faulty;
            }
            let b = centered(tbl.data.boxf.ur);
            pos_html_tbl(tbl, b, BOTTOM | RIGHT | TOP | LEFT, None);
            lp.text = "<TABLE>".to_owned();
            b
        }
        HtmlLabel::Text(txt) => {
            size_html_txt(txt, &senv);
            txt.boxf = centered(txt.boxf.ur);
            txt.boxf
        }
    };
    lp.dimen = pointf(b.ur.x - b.ll.x, b.ur.y - b.ll.y);
    lp.u = LabelBody::Html(Box::new(label));
    senv.status
}

/// Whether all lines are one piece in the same font without flags.
fn is_simple(ftxt: &HtmlText, fonts: &FontEnv) -> bool {
    let mut previous: Option<(f64, Option<AgStr>)> = None;
    for span in &ftxt.spans {
        let [item] = span.items.as_slice() else {
            return false;
        };
        if item.font.flags != 0 {
            return false;
        }
        let tf = fonts.resolve(&item.font);
        let current = (tf.size, tf.name);
        if previous
            .as_ref()
            .is_some_and(|previous| *previous != current)
        {
            return false;
        }
        previous = Some(current);
    }
    true
}

fn size_html_txt(ftxt: &mut HtmlText, senv: &SizeEnv) {
    let mut xsize = 0.0;
    let mut ysize = 0.0;
    let mut curbline = 0.0;
    let mut mxysize = 0.0;
    let simple = is_simple(ftxt, &senv.fonts);
    ftxt.simple = simple;
    for (i, span) in ftxt.spans.iter_mut().enumerate() {
        let mut width = 0.0;
        let mut mxfsize = 0.0;
        let mut maxoffset = 0.0;
        let mut maxlayout = 0.0;
        mxysize = 0.0;
        for item in &mut span.items {
            item.str = lossy(&strdup_and_subst_obj(
                item.str.as_bytes(),
                senv.obj,
                senv.env.budget,
            ));
            let tf = senv.fonts.resolve(&item.font);
            set_metrics(item, senv.env.measurer.measure(&tf, item.str.as_bytes()));
            // the original leaves the height of the pieces at 0
            let sz = pointf(item.size.x, std::mem::take(&mut item.size.y));
            width += sz.x;
            mxfsize = max_macro(tf.size, mxfsize);
            mxysize = max_macro(sz.y, mxysize);
            maxoffset = max_macro(item.yoffset_centerline, maxoffset);
            maxlayout = max_macro(item.yoffset_layout, maxlayout);
            item.font = Arc::new(tf);
        }
        span.size = width;
        // "ysize - curbline" is the distance from the previous baseline to the bottom of the previous line
        let lsize = if simple { mxysize } else { mxfsize };
        span.lfsize = match (simple, i) {
            (true, 0) => maxlayout + maxoffset,
            (true, _) => mxysize,
            (false, 0) => mxfsize - maxoffset,
            (false, _) => mxfsize + ysize - curbline - maxoffset,
        };
        curbline += span.lfsize;
        xsize = max_macro(width, xsize);
        ysize += lsize;
    }
    ftxt.boxf.ur = pointf(
        xsize,
        if ftxt.spans.len() == 1 {
            mxysize
        } else {
            ysize
        },
    );
}

fn size_html_img(img: &mut HtmlImage, senv: &mut SizeEnv) {
    let size = senv
        .env
        .usershape_size(img.src.as_deref().unwrap_or_default());
    if size.is_none() {
        senv.status = HtmlStatus::Faulty;
    }
    let (x, y) = size.unwrap_or_default();
    img.boxf = Boxf {
        ll: Pointf::default(),
        ur: pointf(f64::from(x), f64::from(y)),
    };
}

/// The settings of a table that its cells inherit.
#[derive(Clone, Copy)]
struct CellDefaults {
    flags: u16,
    pad: u8,
    border: u8,
    cellborder: i8,
}

fn size_html_cell(
    cp: &mut HtmlCell,
    parent: CellDefaults,
    senv: &mut SizeEnv,
) -> Result<(), TableTooLarge> {
    if cp.data.flags & PAD_SET == 0 {
        cp.data.pad = if parent.flags & PAD_SET != 0 {
            parent.pad
        } else {
            DEFAULT_CELLPADDING
        };
    }
    if cp.data.flags & BORDER_SET == 0 {
        cp.data.border = if let Ok(cellborder) = u8::try_from(parent.cellborder) {
            cellborder
        } else if parent.flags & BORDER_SET != 0 {
            parent.border
        } else {
            DEFAULT_BORDER
        };
    }
    let child_sz = match &mut cp.child {
        HtmlChild::Table(tbl) => {
            size_html_tbl(tbl, senv)?;
            tbl.data.boxf.ur
        }
        HtmlChild::Image(img) => {
            size_html_img(img, senv);
            img.boxf.ur
        }
        HtmlChild::Text(txt) => {
            size_html_txt(txt, senv);
            txt.boxf.ur
        }
    };
    let margin = f64::from(2 * (i32::from(cp.data.pad) + i32::from(cp.data.border)));
    let mut sz = pointf(child_sz.x + margin, child_sz.y + margin);
    let (width, height) = (f64::from(cp.data.width), f64::from(cp.data.height));
    if cp.data.flags & FIXED_FLAG != 0 {
        if cp.data.width != 0 && cp.data.height != 0 {
            let too_small = width < sz.x || height < sz.y;
            if too_small && !matches!(cp.child, HtmlChild::Image(_)) {
                senv.status = HtmlStatus::Faulty;
            }
            sz = Pointf::default();
        } else {
            senv.status = HtmlStatus::Faulty;
        }
    }
    cp.data.boxf.ur = pointf(max_macro(sz.x, width), max_macro(sz.y, height));
    Ok(())
}

/// The columns that cells take up in the current row. The original stores each place in a set of points.
#[derive(Default)]
struct TakenColumns {
    /// First column of a cell, with the column behind it and the row below it.
    cells: BTreeMap<usize, (usize, usize)>,
}

impl TakenColumns {
    fn start_row(&mut self, row: usize) {
        self.cells.retain(|_, (_, row_end)| *row_end > row);
    }

    /// The first column from "col" on where the cell fits, which is taken then.
    fn find_col(&mut self, row: usize, mut col: usize, cellp: &HtmlCell) -> usize {
        let colspan = usize::from(cellp.colspan);
        loop {
            let last = self.cells.range(..col + colspan).next_back();
            match last {
                // conflict: try the column after
                Some((_, &(end, _))) if end > col => col = end,
                _ => break,
            }
        }
        self.cells
            .insert(col, (col + colspan, row + usize::from(cellp.rowspan)));
        col
    }
}

/// Converts the parsed rows to cells with places, and sizes the cells.
fn process_tbl(tbl: &mut HtmlTable, senv: &mut SizeEnv) -> Result<(), TableTooLarge> {
    let parent = CellDefaults {
        flags: tbl.data.flags,
        pad: tbl.data.pad,
        border: tbl.data.border,
        cellborder: tbl.cellborder,
    };
    let rows = std::mem::take(&mut tbl.rows);
    // the row of a rule is the one below it
    let ruled: Vec<bool> = std::iter::once(false)
        .chain(rows.iter().map(|row| row.ruled))
        .collect();
    let mut taken = TakenColumns::default();
    let mut n_rows = 0;
    let mut n_cols = 0;
    for (r, row) in rows.into_iter().enumerate() {
        taken.start_row(r);
        let mut c = 0;
        for mut cellp in row.cells {
            size_html_cell(&mut cellp, parent, senv)?;
            c = taken.find_col(r, c, &cellp);
            cellp.row = u16::try_from(r).map_err(|_| TableTooLarge)?;
            cellp.col = u16::try_from(c).map_err(|_| TableTooLarge)?;
            c += usize::from(cellp.colspan);
            let row_end = r + usize::from(cellp.rowspan);
            if c.max(row_end) > usize::from(u16::MAX) {
                return Err(TableTooLarge);
            }
            n_cols = c.max(n_cols);
            n_rows = row_end.max(n_rows);
            cellp.hruled |= ruled.get(row_end).copied().unwrap_or(false);
            tbl.cells.push(cellp);
        }
    }
    tbl.row_count = n_rows;
    tbl.column_count = n_cols;
    Ok(())
}

/// The part of a cell in one direction, for "set_cell_sizes".
struct CellSpan {
    first: usize,
    count: u16,
    size: f64,
}

/// "set_cell_widths" and "set_cell_heights", which are the same in the other direction. Returns the sizes of the
/// columns or rows, and changes the sizes of the cells to what their columns or rows give them.
///
/// This is the layout of tables of CSS 2, <https://www.w3.org/TR/CSS2/tables.html#width-layout>.
fn set_cell_sizes(cells: &mut [CellSpan], count: usize, space: i8) -> Vec<f64> {
    // one more, for the end of the last column
    let mut sizes = vec![0.0; count + 1];
    let spacing = |cell: &CellSpan| f64::from((i32::from(cell.count) - 1) * i32::from(space));
    for cell in cells.iter().filter(|cell| cell.count == 1) {
        sizes[cell.first] = fmax(sizes[cell.first], cell.size);
    }
    // cells over several columns widen all of them by the same amount
    for cell in cells.iter().filter(|cell| cell.count > 1) {
        let spanned = &mut sizes[cell.first..cell.first + usize::from(cell.count)];
        let span_size = spanned.iter().fold(0.0, |sum, size| sum + size);
        if span_size + spacing(cell) < cell.size {
            let widen_by = (cell.size - spacing(cell) - span_size) / f64::from(cell.count);
            for size in spanned {
                *size += widen_by;
            }
        }
    }
    for cell in cells {
        let spanned = &sizes[cell.first..cell.first + usize::from(cell.count)];
        let min_size = spanned.iter().fold(0.0, |sum, size| sum + size);
        cell.size = fmax(cell.size, min_size + spacing(cell));
    }
    sizes
}

fn set_cell_widths(tbl: &mut HtmlTable) {
    let span = |cell: &HtmlCell| CellSpan {
        first: usize::from(cell.col),
        count: cell.colspan,
        size: cell.data.boxf.ur.x,
    };
    let mut spans: Vec<CellSpan> = tbl.cells.iter().map(span).collect();
    tbl.widths = set_cell_sizes(&mut spans, tbl.column_count, tbl.data.space);
    for (cell, span) in tbl.cells.iter_mut().zip(spans) {
        cell.data.boxf.ur.x = span.size;
    }
}

fn set_cell_heights(tbl: &mut HtmlTable) {
    let span = |cell: &HtmlCell| CellSpan {
        first: usize::from(cell.row),
        count: cell.rowspan,
        size: cell.data.boxf.ur.y,
    };
    let mut spans: Vec<CellSpan> = tbl.cells.iter().map(span).collect();
    tbl.heights = set_cell_sizes(&mut spans, tbl.row_count, tbl.data.space);
    for (cell, span) in tbl.cells.iter_mut().zip(spans) {
        cell.data.boxf.ur.y = span.size;
    }
}

fn size_html_tbl(tbl: &mut HtmlTable, senv: &mut SizeEnv) -> Result<(), TableTooLarge> {
    if let Some(font) = &tbl.font {
        senv.fonts.push_font_info(font);
    }
    process_tbl(tbl, senv)?;
    if tbl.data.flags & SPACE_SET == 0 {
        tbl.data.space = DEFAULT_CELLSPACING;
    }
    if tbl.data.flags & BORDER_SET == 0 {
        tbl.data.border = DEFAULT_BORDER;
    }
    set_cell_widths(tbl);
    set_cell_heights(tbl);

    let around = |count: usize| {
        (count as f64 + 1.0) * f64::from(tbl.data.space) + f64::from(2 * i32::from(tbl.data.border))
    };
    let add =
        |size: f64, sizes: &[f64], count: usize| sizes[..count].iter().fold(size, |a, b| a + b);
    let mut wd = add(around(tbl.column_count), &tbl.widths, tbl.column_count);
    let mut ht = add(around(tbl.row_count), &tbl.heights, tbl.row_count);
    let (width, height) = (f64::from(tbl.data.width), f64::from(tbl.data.height));
    if tbl.data.flags & FIXED_FLAG != 0 {
        if tbl.data.width != 0 && tbl.data.height != 0 {
            if width < wd || height < ht {
                senv.status = HtmlStatus::Faulty;
            }
            wd = 0.0;
            ht = 0.0;
        } else {
            senv.status = HtmlStatus::Faulty;
        }
    }
    tbl.data.boxf.ur = pointf(fmax(wd, width), fmax(ht, height));
    if tbl.font.is_some() {
        senv.fonts.pop_font_info();
    }
    Ok(())
}

fn pos_html_txt(ftxt: &mut HtmlText, c: u8) {
    for span in &mut ftxt.spans {
        if span.just == UNSET_ALIGN {
            span.just = c;
        }
    }
}

/// Places a cell of fixed size in the space it got.
fn align_fixed_cell(data: &HtmlData, mut pos: Boxf) -> Boxf {
    let oldsz = data.boxf.ur;
    let delx = pos.ur.x - pos.ll.x - oldsz.x;
    if delx > 0.0 {
        match data.flags & HALIGN_MASK {
            HALIGN_LEFT => pos.ur.x = pos.ll.x + oldsz.x,
            HALIGN_RIGHT => {
                // the box moves out of its space, as in the original
                pos.ur.x += delx;
                pos.ll.x += delx;
            }
            _ => {
                pos.ll.x += delx / 2.0;
                pos.ur.x -= delx / 2.0;
            }
        }
    }
    let dely = pos.ur.y - pos.ll.y - oldsz.y;
    if dely > 0.0 {
        match data.flags & VALIGN_MASK {
            VALIGN_BOTTOM => pos.ur.y = pos.ll.y + oldsz.y,
            VALIGN_TOP => {
                pos.ur.y += dely;
                pos.ll.y += dely;
            }
            _ => {
                pos.ll.y += dely / 2.0;
                pos.ur.y -= dely / 2.0;
            }
        }
    }
    pos
}

fn pos_html_cell(cp: &mut HtmlCell, mut pos: Boxf, sides: u8, parent_pencolor: Option<&str>) {
    if cp.data.pencolor.is_none() {
        cp.data.pencolor = parent_pencolor.map(str::to_owned);
    }
    if cp.data.flags & FIXED_FLAG != 0 {
        pos = align_fixed_cell(&cp.data, pos);
    }
    cp.data.boxf = pos;
    cp.data.sides = sides;

    let (border, pad) = (f64::from(cp.data.border), f64::from(cp.data.pad));
    let mut cbox = Boxf {
        ll: pointf(pos.ll.x + border + pad, pos.ll.y + border + pad),
        ur: pointf(pos.ur.x - border - pad, pos.ur.y - border - pad),
    };
    let flags = cp.data.flags;
    match &mut cp.child {
        HtmlChild::Table(tbl) => pos_html_tbl(tbl, cbox, sides, cp.data.pencolor.as_deref()),
        HtmlChild::Image(img) => {
            let oldsz = img.boxf.ur;
            let delx = cbox.ur.x - cbox.ll.x - oldsz.x;
            if delx > 0.0 {
                match flags & HALIGN_MASK {
                    HALIGN_LEFT => cbox.ur.x -= delx,
                    HALIGN_RIGHT => cbox.ll.x += delx,
                    _ => {}
                }
            }
            let dely = cbox.ur.y - cbox.ll.y - oldsz.y;
            if dely > 0.0 {
                match flags & VALIGN_MASK {
                    VALIGN_BOTTOM => cbox.ur.y -= dely,
                    VALIGN_TOP => cbox.ll.y += dely,
                    _ => {}
                }
            }
            img.boxf = cbox;
        }
        HtmlChild::Text(txt) => {
            txt.boxf = align_text(txt.boxf.ur, cbox, flags);
            let dfltalign = match flags & BALIGN_MASK {
                BALIGN_LEFT => b'l',
                BALIGN_RIGHT => b'r',
                _ => b'n',
            };
            pos_html_txt(txt, dfltalign);
        }
    }
}

fn align_text(oldsz: Pointf, mut cbox: Boxf, flags: u16) -> Boxf {
    let delx = cbox.ur.x - cbox.ll.x - oldsz.x;
    let af = flags & HALIGN_MASK;
    if delx > 0.0 && af != HALIGN_TEXT {
        match af {
            HALIGN_LEFT => cbox.ur.x -= delx,
            HALIGN_RIGHT => cbox.ll.x += delx,
            _ => {
                cbox.ll.x += delx / 2.0;
                cbox.ur.x -= delx / 2.0;
            }
        }
    }
    let dely = cbox.ur.y - cbox.ll.y - oldsz.y;
    if dely > 0.0 {
        match flags & VALIGN_MASK {
            VALIGN_BOTTOM => cbox.ur.y -= dely,
            VALIGN_TOP => cbox.ll.y += dely,
            _ => {
                cbox.ll.y += dely / 2.0;
                cbox.ur.y -= dely / 2.0;
            }
        }
    }
    cbox
}

/// Positions the table in its box, then its cells. "sides" are the sides of the node that the table touches.
fn pos_html_tbl(tbl: &mut HtmlTable, mut pos: Boxf, sides: u8, parent_pencolor: Option<&str>) {
    if tbl.data.pencolor.is_none() {
        tbl.data.pencolor = parent_pencolor.map(str::to_owned);
    }
    let mut delx = fmax(pos.ur.x - pos.ll.x - tbl.data.boxf.ur.x, 0.0);
    let oldsz = tbl.data.boxf.ur.y;
    let mut dely = fmax(pos.ur.y - pos.ll.y - oldsz, 0.0);
    if tbl.data.flags & FIXED_FLAG != 0 {
        if delx > 0.0 {
            match tbl.data.flags & HALIGN_MASK {
                // the original takes the height for the width here
                HALIGN_LEFT => pos.ur.x = pos.ll.x + oldsz,
                HALIGN_RIGHT => {
                    pos.ur.x += delx;
                    pos.ll.x += delx;
                }
                _ => {
                    pos.ll.x += delx / 2.0;
                    pos.ur.x -= delx / 2.0;
                }
            }
            delx = 0.0;
        }
        if dely > 0.0 {
            match tbl.data.flags & VALIGN_MASK {
                VALIGN_BOTTOM => pos.ur.y = pos.ll.y + oldsz,
                VALIGN_TOP => {
                    pos.ll.y += dely;
                    pos.ur.y = pos.ll.y + oldsz;
                }
                _ => {
                    pos.ll.y += dely / 2.0;
                    pos.ur.y -= dely / 2.0;
                }
            }
            dely = 0.0;
        }
    }

    // change sizes to start positions and distribute extra space
    let space = f64::from(tbl.data.space);
    let border = f64::from(tbl.data.border);
    let mut x = pos.ll.x + border + space;
    let extra = delx / tbl.column_count as f64;
    let plus = i64::from(round(delx - extra * tbl.column_count as f64));
    for (i, width) in (0i64..).zip(&mut tbl.widths) {
        let delx = *width + extra + f64::from(u8::from(i < plus));
        *width = x;
        x += delx + space;
    }
    let mut y = pos.ur.y - border - space;
    let extra = dely / tbl.row_count as f64;
    let plus = i64::from(round(dely - extra * tbl.row_count as f64));
    for (i, height) in (0i64..).zip(&mut tbl.heights) {
        let dely = *height + extra + f64::from(u8::from(i < plus));
        *height = y;
        y -= dely + space;
    }

    for cp in &mut tbl.cells {
        let (col, row) = (usize::from(cp.col), usize::from(cp.row));
        let (col_end, row_end) = (col + usize::from(cp.colspan), row + usize::from(cp.rowspan));
        let mut mask = 0;
        if col == 0 {
            mask |= LEFT;
        }
        if row == 0 {
            mask |= TOP;
        }
        if col_end == tbl.column_count {
            mask |= RIGHT;
        }
        if row_end == tbl.row_count {
            mask |= BOTTOM;
        }
        let cbox = Boxf {
            ll: pointf(tbl.widths[col], tbl.heights[row_end] + space),
            ur: pointf(tbl.widths[col_end] - space, tbl.heights[row]),
        };
        pos_html_cell(cp, cbox, sides & mask, tbl.data.pencolor.as_deref());
    }
    tbl.data.sides = sides;
    tbl.data.boxf = pos;
}

fn port_to_tbl<'a>(tp: &'a HtmlTable, id: &[u8]) -> Option<&'a HtmlData> {
    let has_port = |data: &HtmlData| {
        data.port
            .as_ref()
            .is_some_and(|port| port.as_bytes().eq_ignore_ascii_case(id))
    };
    if has_port(&tp.data) {
        return Some(&tp.data);
    }
    tp.cells.iter().find_map(|cp| match &cp.child {
        _ if has_port(&cp.data) => Some(&cp.data),
        HtmlChild::Table(tbl) => port_to_tbl(tbl, id),
        _ => None,
    })
}

/// The box of the table or cell with this port, and the sides of the node that it touches.
pub(crate) fn html_port(label: &HtmlLabel, pname: &[u8]) -> Option<(Boxf, u8)> {
    let HtmlLabel::Table(tbl) = label else {
        return None;
    };
    port_to_tbl(tbl, pname).map(|data| (data.boxf, data.sides))
}

/// "htmlenv_t" while drawing.
struct EmitEnv<'a> {
    pos: Pointf,
    fonts: FontEnv,
    imgscale: &'a str,
}

impl EmitEnv<'_> {
    fn place(&self, b: Boxf) -> Boxf {
        Boxf {
            ll: pointf(b.ll.x + self.pos.x, b.ll.y + self.pos.y),
            ur: pointf(b.ur.x + self.pos.x, b.ur.y + self.pos.y),
        }
    }
}

fn emit_html_txt(job: &mut Drawing, tp: &HtmlText, env: &EmitEnv) {
    let halfwidth_x = (tp.boxf.ur.x - tp.boxf.ll.x) / 2.0;
    let center_x = env.pos.x + (tp.boxf.ur.x + tp.boxf.ll.x) / 2.0;
    let center_y = env.pos.y + (tp.boxf.ur.y + tp.boxf.ll.y) / 2.0;
    let left_x = center_x - halfwidth_x;
    let right_x = center_x + halfwidth_x;
    let mut y = center_y + (tp.boxf.ur.y - tp.boxf.ll.y) / 2.0;
    for span in &tp.spans {
        let mut x = match span.just {
            b'l' => left_x,
            b'r' => right_x - span.size,
            _ => center_x - span.size / 2.0,
        };
        y -= span.lfsize;
        for ti in &span.items {
            let tf = env.fonts.resolve(&ti.font);
            job.set_pencolor(tf.color.as_deref().unwrap_or(DEFAULT_COLOR));
            job.textspan(DrawText {
                p: pointf(x, y),
                just: b'l',
                text: ti.str.clone(),
                font: Arc::new(tf),
                width: ti.size.x,
                yoffset_centerline: if tp.simple {
                    ti.yoffset_centerline
                } else {
                    1.0
                },
            });
            x += ti.size.x;
        }
    }
}

/// The corners LL, LR, UR, UL of the box, moved inwards by half of a border wider than 1.
fn mk_pts(b: Boxf, border: u8) -> [Pointf; 4] {
    let (mut ll, mut ur) = (b.ll, b.ur);
    if border > 1 {
        let delta = f64::from(border) / 2.0;
        ll.x += delta;
        ll.y += delta;
        ur.x -= delta;
        ur.y -= delta;
    }
    [ll, pointf(ur.x, ll.y), ur, pointf(ll.x, ur.y)]
}

const ROUNDED: PolygonStyle = PolygonStyle {
    rounded: true,
    ..NO_STYLE
};

fn do_border(job: &mut Drawing, dp: &HtmlData, b: Boxf) {
    job.set_pencolor(dp.pencolor.as_deref().unwrap_or(DEFAULT_COLOR));
    if dp.style.dashed {
        job.set_style(vec!["dashed".to_owned()]);
    } else if dp.style.dotted {
        job.set_style(vec!["dotted".to_owned()]);
    } else {
        job.set_default_style();
    }
    job.set_penwidth(f64::from(dp.border));

    let af = mk_pts(b, dp.border);
    let sides = dp.flags & BORDER_MASK;
    if dp.style.rounded {
        round_corners(job, &af, ROUNDED, Fill::None);
        return;
    }
    if sides == 0 {
        job.draw_box(
            Boxf {
                ll: af[0],
                ur: af[2],
            },
            Fill::None,
        );
        return;
    }
    // side "i" goes from corner "i" to the next one
    const SIDES: [u16; 4] = [BORDER_BOTTOM, BORDER_RIGHT, BORDER_TOP, BORDER_LEFT];
    let has_side = |i: usize| sides & SIDES[i % 4] != 0;
    let mut starts: Vec<usize> = (0..4)
        .filter(|&i| has_side(i) && !has_side(i + 3))
        .collect();
    if sides == BORDER_LEFT | BORDER_RIGHT {
        starts.reverse();
    }
    for start in starts {
        let count = (0..4).take_while(|&i| has_side(start + i)).count();
        let points: Vec<Pointf> = (0..=count).map(|i| af[(start + i) % 4]).collect();
        job.polyline(&points);
    }
}

fn set_fill(job: &mut Drawing, color: &str, angle: i32, style: HtmlStyle) -> Fill {
    let filled = if let Some(stop) = find_stop_color(color) {
        job.set_fillcolor(&stop.start);
        job.set_gradient(&stop, angle);
        if style.radial {
            Fill::Radial
        } else {
            Fill::Linear
        }
    } else {
        job.set_fillcolor(color);
        Fill::Solid
    };
    job.set_pencolor("transparent");
    filled
}

fn emit_background(job: &mut Drawing, data: &HtmlData, pts: Boxf) {
    let Some(bgcolor) = &data.bgcolor else {
        return;
    };
    let filled = set_fill(job, bgcolor, data.gradientangle, data.style);
    if data.style.rounded {
        round_corners(job, &mk_pts(pts, data.border), ROUNDED, filled);
    } else {
        job.draw_box(pts, filled);
    }
}

/// Lines between adjacent cells, up to the border of the table.
fn emit_html_rules(
    job: &mut Drawing,
    cp: &HtmlCell,
    parent: &HtmlTable,
    env: &EmitEnv,
    next_row: Option<u16>,
) {
    let color = parent.data.pencolor.as_deref().unwrap_or(DEFAULT_COLOR);
    job.set_fillcolor(color);
    job.set_pencolor(color);
    let pts = env.place(cp.data.boxf);
    // whole numbers, as in the original
    let half_space = f64::from(parent.data.space / 2);
    let space = f64::from(parent.data.space);
    let border_base = f64::from(i32::from(parent.data.border) + i32::from(parent.data.space / 2));
    let col_end = usize::from(cp.col) + usize::from(cp.colspan);
    let row_end = usize::from(cp.row) + usize::from(cp.rowspan);
    let mut do_side = |p: Pointf, wd: f64, ht: f64| {
        let ur = pointf(p.x + wd, p.y + ht);
        job.draw_box(Boxf { ll: p, ur }, Fill::Solid);
    };
    if cp.vruled && col_end < parent.column_count {
        let (base, y) = if cp.row == 0 {
            (border_base, pts.ll.y - half_space)
        } else if row_end == parent.row_count {
            (border_base, pts.ll.y - half_space - border_base)
        } else {
            (0.0, pts.ll.y - half_space)
        };
        let rule_length = base + pts.ur.y - pts.ll.y + space;
        do_side(pointf(pts.ur.x + half_space, y), 0.0, rule_length);
    }
    if cp.hruled && row_end < parent.row_count {
        let to_end = || parent.data.boxf.ur.x + env.pos.x - (pts.ur.x + half_space);
        let is_incomplete = next_row.is_some_and(|row| row != cp.row);
        let (base, x) = if cp.col == 0 {
            let base = if col_end == parent.column_count {
                border_base * 2.0
            } else if is_incomplete {
                border_base + to_end()
            } else {
                border_base
            };
            (base, pts.ll.x - border_base - half_space)
        } else if col_end == parent.column_count {
            (border_base, pts.ll.x - half_space)
        } else if is_incomplete {
            (to_end(), pts.ll.x - half_space)
        } else {
            (0.0, pts.ll.x - half_space)
        };
        let rule_length = base + pts.ur.x - pts.ll.x + space;
        do_side(pointf(x, pts.ll.y - half_space), rule_length, 0.0);
    }
}

/// "initAnchor": the step that ends the anchor, when the table or cell has one.
fn begin_anchor(job: &mut Drawing, data: &HtmlData) -> Option<DrawOp> {
    let given = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
    let anchor = Anchor {
        url: given(&data.href),
        tooltip: given(&data.title),
        target: given(&data.target),
    };
    (anchor.url.is_some() || anchor.tooltip.is_some()).then(|| {
        job.ops.push(DrawOp::BeginAnchor(anchor));
        DrawOp::EndAnchor
    })
}

fn emit_html_tbl(job: &mut Drawing, tbl: &HtmlTable, env: &mut EmitEnv) {
    if let Some(font) = &tbl.font {
        env.fonts.push_font_info(font);
    }
    let anchor = begin_anchor(job, &tbl.data);
    if !tbl.data.style.invisible {
        let pts = env.place(tbl.data.boxf);
        emit_background(job, &tbl.data, pts);
        job.set_penwidth(1.0);
        for (i, cp) in tbl.cells.iter().enumerate() {
            if cp.hruled || cp.vruled {
                let next_row = tbl.cells.get(i + 1).map(|next| next.row);
                emit_html_rules(job, cp, tbl, env, next_row);
            }
        }
        if tbl.data.border != 0 {
            do_border(job, &tbl.data, pts);
        }
        for cp in &tbl.cells {
            emit_html_cell(job, cp, env);
        }
    }
    job.ops.extend(anchor);
    if tbl.font.is_some() {
        env.fonts.pop_font_info();
    }
}

fn emit_html_img(job: &mut Drawing, cp: &HtmlImage, env: &EmitEnv) {
    let bb = env.place(cp.boxf);
    let a = [
        bb.ur,
        pointf(bb.ll.x, bb.ur.y),
        bb.ll,
        pointf(bb.ur.x, bb.ll.y),
    ];
    let src = cp.src.as_deref().unwrap_or_default();
    job.usershape(src, &a, cp.scale.as_deref().unwrap_or(env.imgscale), "mc");
}

fn emit_html_cell(job: &mut Drawing, cp: &HtmlCell, env: &mut EmitEnv) {
    if cp.data.style.invisible {
        return;
    }
    let anchor = begin_anchor(job, &cp.data);
    let pts = env.place(cp.data.boxf);
    emit_background(job, &cp.data, pts);
    if cp.data.border != 0 {
        do_border(job, &cp.data, pts);
    }
    match &cp.child {
        HtmlChild::Table(tbl) => emit_html_tbl(job, tbl, env),
        HtmlChild::Image(img) => emit_html_img(job, img, env),
        HtmlChild::Text(txt) => emit_html_txt(job, txt, env),
    }
    job.ops.extend(anchor);
}

fn height_of_lbl(lp: &HtmlLabel) -> f64 {
    let b = match lp {
        HtmlLabel::Table(tbl) => tbl.data.boxf,
        HtmlLabel::Text(txt) => txt.boxf,
    };
    b.ur.y - b.ll.y
}

pub(crate) fn emit_html_label(
    job: &mut Drawing,
    lp: &HtmlLabel,
    tp: &TextLabel,
    mut pos: Pointf,
    imagescale: Option<&str>,
) {
    match tp.valign {
        b't' => pos.y = pos.y + (tp.space.y - height_of_lbl(lp)) / 2.0 - 1.0,
        b'b' => pos.y = pos.y - (tp.space.y - height_of_lbl(lp)) / 2.0 - 1.0,
        _ => {}
    }
    let mut env = EmitEnv {
        pos,
        fonts: FontEnv::new(tp),
        imgscale: imagescale
            .filter(|scale| !scale.is_empty())
            .unwrap_or("false"),
    };
    match lp {
        HtmlLabel::Table(tbl) => {
            job.set_default_style();
            job.set_pencolor(tbl.data.pencolor.as_deref().unwrap_or(DEFAULT_COLOR));
            emit_html_tbl(job, tbl, &mut env);
        }
        HtmlLabel::Text(txt) => emit_html_txt(job, txt, &env),
    }
}
