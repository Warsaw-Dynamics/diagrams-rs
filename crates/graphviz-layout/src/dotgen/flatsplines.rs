/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, dotgen/dotsplines.c: flat edges, between nodes of one rank.

use std::ops::Add;

use crate::graph::{Agdesc, AttrKind, AttrSyms, Gv, GvError, GvResult, qsort};
use crate::model::*;
use crate::postproc::dotneato_postprocess;
use crate::route::{
    Path, PathEnd, add_box, beginpath, clip_and_install, endpath, normal_edge, routepolylines,
    routesplines, simple_spline_route, update_bb_bz,
};
use crate::shapes::update_bb;

use super::dotsplines::{
    BWDEDGE, End, Level, SINFO, SplineSpace, dot_splines_, last_box, makefwdedge, makeregularend,
    maximal_bbox, push_box, rank_ht2,
};
use super::{dot_init_node_edge, mincross, position, rank, sameport};
use crate::shapes::set_edge_type;

/// space between labels, in points
const LBL_SPACE: f64 = 6.0;

fn broken(what: &str) -> GvError {
    GvError::Failed(format!("routing of flat edges: {what}"))
}

/// What `setState` saves of the global variables, to be given back by `cleanupCloneGraph`.
struct SavedState {
    syms: AttrSyms,
    state: i32,
}

/// `setState`: looks up the attributes in the clone. Those that are not named here keep the place they have in the main graph.
fn set_state(gv: &mut Gv, auxg: GraphId) -> SavedState {
    if gv.agfindattr(auxg, AttrKind::Edge, "weight").is_none() {
        gv.agattr(auxg, AttrKind::Edge, "weight", &AgStr::text(""));
    }
    let node = |name| gv.agfindattr(auxg, AttrKind::Node, name);
    let edge = |name| gv.agfindattr(auxg, AttrKind::Edge, name);
    let syms = AttrSyms {
        e_constr: None,
        e_samehead: edge("samehead"),
        e_sametail: edge("sametail"),
        e_weight: edge("weight"),
        e_minlen: None,
        e_fontcolor: None,
        e_fontname: edge("fontname"),
        e_fontsize: edge("fontsize"),
        e_headclip: edge("headclip"),
        e_headlabel: None,
        e_label: edge("label"),
        e_label_float: edge("label_float"),
        e_labelfontcolor: None,
        e_labelfontname: edge("labelfontname"),
        e_labelfontsize: edge("labelfontsize"),
        e_tailclip: edge("tailclip"),
        e_taillabel: None,
        e_xlabel: None,
        n_height: node("height"),
        n_width: node("width"),
        n_shape: node("shape"),
        n_style: None,
        n_fontsize: node("fontsize"),
        n_fontname: node("fontname"),
        n_fontcolor: None,
        n_label: node("label"),
        n_xlabel: None,
        n_showboxes: None,
        n_ordering: node("ordering"),
        n_sides: node("sides"),
        n_peripheries: node("peripheries"),
        n_skew: node("skew"),
        n_orientation: node("orientation"),
        n_distortion: node("distortion"),
        n_fixed: node("fixed"),
        n_nojustify: None,
        n_group: None,
        g_ordering: gv.agfindattr(auxg, AttrKind::Graph, "ordering"),
        ..gv.syms.clone()
    };
    SavedState {
        syms: std::mem::replace(&mut gv.syms, syms),
        state: gv.state,
    }
}

/// Create clone graph. The graph uses the main graph's settings for certain geometry parameters, and declares all node and edge
/// attributes used in the original graph.
fn clone_graph(gv: &mut Gv, g: GraphId) -> GvResult<GraphId> {
    let desc = if gv.agisdirected(g) {
        Agdesc::DIRECTED
    } else {
        Agdesc::UNDIRECTED
    };
    let auxg = gv.agopen("auxg", desc)?;
    let empty = AgStr::text("");
    gv.agattr(auxg, AttrKind::Graph, "rank", &empty);
    super::init_subg(gv, auxg, g);
    gv[auxg].rankdir2 = if gv[g].flip() { RANKDIR_TB } else { RANKDIR_LR };

    // Every graph of the original starts with this attribute, so that it has the first id.
    gv.agattr(auxg, AttrKind::Node, "label", &AgStr::text("\\N"));
    let root = gv.agroot(g);
    for kind in [AttrKind::Node, AttrKind::Edge] {
        for (name, value) in gv.declared_attrs(root, kind) {
            gv.agattr(auxg, kind, &name, &value);
        }
    }
    for name in ["headport", "tailport"] {
        if gv.agfindattr(auxg, AttrKind::Edge, name).is_none() {
            gv.agattr(auxg, AttrKind::Edge, name, &empty);
        }
    }
    Ok(auxg)
}

