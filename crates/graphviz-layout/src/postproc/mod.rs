/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/postproc.c: places the labels that are left, then turns and moves the drawing.
//!
//! Left out: the PostScript of `showboxes`.

#[cfg(test)]
mod tests;

use crate::graph::{AttrKind, Gv, GvResult};
use crate::model::*;
use crate::route::{edge_midpoint, getsplinepoints};
use crate::shapes::geom::ccwrotatepf;
use crate::shapes::{gv_nodesize, pad, update_bb};
use crate::xlabels::{LabelParams, Object, Xlabel, place_labels};

/// How the finished drawing is turned and moved.
struct Mapping {
    rankdir: i32,
    offset: Pointf,
}

impl Mapping {
    fn map_point(&self, p: Pointf) -> Pointf {
        let p = ccwrotatepf(p, self.rankdir * 90);
        Pointf::new(p.x - self.offset.x, p.y - self.offset.y)
    }

    fn map_label(&self, gv: &mut Gv, l: Option<LabelId>) {
        if let Some(l) = l {
            gv[l].pos = self.map_point(gv[l].pos);
        }
    }

    fn map_edge(&self, gv: &mut Gv, e: EdgeId) {
        let is_lost = gv[e].spl.is_none();
        if is_lost {
            if !gv.concentrate && gv[e].edge_type != IGNORED {
                let names =
                    [gv.agtail(e), gv.aghead(e)].map(|n| gv.agnameof(n).as_str().to_owned());
                gv.warn(format!("lost {} {} edge", names[0], names[1]));
            }
            return;
        }
        let info = &mut gv[e];
        for bz in info.spl.iter_mut().flat_map(|spl| &mut spl.list) {
            for p in &mut bz.list {
                *p = self.map_point(*p);
            }
            if bz.sflag != 0 {
                bz.sp = self.map_point(bz.sp);
            }
            if bz.eflag != 0 {
                bz.ep = self.map_point(bz.ep);
            }
        }
        for l in [info.label, info.xlabel, info.head_label, info.tail_label] {
            self.map_label(gv, l);
        }
    }

    fn translate_bb(&self, gv: &mut Gv, g: GraphId) {
        let Boxf { ll, ur } = gv[g].bb;
        let (ll, ur) = if self.rankdir == RANKDIR_LR || self.rankdir == RANKDIR_BT {
            (Pointf::new(ll.x, ur.y), Pointf::new(ur.x, ll.y))
        } else {
            (ll, ur)
        };
        gv[g].bb = Boxf {
            ll: self.map_point(ll),
            ur: self.map_point(ur),
        };
        let label = gv[g].label;
        self.map_label(gv, label);
        for cl in gv[g].clust.clone() {
            self.translate_bb(gv, cl);
        }
    }

    /// Translate and/or rotate nodes, spline points, and bbox info if necessary. Also, if the drawing is turned, reset lw, rw,
    /// and ht of nodes to correct value.
    fn translate_drawing(&self, gv: &mut Gv, g: GraphId) {
        let is_moved = self.offset.x != 0.0 || self.offset.y != 0.0;
        if !is_moved && self.rankdir == 0 {
            return;
        }
        for v in gv.agnodes(g) {
            if self.rankdir != 0 {
                gv_nodesize(gv, v, false);
            }
            gv[v].coord = self.map_point(gv[v].coord);
            let xlabel = gv[v].xlabel;
            self.map_label(gv, xlabel);
            if gv.state == GVSPLINES {
                for e in gv.agoutedges(g, v) {
                    self.map_edge(gv, e);
                }
            }
        }
        self.translate_bb(gv, g);
    }
}

fn set_label(gv: &mut Gv, l: LabelId, pos: Pointf) {
    gv[l].pos = pos;
    gv[l].set = true;
}

