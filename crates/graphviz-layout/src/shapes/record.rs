/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/shapes.c.: records, a rudimentary table formatter.

use super::corners::round_corners;
use super::draw::{Drawing, Fill};
use super::geom::{
    Boxf, Pointf, add_pointf, between, ccwrotatepf, flip_rec_boxf, fmax, inch2ps, inside,
    mid_pointf, pointf, ps2inch, sub_pointf, to_int,
};
use super::poly::{
    add_record_margin, find_fill, has_special_corners, pen_color, set_node_fill, stylenode,
};
use super::utils::{Attrs, agget, cstr, late_mapbool, lossy};
use super::{BuiltInfo, InsideContext, NodeEnv, NodeShape, NodeView, RecordField};
use crate::label::{FontInfo, LabelKind, LabelObject, emit_label, encode, make_label};
use crate::model::{BOTTOM, Field, LEFT, Port, RIGHT, TOP, TextLabel};

const HASTEXT: u8 = 1;
const HASPORT: u8 = 2;
const HASTABLE: u8 = 4;
const INTEXT: u8 = 8;
const INPORT: u8 = 16;

/// The original has no limit but its stack. At this depth the functions that call themselves take less than 256 KiB, half of
/// the smallest stacks of threads (512 KiB on macOS).
const MAX_DEPTH: usize = 128;

const ALL_SIDES: u8 = BOTTOM | RIGHT | TOP | LEFT;

fn is_ctrl(c: u8) -> bool {
    matches!(c, b'{' | b'}' | b'|' | b'<' | b'>')
}

/// A record label with errors.
struct BadLabel;

struct RecordParser<'a> {
    env: &'a NodeEnv<'a>,
    obj: LabelObject<'a>,
    font: FontInfo,
    html: bool,
    text: &'a [u8],
    /// Position in the label, "reclblp".
    at: usize,
    /// Text and port of the current field. The original also has them in one buffer, where characters outside ASCII in
    /// a port overwrite it.
    buf: Vec<u8>,
}