/* If original graph has rankdir=LR or RL, records change shape,
 * so we wrap a record node's label in "{...}" to prevent this.
 */
fn clone_node(gv: &mut Gv, g: GraphId, orign: NodeId) -> GvResult<NodeId> {
    let name = gv.agnameof(orign).clone();
    let n = gv.agnode(g, Some(&name))?;
    gv.agcopyattr(orign, n);
    if is_record(gv, orign) {
        let text = gv[orign]
            .label
            .map_or_else(String::new, |l| format!("{{{}}}", gv[l].text));
        gv.agset(n, "label", &AgStr::text(&text));
    }
    Ok(n)
}

fn clone_edge(gv: &mut Gv, g: GraphId, tn: NodeId, hn: NodeId, orig: EdgeId) -> GvResult<EdgeId> {
    let e = new_edge(gv, g, tn, hn)?;
    gv.agcopyattr(orig, e);
    Ok(e)
}

fn new_edge(gv: &mut Gv, g: GraphId, tn: NodeId, hn: NodeId) -> GvResult<EdgeId> {
    gv.agedge(g, tn, hn, None)?
        .ok_or_else(|| broken("no edge in the copied graph"))
}

/// `shapeOf(n) == SH_RECORD`
fn is_record(gv: &Gv, n: NodeId) -> bool {
    gv[n]
        .shape
        .as_ref()
        .is_some_and(|shape| shape.fns == ShapeFns::Record)
}

/// rotate, if necessary, then translate points
fn transformf(p: Pointf, del: Pointf, flip: bool) -> Pointf {
    let p = if flip { Pointf::new(p.y, -p.x) } else { p };
    p.add(del)
}

/* lexicographically order edges by
 *  - has label
 *  - label is wider
 *  - label is higher
 */
fn edgelblcmpfn(gv: &Gv, e0: EdgeId, e1: EdgeId) -> i32 {
    let (l0, l1) = match (gv[e0].label, gv[e1].label) {
        (Some(l0), Some(l1)) => (l0, l1),
        (Some(_), None) => return -1,
        (None, Some(_)) => return 1,
        (None, None) => return 0,
    };
    let (sz0, sz1) = (gv[l0].dimen, gv[l1].dimen);
    for (a, b) in [(sz0.x, sz1.x), (sz0.y, sz1.y)] {
        if a > b {
            return -1;
        }
        if a < b {
            return 1;
        }
    }
    0
}

/// The points where an edge meets its nodes.
fn ends(gv: &Gv, tn: NodeId, hn: NodeId, e: EdgeId) -> (Pointf, Pointf) {
    (
        gv[tn].coord.add(gv[e].tail_port.p),
        gv[hn].coord.add(gv[e].head_port.p),
    )
}

fn set_label(gv: &mut Gv, l: LabelId, pos: Pointf) {
    gv[l].pos = pos;
    gv[l].set = true;
}

/* This handles the second simplest case for flat edges between
 * two adjacent nodes. We still invoke a dot on a rotated problem
 * to handle edges with ports. This usually works, but fails for
 * records because of their weird nature.
 */