/// Set position of root graph label.
/// Note that at this point, after translate_drawing, a flipped drawing has been transposed, so we don't have to worry about
/// switching x and y.
fn place_root_label(gv: &mut Gv, g: GraphId, l: LabelId, d: Pointf) {
    let (bb, label_pos) = (gv[g].bb, gv[g].label_pos);
    let x = if label_pos & LABEL_AT_RIGHT != 0 {
        bb.ur.x - d.x / 2.0
    } else if label_pos & LABEL_AT_LEFT != 0 {
        bb.ll.x + d.x / 2.0
    } else {
        (bb.ll.x + bb.ur.x) / 2.0
    };
    let y = if label_pos & LABEL_AT_TOP != 0 {
        bb.ur.y - d.y / 2.0
    } else {
        bb.ll.y + d.y / 2.0
    };
    set_label(gv, l, Pointf::new(x, y));
}

/// `edgeTailpoint` and `edgeHeadpoint`
fn edge_end(gv: &mut Gv, e: EdgeId, at_head: bool) -> Pointf {
    let Some(owner) = getsplinepoints(gv, e) else {
        return Pointf::default();
    };
    let spl = gv[owner].spl.as_deref();
    let end = if at_head {
        spl.and_then(|spl| spl.list.last()).and_then(|bez| {
            if bez.eflag != 0 {
                Some(bez.ep)
            } else {
                bez.list.last().copied()
            }
        })
    } else {
        spl.and_then(|spl| spl.list.first()).and_then(|bez| {
            if bez.sflag != 0 {
                Some(bez.sp)
            } else {
                bez.list.first().copied()
            }
        })
    };
    end.unwrap_or_default()
}

/// The objects around which labels are placed.
struct Obstacles {
    flip: bool,
    objs: Vec<Object>,
    bb: Boxf,
}

impl Obstacles {
    fn turn(&self, size: Pointf) -> Pointf {
        if self.flip { size.exch_xy() } else { size }
    }

    /// Adds an object by its centre and adjusts the bounding box.
    fn add(&mut self, centre: Pointf, sz: Pointf) {
        let pos = Pointf::new(centre.x - sz.x / 2.0, centre.y - sz.y / 2.0);
        let bb = &mut self.bb;
        bb.ll = Pointf::new(c_min(bb.ll.x, pos.x), c_min(bb.ll.y, pos.y));
        bb.ur = Pointf::new(c_max(bb.ur.x, pos.x + sz.x), c_max(bb.ur.y, pos.y + sz.y));
        self.objs.push(Object { pos, sz, lbl: None });
    }

    /// `addLabelObj`: set up obstacle object based on set external label. This includes dot edge labels.
    fn add_label(&mut self, lp: &TextLabel) {
        self.add(lp.pos, self.turn(lp.dimen));
    }

    fn xlabel(&self, gv: &Gv, l: LabelId) -> Option<Xlabel> {
        Some(Xlabel {
            sz: self.turn(gv[l].dimen),
            lbl: Some(l),
            ..Xlabel::default()
        })
    }

    fn add_node(&mut self, gv: &Gv, n: NodeId) {
        let info = &gv[n];
        self.add(
            info.coord,
            self.turn(Pointf::new(inch2ps(info.width), inch2ps(info.height))),
        );
        let Some(l) = info.xlabel else { return };
        if gv[l].set {
            self.add_label(&gv[l]);
            return;
        }
        let xlabel = self.xlabel(gv, l);
        if let Some(node) = self.objs.last_mut() {
            node.lbl = xlabel;
        }
    }

    fn add_cluster_labels(&mut self, gv: &Gv, g: GraphId) {
        for &cl in &gv[g].clust {
            self.add_cluster_labels(gv, cl);
        }
        if let Some(l) = gv[g].label.filter(|&l| g != gv.agroot(g) && gv[l].set) {
            self.add_label(&gv[l]);
        }
    }
}