impl RecordParser<'_> {
    fn peek(&self, ahead: usize) -> u8 {
        self.text.get(self.at + ahead).copied().unwrap_or(0)
    }

    fn put(&mut self, at: &mut usize, c: u8) {
        if *at >= self.buf.len() {
            self.buf.resize(*at + 1, 0);
        }
        self.buf[*at] = c;
        *at += 1;
    }

    fn is_space_before(&self, at: usize) -> bool {
        at > 0 && self.buf.get(at - 1) == Some(&b' ')
    }

    /// The text up to "end" without a trailing space, unless that is a hard one.
    fn read_buf(&self, mut end: usize, hard_space: Option<usize>) -> Vec<u8> {
        if end > 1 && Some(end - 1) != hard_space && self.is_space_before(end) {
            end -= 1;
        }
        cstr(&self.buf[..end]).to_vec()
    }

    fn make_field_label(&self, text: &[u8]) -> TextLabel {
        let kind = if self.html {
            LabelKind::Html
        } else {
            LabelKind::Plain
        };
        make_label(&self.env.label, &self.obj, text, kind, &self.font)
    }

    /// "parse_reclbl": reads fields up to the "}" that ends them, or to the end of the label at depth 0.
    fn parse(&mut self, lr: bool, depth: usize) -> Result<RecordField, BadLabel> {
        if depth > MAX_DEPTH {
            return Err(BadLabel);
        }
        let mut rv = RecordField {
            lr,
            ..RecordField::default()
        };
        let mut mode = 0;
        let mut port: Option<Vec<u8>> = None;
        let (mut tsp, mut psp) = (0, 0);
        // positions of the last hard space; the start counts as one
        let (mut hstsp, mut hspsp) = (Some(0), Some(0));
        // stays set after the first hard space, as in the original
        let mut ishardspace = false;
        loop {
            let c = self.peek(0);
            if c != 0 && c < b' ' {
                self.at += 1;
                continue;
            }
            match c {
                b'<' if mode & (HASTABLE | HASPORT) != 0 => return Err(BadLabel),
                b'<' if !self.html => {
                    mode |= HASPORT | INPORT;
                    self.at += 1;
                    psp = 0;
                    hspsp = Some(0);
                    continue;
                }
                b'>' if !self.html => {
                    if mode & INPORT == 0 {
                        return Err(BadLabel);
                    }
                    port = Some(self.read_buf(psp, hspsp));
                    // the end of the port also ends the text in the buffer
                    let mut end = port.as_ref().map_or(0, Vec::len);
                    self.put(&mut end, 0);
                    mode &= !INPORT;
                    self.at += 1;
                    continue;
                }
                b'{' => {
                    self.at += 1;
                    if mode != 0 || self.peek(0) == 0 {
                        return Err(BadLabel);
                    }
                    mode = HASTABLE;
                    rv.fields.push(self.parse(!lr, depth + 1)?);
                    continue;
                }
                b'}' | b'|' | 0 => {
                    if (c == 0 && depth > 0) || mode & INPORT != 0 {
                        return Err(BadLabel);
                    }
                    if mode & HASTABLE == 0 {
                        if mode & HASTEXT == 0 {
                            self.put(&mut tsp, b' ');
                        }
                        let text = self.read_buf(tsp, hstsp);
                        rv.fields.push(RecordField {
                            id: port.take(),
                            lp: Some(self.make_field_label(&text)),
                            lr: true,
                            ..RecordField::default()
                        });
                        tsp = 0;
                        hstsp = Some(0);
                    }
                    if c == 0 {
                        return Ok(rv);
                    }
                    self.at += 1;
                    if c == b'}' {
                        return Ok(rv);
                    }
                    mode = 0;
                    continue;
                }
                b'\\' if self.peek(1) != 0 => {
                    let next = self.peek(1);
                    if next == b' ' && !self.html {
                        ishardspace = true;
                    } else if !is_ctrl(next) {
                        self.put(&mut tsp, b'\\');
                        mode |= INTEXT | HASTEXT;
                    }
                    self.at += 1;
                }
                _ => {}
            }

            let c = self.peek(0);
            let is_space = c == b' ';
            if mode & HASTABLE != 0 && !is_space {
                return Err(BadLabel);
            }
            if mode & (INTEXT | INPORT) == 0 && !is_space {
                mode |= INTEXT | HASTEXT;
            }
            if mode & INTEXT != 0 {
                let skips = is_space && !ishardspace && self.is_space_before(tsp) && !self.html;
                if !skips {
                    self.put(&mut tsp, c);
                }
                if ishardspace {
                    hstsp = tsp.checked_sub(1);
                }
            } else if mode & INPORT != 0 {
                let skips = is_space && !ishardspace && (psp == 0 || self.is_space_before(psp));
                if !skips {
                    self.put(&mut psp, c);
                }
                if ishardspace {
                    hspsp = psp.checked_sub(1);
                }
            }
            self.at += 1;
            while self.peek(0) & 0xc0 == 0x80 {
                let c = self.peek(0);
                self.put(&mut tsp, c);
                self.at += 1;
            }
        }
    }
}

fn size_reclbl(attrs: &dyn Attrs, f: &mut RecordField) -> Pointf {
    f.size = if let Some(lp) = &f.lp {
        let dimen = lp.dimen;
        if dimen.x > 0.0 || dimen.y > 0.0 {
            add_record_margin(attrs, dimen)
        } else {
            dimen
        }
    } else {
        let lr = f.lr;
        f.fields.iter_mut().fold(Pointf::default(), |d, field| {
            let d0 = size_reclbl(attrs, field);
            if lr {
                pointf(d.x + d0.x, fmax(d.y, d0.y))
            } else {
                pointf(fmax(d.x, d0.x), d.y + d0.y)
            }
        })
    };
    f.size
}