fn make_simple_flat_labels(
    gv: &mut Gv,
    tn: NodeId,
    hn: NodeId,
    edges: &[EdgeId],
    et: u16,
) -> GvResult<()> {
    let mut earray = edges.to_vec();
    qsort(&mut earray, &mut |&e0, &e1| edgelblcmpfn(gv, e0, e1));

    let (tp, hp) = ends(gv, tn, hn, edges[0]);
    let leftend = tp.x + gv[tn].rw;
    let rightend = hp.x - gv[hn].lw;
    let ctrx = (leftend + rightend) / 2.0;

    // do first edge
    let e = earray[0];
    let l = gv[e].label.ok_or_else(|| broken("no label"))?;
    let dimen = gv[l].dimen;
    clip_and_install(gv, e, gv.aghead(e), &mut [tp, tp, hp, hp], &SINFO)?;
    set_label(gv, l, Pointf::new(ctrx, tp.y + (dimen.y + LBL_SPACE) / 2.0));

    let mut miny = tp.y + LBL_SPACE / 2.0;
    let mut maxy = miny + dimen.y;
    let uminx = ctrx - dimen.x / 2.0;
    let umaxx = ctrx + dimen.x / 2.0;
    let (mut lminx, mut lmaxx) = (0.0, 0.0);

    for (i, &e) in earray.iter().enumerate().skip(1) {
        let label = gv[e].label;
        let dimen = label.map(|l| gv[l].dimen);
        let mut ctry = 0.0;
        let points = if i % 2 == 1 {
            // down
            if i == 1 {
                (lminx, lmaxx) = match dimen {
                    Some(dimen) => (ctrx - dimen.x / 2.0, ctrx + dimen.x / 2.0),
                    None => (
                        (2.0 * leftend + rightend) / 3.0,
                        (leftend + 2.0 * rightend) / 3.0,
                    ),
                };
            }
            match dimen {
                Some(dimen) => {
                    miny -= LBL_SPACE + dimen.y;
                    ctry = miny + dimen.y / 2.0;
                }
                None => miny -= LBL_SPACE,
            }
            let below = miny - LBL_SPACE;
            [
                tp,
                Pointf::new(tp.x, below),
                Pointf::new(hp.x, below),
                hp,
                Pointf::new(lmaxx, hp.y),
                Pointf::new(lmaxx, miny),
                Pointf::new(lminx, miny),
                Pointf::new(lminx, tp.y),
            ]
        } else {
            // up
            let points = [
                tp,
                Pointf::new(uminx, tp.y),
                Pointf::new(uminx, maxy),
                Pointf::new(umaxx, maxy),
                Pointf::new(umaxx, hp.y),
                hp,
                Pointf::new(hp.x, maxy + LBL_SPACE),
                Pointf::new(tp.x, maxy + LBL_SPACE),
            ];
            match dimen {
                Some(dimen) => {
                    ctry = maxy + dimen.y / 2.0 + LBL_SPACE;
                    maxy += dimen.y + LBL_SPACE;
                }
                None => maxy += LBL_SPACE,
            }
            points
        };
        let routed = simple_spline_route(gv, tp, hp, &points, et == EDGETYPE_PLINE)?;
        let Some(mut ps) = routed.filter(|ps| !ps.is_empty()) else {
            return Ok(());
        };
        if let Some(l) = label {
            set_label(gv, l, Pointf::new(ctrx, ctry));
        }
        clip_and_install(gv, e, gv.aghead(e), &mut ps, &SINFO)?;
    }
    Ok(())
}

fn make_simple_flat(
    gv: &mut Gv,
    tn: NodeId,
    hn: NodeId,
    edges: &[EdgeId],
    et: u16,
) -> GvResult<()> {
    let (tp, hp) = ends(gv, tn, hn, edges[0]);
    let cnt = edges.len();
    let ht = gv[tn].ht;
    let stepy = if cnt > 1 { ht / (cnt - 1) as f64 } else { 0.0 };
    let mut dy = tp.y - if cnt > 1 { ht / 2.0 } else { 0.0 };

    for &e in edges {
        let p = Pointf::new((2.0 * tp.x + hp.x) / 3.0, dy);
        let q = Pointf::new((2.0 * hp.x + tp.x) / 3.0, dy);
        let mut points = if et == EDGETYPE_SPLINE || et == EDGETYPE_LINE {
            vec![tp, p, q, hp]
        } else {
            vec![tp, tp, p, p, p, q, q, q, hp, hp]
        };
        dy += stepy;
        clip_and_install(gv, e, gv.aghead(e), &mut points, &SINFO)?;
    }
    Ok(())
}