/// Adds the labels of an edge. A label without a position on an edge without a spline ends it, also for the labels after it;
/// `missed` counts those that would still get an object.
fn add_edge_labels(
    gv: &mut Gv,
    gp: GraphId,
    ep: EdgeId,
    obstacles: &mut Obstacles,
    missed: &mut usize,
) -> GvResult<()> {
    let info = &gv[ep];
    let have_edge = gv[gp].edge_type() != EDGETYPE_NONE && info.spl.is_some();
    let labels = [
        (info.label, "label"),
        (info.tail_label, "tail label"),
        (info.head_label, "head label"),
        (info.xlabel, "xlabel"),
    ];
    for (i, &(label, what)) in labels.iter().enumerate() {
        let Some(l) = label else { continue };
        if gv[l].set {
            obstacles.add_label(&gv[l]);
            continue;
        }
        if !have_edge {
            let message = format!("no position for edge with {what} {}", gv[l].text);
            gv.warn(message);
            *missed += labels[i + 1..]
                .iter()
                .filter(|(label, _)| label.is_some_and(|l| gv[l].set))
                .count();
            return Ok(());
        }
        let pos = match i {
            1 => edge_end(gv, ep, false),
            2 => edge_end(gv, ep, true),
            _ => edge_midpoint(gv, gp, ep)?,
        };
        let lbl = obstacles.xlabel(gv, l);
        obstacles.objs.push(Object {
            pos,
            sz: Pointf::default(),
            lbl,
        });
    }
    Ok(())
}

/// Whether some node or edge has a label that still needs a position and can get one.
fn has_unset_labels(gv: &Gv, gp: GraphId) -> bool {
    let is_unset = |l: Option<LabelId>| l.is_some_and(|l| !gv[l].set);
    let has_edges = gv[gp].edge_type() != EDGETYPE_NONE;
    gv.agnodes(gp).into_iter().any(|np| {
        is_unset(gv[np].xlabel)
            || has_edges
                && gv.agoutedges(gp, np).into_iter().any(|ep| {
                    let info = &gv[ep];
                    let labels = [info.label, info.xlabel, info.head_label, info.tail_label];
                    info.spl.is_some() && labels.into_iter().any(is_unset)
                })
    })
}

/// position xlabels and any unpositioned edge labels using a map placement algorithm to avoid overlap
fn add_xlabels(gv: &mut Gv, gp: GraphId, flip: bool) -> GvResult<()> {
    let has_labels = gv[gp].has_labels;
    let has_external = has_labels & (NODE_XLABEL | EDGE_XLABEL | TAIL_LABEL | HEAD_LABEL) != 0;
    let has_open_edge_labels = has_labels & EDGE_LABEL != 0 && !gv.edge_labels_done;
    if !(has_external || has_open_edge_labels) || !has_unset_labels(gv, gp) {
        return Ok(());
    }

    let nothing = Boxf {
        ll: Pointf::new(f64::MAX, f64::MAX),
        ur: Pointf::new(-f64::MAX, -f64::MAX),
    };
    let mut obstacles = Obstacles {
        flip,
        objs: Vec::new(),
        bb: nothing,
    };
    let mut missed = 0;
    for np in gv.agnodes(gp) {
        obstacles.add_node(gv, np);
        for ep in gv.agoutedges(gp, np) {
            add_edge_labels(gv, gp, ep, &mut obstacles, &mut missed)?;
        }
    }
    if has_labels & GRAPH_LABEL != 0 {
        obstacles.add_cluster_labels(gv, gp);
    }
    let Obstacles { mut objs, bb, .. } = obstacles;
    // C has counted objects for all labels, and those it did not fill are points at the origin
    objs.extend(std::iter::repeat_n(Object::default(), missed));

    let force = gv.late_bool(gp, gv.agfindattr(gp, AttrKind::Graph, "forcelabels"), true);
    place_labels(&mut objs, &LabelParams { bb, force }, &|| gv.poll())?;
    let labels: Vec<Xlabel> = objs.into_iter().filter_map(|obj| obj.lbl).collect();
    let mut cnt = 0;
    for xlp in &labels {
        if let Some(l) = xlp.lbl.filter(|_| xlp.set) {
            cnt += 1;
            set_label(
                gv,
                l,
                Pointf::new(xlp.pos.x + xlp.sz.x / 2.0, xlp.pos.y + xlp.sz.y / 2.0),
            );
            update_bb(gv, gp, l);
        }
    }
    if cnt != labels.len() {
        gv.warn(format!(
            "{cnt} out of {} exterior labels positioned.",
            labels.len()
        ));
    }
    Ok(())
}