fn resize_reclbl(f: &mut RecordField, sz: Pointf, justify: bool) {
    let d = sub_pointf(sz, f.size);
    f.size = sz;
    if let Some(lp) = f.lp.as_mut().filter(|_| justify) {
        lp.space.x += d.x;
        lp.space.y += d.y;
    }
    if f.fields.is_empty() {
        return;
    }
    let inc = (if f.lr { d.x } else { d.y }) / f.fields.len() as f64;
    let whole = |i: usize| to_int(i as f64 * inc);
    for (i, sf) in f.fields.iter_mut().enumerate() {
        let amt = f64::from(whole(i + 1).wrapping_sub(whole(i)));
        let newsz = if f.lr {
            pointf(sf.size.x + amt, sz.y)
        } else {
            pointf(sz.x, sf.size.y + amt)
        };
        resize_reclbl(sf, newsz, justify);
    }
}

/// Positions the fields; "sides" are the sides of the record that this field touches.
fn pos_reclbl(f: &mut RecordField, mut ul: Pointf, sides: u8) {
    f.sides = sides;
    f.b = Boxf {
        ll: pointf(ul.x, ul.y - f.size.y),
        ur: pointf(ul.x + f.size.x, ul.y),
    };
    let last = f.fields.len().saturating_sub(1);
    let (across, first_side, last_side) = if f.lr {
        (TOP | BOTTOM, LEFT, RIGHT)
    } else {
        (LEFT | RIGHT, TOP, BOTTOM)
    };
    for (i, field) in f.fields.iter_mut().enumerate() {
        let mut mask = across;
        if i == 0 {
            mask |= first_side;
        }
        if i == last {
            mask |= last_side;
        }
        pos_reclbl(field, ul, sides & mask);
        if f.lr {
            ul.x += field.size.x;
        } else {
            ul.y -= field.size.y;
        }
    }
}

pub(super) fn record_init(env: &NodeEnv, attrs: &dyn Attrs, node: &mut NodeShape, name: &[u8]) {
    let lp = &node.label;
    let text = agget(attrs, "label").unwrap_or(b"\\N").to_vec();
    let own_label = encode(&env.label, &text);
    let mut parser = RecordParser {
        env,
        obj: LabelObject::Node {
            graph: env.graph_name,
            name,
            label: Some(&own_label),
        },
        font: FontInfo {
            fontsize: lp.fontsize,
            fontname: lp.fontname.as_str().to_owned(),
            fontcolor: lp.fontcolor.as_str().to_owned(),
            pencolor: super::get_pen_color(attrs),
        },
        html: node.html,
        text: &text,
        at: 0,
        buf: Vec::new(),
    };
    let lr = !env.realflip;
    let mut info = parser.parse(lr, 0).unwrap_or_else(|BadLabel| {
        parser.text = b"\\N";
        parser.at = 0;
        parser.parse(lr, 0).unwrap_or_default()
    });
    size_reclbl(attrs, &mut info);
    let mut sz = pointf(inch2ps(node.width), inch2ps(node.height));
    if !late_mapbool(attrs, "fixedsize") {
        sz.x = fmax(info.size.x, sz.x);
        sz.y = fmax(info.size.y, sz.y);
    }
    resize_reclbl(&mut info, sz, !late_mapbool(attrs, "nojustify"));
    pos_reclbl(&mut info, pointf(-sz.x / 2., sz.y / 2.), ALL_SIDES);
    node.width = ps2inch(info.size.x);
    // +1 against differences in rounding between layout and rendering
    node.height = ps2inch(info.size.y + 1.0);
    // the original leaves these at 0
    node.outline_width = 0.0;
    node.outline_height = 0.0;
    node.info = BuiltInfo::Record(info);
}