/* In the simple case, with no labels or ports, this creates a simple
 * spindle of splines.
 * If there are only labels, cobble something together.
 * Otherwise, we run dot recursively on the 2 nodes and the edges,
 * essentially using rankdir=LR, to get the needed spline info.
 * This is probably to cute and fragile, and should be rewritten in a
 * more straightforward and laborious fashion.
 */
fn make_flat_adj_edges(
    gv: &mut Gv,
    g: GraphId,
    edges: &[EdgeId],
    e0: EdgeId,
    et: u16,
    level: Level,
) -> GvResult<()> {
    let (tn, hn) = (gv.agtail(e0), gv.aghead(e0));
    if is_record(gv, tn) || is_record(gv, hn) {
        const WARNING: &str = "flat edge between adjacent nodes one of which has a record shape - replace records with HTML-like labels";
        if gv
            .messages
            .iter()
            .all(|message| !message.starts_with(WARNING))
        {
            let arrow = if gv.agisdirected(g) { "->" } else { "--" };
            let edge = format!(
                "Edge {} {arrow} {}",
                gv.agnameof(tn).as_str(),
                gv.agnameof(hn).as_str()
            );
            gv.warn(format!("{WARNING}: {edge}"));
        }
        return Ok(());
    }
    let has_ports = edges
        .iter()
        .any(|&e| gv[e].tail_port.defined || gv[e].head_port.defined);
    if !has_ports {
        // flat edges without ports and labels can go straight left to right
        if edges.iter().all(|&e| gv[e].label.is_none()) {
            return make_simple_flat(gv, tn, hn, edges, et);
        }
        // flat edges without ports but with labels take more work
        return make_simple_flat_labels(gv, tn, hn, edges, et);
    }
    if level == Level::FlatEdges {
        // The nodes of the copied graph are on different ranks, so this does not happen; C would call itself here.
        return Err(broken("flat edges in the graph for flat edges"));
    }

    let auxg = clone_graph(gv, g)?;
    let saved = set_state(gv, auxg);
    let routed = route_clone(gv, g, auxg, edges, (tn, hn), et);
    gv.syms = saved.syms;
    gv.state = saved.state;
    gv.agclose(auxg);
    routed
}

/// Lays out the two nodes and the edges in `auxg` and copies the splines.
fn route_clone(
    gv: &mut Gv,
    g: GraphId,
    auxg: GraphId,
    edges: &[EdgeId],
    (mut tn, mut hn): (NodeId, NodeId),
    et: u16,
) -> GvResult<()> {
    let subg = gv.agsubg(auxg, Some("xxx"))?;
    gv.agset(subg, "rank", &AgStr::text("source"));
    let rightx = gv[hn].coord.x;
    let leftx = gv[tn].coord.x;
    let flip = gv[g].flip();
    if flip {
        std::mem::swap(&mut tn, &mut hn);
    }
    let auxt = clone_node(gv, subg, tn)?;
    let auxh = clone_node(gv, auxg, hn)?;
    let mut hvye = None;
    let mut clones = Vec::with_capacity(edges.len());
    for &e in edges {
        let e = normal_edge(gv, e);
        let (tail, head) = if gv.agtail(e) == tn {
            (auxt, auxh)
        } else {
            (auxh, auxt)
        };
        let auxe = clone_edge(gv, auxg, tail, head, e)?;
        clones.push((e, auxe));
        if hvye.is_none() && !gv[e].tail_port.defined && !gv[e].head_port.defined {
            hvye = Some(auxe);
        }
    }
    let hvye = match hvye {
        Some(hvye) => hvye,
        None => new_edge(gv, auxg, auxt, auxh)?,
    };
    if let Some(weight) = gv.syms.e_weight {
        gv.agxset(hvye, weight, &AgStr::text("10000"));
    }
    gv[auxg].dotroot = Some(auxg);
    set_edge_type(gv, auxg, et);
    dot_init_node_edge(gv, auxg)?;

    rank::dot_rank(gv, auxg)?;
    mincross::dot_mincross(gv, auxg)?;
    position::dot_position(gv, auxg)?;

    // reposition
    let midx = (gv[tn].coord.x - gv[tn].rw + gv[hn].coord.x + gv[hn].lw) / 2.0;
    let midy = (gv[auxt].coord.x + gv[auxh].coord.x) / 2.0;
    let mut next = gv[auxg].nlist;
    while let Some(n) = next {
        if n == auxt {
            gv[n].coord = Pointf::new(midy, rightx);
        } else if n == auxh {
            gv[n].coord = Pointf::new(midy, leftx);
        } else {
            gv[n].coord.y = midx;
        }
        next = gv[n].next;
    }
    sameport::dot_sameports(gv, auxg)?;
    dot_splines_(gv, auxg, Level::FlatEdges)?;
    dotneato_postprocess(gv, auxg)?;

    let (t, auxt) = (gv[tn].coord, gv[auxt].coord);
    let del = if flip {
        Pointf::new(t.x - auxt.y, t.y + auxt.x)
    } else {
        Pointf::new(t.x - auxt.x, t.y - auxt.y)
    };
    for (e, auxe) in clones {
        copy_spline(gv, g, e, auxe, &|p| transformf(p, del, flip))?;
    }
    Ok(())
}