/// Add space for the graph label. Returns the size of the label with a margin.
fn make_room_for_label(gv: &mut Gv, g: GraphId, l: LabelId, rankdir: i32) -> Pointf {
    let dimen = pad(gv[l].dimen);
    let at_top = gv[g].label_pos & LABEL_AT_TOP != 0;
    let flip = gv[g].flip();
    let bb = &mut gv[g].bb;
    if flip {
        if at_top {
            bb.ur.x += dimen.y;
        } else {
            bb.ll.x -= dimen.y;
        }
        if dimen.x > bb.ur.y - bb.ll.y {
            let diff = (dimen.x - (bb.ur.y - bb.ll.y)) / 2.0;
            bb.ll.y -= diff;
            bb.ur.y += diff;
        }
        return dimen;
    }
    if at_top == (rankdir == RANKDIR_TB) {
        bb.ur.y += dimen.y;
    } else {
        bb.ll.y -= dimen.y;
    }
    if dimen.x > bb.ur.x - bb.ll.x {
        let diff = (dimen.x - (bb.ur.x - bb.ll.x)) / 2.0;
        bb.ll.x -= diff;
        bb.ur.x += diff;
    }
    dimen
}

/// Set graph and cluster label positions. Add space for root graph label and translate graph accordingly. Set final nodesize
/// using ns. Assumes the boxes of all clusters have been computed. When done, the bounding box of g has LL at origin.
pub(crate) fn dotneato_postprocess(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    let rankdir = gv[g].rankdir();
    let flip = gv[g].flip();
    // Handle cluster labels
    place_cluster_labels(gv, g, flip);

    // Everything has been placed except the root graph label, if any. The graph positions have not yet been rotated back if
    // necessary.
    add_xlabels(gv, g, flip)?;

    let root_label = gv[g].label.filter(|&l| !gv[l].set);
    let dimen = root_label.map(|l| (l, make_room_for_label(gv, g, l, rankdir)));
    let Boxf { ll, ur } = gv[g].bb;
    let offset = match rankdir {
        RANKDIR_LR => Pointf::new(-ur.y, ll.x),
        RANKDIR_BT => Pointf::new(ll.x, -ur.y),
        RANKDIR_RL => Pointf::new(ll.y, ll.x),
        _ => ll,
    };
    Mapping { rankdir, offset }.translate_drawing(gv, g);
    if let Some((l, dimen)) = dimen {
        place_root_label(gv, g, l, dimen);
    }
    Ok(())
}

/// `place_graph_label`, and with `flip` `place_flip_graph_label`: Put cluster labels recursively.
fn place_cluster_labels(gv: &mut Gv, g: GraphId, flip: bool) {
    if let Some(l) = gv[g].label.filter(|&l| g != gv.agroot(g) && !gv[l].set) {
        let pos = cluster_label_pos(&gv[g], flip);
        set_label(gv, l, pos);
    }
    for cl in gv[g].clust.clone() {
        place_cluster_labels(gv, cl, flip);
    }
}

fn cluster_label_pos(info: &GraphInfo, flip: bool) -> Pointf {
    let Boxf { ll, ur } = info.bb;
    let at_top = info.label_pos & LABEL_AT_TOP != 0;
    let at_right = info.label_pos & LABEL_AT_RIGHT != 0;
    let at_left = info.label_pos & LABEL_AT_LEFT != 0;
    if flip {
        let d = info.border[if at_top { RIGHT_IX } else { LEFT_IX }];
        let x = if at_top {
            ur.x - d.x / 2.0
        } else {
            ll.x + d.x / 2.0
        };
        let y = if at_right {
            ll.y + d.y / 2.0
        } else if at_left {
            ur.y - d.y / 2.0
        } else {
            (ll.y + ur.y) / 2.0
        };
        return Pointf::new(x, y);
    }
    let d = info.border[if at_top { TOP_IX } else { BOTTOM_IX }];
    let y = if at_top {
        ur.y - d.y / 2.0
    } else {
        ll.y + d.y / 2.0
    };
    let x = if at_right {
        ur.x - d.x / 2.0
    } else if at_left {
        ll.x + d.x / 2.0
    } else {
        (ll.x + ur.x) / 2.0
    };
    Pointf::new(x, y)
}