pub(super) fn map_rec_port<'a>(f: &'a Field, str: &[u8]) -> Option<&'a Field> {
    if f.id.as_ref().is_some_and(|id| id.as_bytes() == str) {
        return Some(f);
    }
    f.fld.iter().find_map(|field| map_rec_port(field, str))
}

/// Takes an Mrecord for a rectangle too, as the original does.
pub(super) fn record_inside(n: &NodeView, info: &Field, ctxt: &InsideContext, p: Pointf) -> bool {
    let p = ccwrotatepf(p, 90 * n.rankdir);
    let bbox = ctxt.bp.unwrap_or(info.b);
    let extension = pointf(n.penwidth / 2.0, n.penwidth / 2.0);
    inside(
        p,
        Boxf {
            ll: sub_pointf(bbox.ll, extension),
            ur: add_pointf(bbox.ur, extension),
        },
    )
}

/// The box from the port to the border of the node, and the side it leads to; 0 without a port.
pub(super) fn record_path(
    n: &NodeView,
    info: &Field,
    prt: &Port,
    side: i32,
) -> (i32, Option<Boxf>) {
    if !prt.defined {
        return (0, None);
    }
    let is_flipped = n.rankdir & 1 != 0;
    let top = n.coord.y + n.ht / 2.0;
    let path = info.fld.iter().find_map(|field| {
        let b = field.b;
        let (ls, rs) = if is_flipped {
            (b.ll.y, b.ur.y)
        } else {
            (b.ll.x, b.ur.x)
        };
        if !between(ls, prt.p.x, rs) {
            return None;
        }
        let mut rv = if is_flipped {
            flip_rec_boxf(b, n.coord)
        } else {
            Boxf {
                ll: pointf(n.coord.x + ls, n.coord.y - n.ht / 2.0),
                ur: pointf(n.coord.x + rs, 0.0),
            }
        };
        rv.ur.y = top;
        Some(rv)
    });
    // C returns the side also when no field is below or above the port, which "samehead" can place beside the node. The
    // number of boxes then stays uninitialised, mostly 0, as here.
    (side, path)
}

fn gen_fields(job: &mut Drawing, n: &NodeView, f: &Field, attrs: &dyn Attrs) {
    if let Some(lp) = f.lp {
        let pos = add_pointf(mid_pointf(f.b.ll, f.b.ur), n.coord);
        let imagescale = agget(attrs, "imagescale").map(lossy);
        emit_label(job, &n.gv[lp], pos, imagescale.as_deref());
        pen_color(job, attrs);
    }
    for (i, field) in f.fld.iter().enumerate() {
        if i > 0 {
            let b = field.b;
            let af = if f.lr {
                [b.ll, pointf(b.ll.x, b.ur.y)]
            } else {
                [pointf(b.ll.x, b.ur.y), b.ur]
            };
            job.polyline(&af.map(|p| add_pointf(p, n.coord)));
        }
        gen_fields(job, n, field, attrs);
    }
}

pub(super) fn record_gencode(job: &mut Drawing, n: &NodeView, info: &Field, attrs: &dyn Attrs) {
    let bf = Boxf {
        ll: add_pointf(info.b.ll, n.coord),
        ur: add_pointf(info.b.ur, n.coord),
    };
    let mut style = stylenode(job, attrs, None);
    pen_color(job, attrs);
    let filled = if style.filled {
        set_node_fill(job, attrs, style, &find_fill(attrs))
    } else {
        Fill::None
    };
    if n.shape.name.as_str() == "Mrecord" {
        style.rounded = true;
    }
    if has_special_corners(style) {
        let af = [
            bf.ll,
            pointf(bf.ur.x, bf.ll.y),
            bf.ur,
            pointf(bf.ll.x, bf.ur.y),
        ];
        round_corners(job, &af, style, filled);
    } else {
        job.draw_box(bf, filled);
    }
    gen_fields(job, n, info, attrs);
}