fn copy_spline(
    gv: &mut Gv,
    g: GraphId,
    e: EdgeId,
    auxe: EdgeId,
    transform: &dyn Fn(Pointf) -> Pointf,
) -> GvResult<()> {
    let auxbz = gv[auxe].spl.as_ref().and_then(|spl| spl.list.first());
    let auxbz = auxbz.ok_or_else(|| broken("an edge of the copied graph has no spline"))?;
    let bz = Bezier {
        list: auxbz.list.iter().map(|&p| transform(p)).collect(),
        sflag: auxbz.sflag,
        sp: transform(auxbz.sp),
        eflag: auxbz.eflag,
        ep: transform(auxbz.ep),
    };
    for cp in bz.list.windows(4).step_by(3) {
        update_bb_bz(&mut gv[g].bb, &[cp[0], cp[1], cp[2], cp[3]]);
    }
    gv[e].spl.get_or_insert_default().list.push(bz);
    if let (Some(l), Some(auxl)) = (gv[e].label, gv[auxe].label) {
        let pos = transform(gv[auxl].pos);
        set_label(gv, l, pos);
        update_bb(gv, g, l);
    }
    Ok(())
}

/// `makeFlatEnd` for `TOP`, `makeBottomFlatEnd` for `BOTTOM`
fn make_flat_end(
    gv: &mut Gv,
    g: GraphId,
    sp: &SplineSpace,
    path: &mut Path,
    e: EdgeId,
    end: End,
    side: u8,
) -> GvResult<PathEnd> {
    let n = if end == End::Tail {
        gv.agtail(e)
    } else {
        gv.aghead(e)
    };
    let mut b = maximal_bbox(gv, g, sp, n, None, Some(e));
    let mut endp = PathEnd {
        nb: b,
        sidemask: i32::from(side),
        ..*sp.ends.borrow_mut().end(end)
    };
    match end {
        End::Tail => beginpath(gv, path, e, FLATEDGE, &mut endp, false)?,
        End::Head => endpath(gv, path, e, FLATEDGE, &mut endp, false)?,
    }
    let last = last_box(&endp);
    b.ur.y = last.ur.y;
    b.ll.y = last.ll.y;
    let y = gv[n].coord.y;
    let ht2 = rank_ht2(gv, g, n);
    push_box(
        &mut endp,
        makeregularend(b, side, if side == TOP { y + ht2 } else { y - ht2 }),
    )?;
    *sp.ends.borrow_mut().end(end) = endp;
    Ok(endp)
}

/// Fills the path and routes it.
fn route_between(
    gv: &mut Gv,
    path: &mut Path,
    tend: &PathEnd,
    boxes: &[Boxf],
    hend: &PathEnd,
    et: u16,
) -> GvResult<Option<Vec<Pointf>>> {
    for &b in tend
        .boxes()
        .iter()
        .chain(boxes)
        .chain(hend.boxes().iter().rev())
    {
        add_box(path, b);
    }
    if et == EDGETYPE_SPLINE {
        routesplines(gv, path)
    } else {
        routepolylines(gv, path)
    }
}

fn make_flat_labeled_edge(
    gv: &mut Gv,
    g: GraphId,
    sp: &SplineSpace,
    path: &mut Path,
    e: EdgeId,
    l: LabelId,
    et: u16,
) -> GvResult<()> {
    let (tn, hn) = (gv.agtail(e), gv.aghead(e));
    let mut f = gv[e]
        .to_virt
        .ok_or_else(|| broken("a flat edge with a label has no virtual edge"))?;
    while let Some(virt) = gv[f].to_virt {
        f = virt;
    }
    let ln = gv.agtail(f);
    let centre = gv[ln].coord;
    set_label(gv, l, centre);

    if et == EDGETYPE_LINE {
        let (startp, endp) = ends(gv, tn, hn, e);
        let lp = Pointf::new(centre.x, centre.y - gv[l].dimen.y / 2.0);
        return clip_and_install(
            gv,
            e,
            hn,
            &mut [startp, startp, lp, lp, lp, endp, endp],
            &SINFO,
        );
    }

    let ht1 = gv[g].rank.get(gv[tn].rank).map_or(0.0, |rank| rank.ht1);
    let ydelta = (centre.y - ht1 - gv[tn].coord.y + rank_ht2(gv, g, tn)) / 6.0;
    let mut lb = Boxf {
        ll: Pointf::new(centre.x - gv[ln].lw, 0.0),
        ur: Pointf::new(centre.x + gv[ln].rw, centre.y + gv[ln].ht / 2.0),
    };
    lb.ll.y = lb.ur.y - c_max(5.0, ydelta);

    let tend = make_flat_end(gv, g, sp, path, e, End::Tail, TOP)?;
    let hend = make_flat_end(gv, g, sp, path, e, End::Head, TOP)?;
    let (tb, hb) = (last_box(&tend), last_box(&hend));
    let boxes = [
        Boxf {
            ll: Pointf::new(tb.ll.x, tb.ur.y),
            ur: lb.ll,
        },
        Boxf {
            ll: Pointf::new(tb.ll.x, lb.ll.y),
            ur: Pointf::new(hb.ur.x, lb.ur.y),
        },
        Boxf {
            ll: Pointf::new(lb.ur.x, hb.ur.y),
            ur: Pointf::new(hb.ur.x, lb.ll.y),
        },
    ];
    let Some(mut ps) = route_between(gv, path, &tend, &boxes, &hend, et)? else {
        return Ok(());
    };
    clip_and_install(gv, e, hn, &mut ps, &SINFO)
}

/// The y coordinate of the first node of a rank.
fn rank_y(gv: &Gv, g: GraphId, r: i32) -> Option<f64> {
    gv.rank_v(g, r, 0).map(|n| gv[n].coord.y)
}

/// `make_flat_bottom_edges`: along the bottom of the nodes
fn make_flat_bottom_edges(
    gv: &mut Gv,
    g: GraphId,
    sp: &SplineSpace,
    path: &mut Path,
    edges: &[EdgeId],
    e: EdgeId,
    et: u16,
) -> GvResult<()> {
    let tn = gv.agtail(e);
    let r = gv[tn].rank;
    let vspace = if r < gv[g].maxrank {
        let y = rank_y(gv, g, r + 1).ok_or_else(|| broken("the rank below is empty"))?;
        let ranks = &gv[g].rank;
        gv[tn].coord.y - ranks[r].pht1 - (y + ranks[r + 1].pht2)
    } else {
        f64::from(gv[g].ranksep)
    };
    let stepx = sp.multisep / (edges.len() + 1) as f64;
    let stepy = vspace / (edges.len() + 1) as f64;

    let tend = make_flat_end(gv, g, sp, path, e, End::Tail, BOTTOM)?;
    let hend = make_flat_end(gv, g, sp, path, e, End::Head, BOTTOM)?;
    let (tb, hb) = (last_box(&tend), last_box(&hend));

    for (i, &e) in edges.iter().enumerate() {
        let step = (i + 1) as f64;
        let mut boxes = [Boxf::default(); 3];
        boxes[0].ll = Pointf::new(tb.ll.x, tb.ll.y - step * stepy);
        boxes[0].ur = Pointf::new(tb.ur.x + step * stepx, tb.ll.y);
        boxes[1].ur = Pointf::new(hb.ur.x, boxes[0].ll.y);
        boxes[1].ll = Pointf::new(tb.ll.x, boxes[1].ur.y - stepy);
        boxes[2].ur = Pointf::new(hb.ur.x, hb.ll.y);
        boxes[2].ll = Pointf::new(hb.ll.x - step * stepx, boxes[1].ur.y);

        let Some(mut ps) = route_between(gv, path, &tend, &boxes, &hend, et)? else {
            return Ok(());
        };
        clip_and_install(gv, e, gv.aghead(e), &mut ps, &SINFO)?;
        path.nbox = 0;
    }
    Ok(())
}

/* Construct flat edges
 * There are 4 main cases:
 *  - all edges between a and b where a and b are adjacent
 *  - one labeled edge
 *  - all non-labeled edges with identical ports between non-adjacent a and b
 *     = connecting bottom to bottom/left/right - route along bottom
 *     = the rest - route along top
 */
pub(super) fn make_flat_edge(
    gv: &mut Gv,
    g: GraphId,
    sp: &SplineSpace,
    path: &mut Path,
    edges: &[EdgeId],
    et: u16,
    level: Level,
) -> GvResult<()> {
    // Get sample edge; normalize to go from left to right
    let first = edges[0];
    let e = if gv[first].tree_index & BWDEDGE != 0 {
        makefwdedge(gv, first)?
    } else {
        first
    };
    // The lead edge edges[0] might not have been marked earlier as adjacent, so check them all.
    if edges.iter().any(|&e| gv[e].adjacent) {
        return make_flat_adj_edges(gv, g, edges, e, et, level);
    }
    if let Some(l) = gv[e].label {
        // edges with labels aren't multi-edges
        return make_flat_labeled_edge(gv, g, sp, path, e, l, et);
    }
    let (tn, hn) = (gv.agtail(e), gv.aghead(e));
    if et == EDGETYPE_LINE {
        return make_simple_flat(gv, tn, hn, edges, et);
    }

    let (tside, hside) = (gv[e].tail_port.side, gv[e].head_port.side);
    if (tside == BOTTOM && hside != TOP) || (hside == BOTTOM && tside != TOP) {
        return make_flat_bottom_edges(gv, g, sp, path, edges, e, et);
    }

    let r = gv[tn].rank;
    let has_edge_labels = gv[gv.agroot(g)].has_labels & EDGE_LABEL != 0;
    let above = if has_edge_labels { r - 2 } else { r - 1 };
    // C reads in front of the ranks when there are labels and r is 1, so there is nothing to be equal to.
    let vspace = match rank_y(gv, g, above).filter(|_| r > 0) {
        Some(y) => y - gv[g].rank[above].ht1 - gv[tn].coord.y - rank_ht2(gv, g, tn),
        None => f64::from(gv[g].ranksep),
    };
    let stepx = sp.multisep / (edges.len() + 1) as f64;
    let stepy = vspace / (edges.len() + 1) as f64;

    let tend = make_flat_end(gv, g, sp, path, e, End::Tail, TOP)?;
    let hend = make_flat_end(gv, g, sp, path, e, End::Head, TOP)?;
    let (tb, hb) = (last_box(&tend), last_box(&hend));

    for (i, &e) in edges.iter().enumerate() {
        let step = (i + 1) as f64;
        let mut boxes = [Boxf::default(); 3];
        boxes[0].ll = Pointf::new(tb.ll.x, tb.ur.y);
        boxes[0].ur = Pointf::new(tb.ur.x + step * stepx, tb.ur.y + step * stepy);
        boxes[1].ll = Pointf::new(tb.ll.x, boxes[0].ur.y);
        boxes[1].ur = Pointf::new(hb.ur.x, boxes[1].ll.y + stepy);
        boxes[2].ll = Pointf::new(hb.ll.x - step * stepx, hb.ur.y);
        boxes[2].ur = Pointf::new(hb.ur.x, boxes[1].ll.y);

        let Some(mut ps) = route_between(gv, path, &tend, &boxes, &hend, et)? else {
            return Ok(());
        };
        clip_and_install(gv, e, gv.aghead(e), &mut ps, &SINFO)?;
        path.nbox = 0;
    }
    Ok(())
}
