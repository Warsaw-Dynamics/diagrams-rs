/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/input.c (graph_init).

use crate::graph::{AttrKind, Gv, GvResult, atof, atoi, strtod};
use crate::label::{Charset, find_charset};
use crate::model::*;
use crate::shapes::do_graph_label;

/// Checks "ratio" attribute, if any, and sets enum type.
fn ratio(gv: &Gv, g: GraphId) -> (RatioKind, f64) {
    let Some(p) = gv.agget(g, "ratio") else {
        return (RatioKind::None, 0.0);
    };
    match p.as_str() {
        "auto" => (RatioKind::Auto, 0.0),
        "compress" => (RatioKind::Compress, 0.0),
        "expand" => (RatioKind::Expand, 0.0),
        "fill" => (RatioKind::Fill, 0.0),
        value => match atof(value) {
            ratio if ratio > 0.0 => (RatioKind::Value, ratio),
            _ => (RatioKind::None, 0.0),
        },
    }
}

/// `getdoubles2ptf`: a size in points and whether it ends in `!`.
fn getdoubles2ptf(gv: &Gv, g: GraphId, name: &str) -> (Pointf, bool) {
    let nothing = (Pointf::default(), false);
    let Some(p) = gv.agget(g, name) else {
        return nothing;
    };
    let (xf, len) = strtod(p);
    if len == 0 {
        return nothing;
    }
    let rest = &p[len..];
    if let Some(second) = rest.strip_prefix(',') {
        let (yf, len) = strtod(second);
        if len > 0 && xf > 0.0 && yf > 0.0 {
            let size = Pointf::new(f64::from(points(xf)), f64::from(points(yf)));
            return (size, second[len..].starts_with('!'));
        }
    }
    if xf > 0.0 {
        let side = f64::from(points(xf));
        return (Pointf::new(side, side), rest.starts_with('!'));
    }
    nothing
}

fn read_charset(gv: &mut Gv, g: GraphId) -> u8 {
    let p = gv
        .late_nnstring(g, gv.agfindattr(g, AttrKind::Graph, "charset"))
        .map_or("utf-8", |p| p.as_str());
    match find_charset(p) {
        Some(Charset::Latin1) => CHAR_LATIN1,
        Some(Charset::Big5) => CHAR_BIG5,
        Some(Charset::Utf8) => CHAR_UTF8,
        None => {
            let message = format!("Unsupported charset \"{p}\" - assuming utf-8");
            gv.warn(message);
            CHAR_UTF8
        }
    }
}

/// `ranksep` in inches and whether the ranks are equally far apart.
fn ranksep(gv: &Gv, g: GraphId, nodesep: f64) -> (f64, bool) {
    let Some(p) = gv.agget(g, "ranksep") else {
        return (DEFAULT_RANKSEP, false);
    };
    let (value, len) = strtod(p);
    let is_exact = p.contains("equally");
    if len > 0 {
        return (
            if value < MIN_RANKSEP {
                MIN_RANKSEP
            } else {
                value
            },
            is_exact,
        );
    }
    // sscanf gives EOF, not 0, for an empty value, and then the variable still holds the node separation.
    if p.trim_start_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r'])
        .is_empty()
    {
        return (nodesep, is_exact);
    }
    (DEFAULT_RANKSEP, is_exact)
}

fn init_drawing(gv: &mut Gv, g: GraphId) {
    let attr = |name| gv.agfindattr(g, AttrKind::Graph, name);
    let (size, filled) = getdoubles2ptf(gv, g, "size");
    let (page, _) = getdoubles2ptf(gv, g, "page");
    let (ratio_kind, ratio) = ratio(gv, g);
    let landscape = if let Some(p) = gv.agget(g, "rotate") {
        atoi(p) == 90
    } else if let Some(p) = gv.agget(g, "orientation") {
        p.starts_with(['l', 'L'])
    } else {
        gv.bool_attr(g, "landscape")
    };
    let resolution = gv.late_double(g, attr("resolution"), 0.0, 0.0);
    let layout = Layout {
        quantum: gv.late_double(g, attr("quantum"), 0.0, 0.0),
        ratio,
        ratio_kind,
        dpi: gv.late_double(g, attr("dpi"), resolution, 0.0),
        page,
        size,
        filled,
        landscape,
        centered: gv.bool_attr(g, "center"),
        ..Layout::default()
    };
    gv[g].drawing = Some(Box::new(layout));
}

pub(crate) fn init_symbols(gv: &mut Gv, g: GraphId) {
    if gv.agfindattr(g, AttrKind::Node, "label").is_none() {
        gv.agattr(g, AttrKind::Node, "label", &AgStr::text(NODENAME_ESC));
    }
    let graph = |name| gv.agfindattr(g, AttrKind::Graph, name);
    let node = |name| gv.agfindattr(g, AttrKind::Node, name);
    let edge = |name| gv.agfindattr(g, AttrKind::Edge, name);
    gv.syms = crate::graph::AttrSyms {
        g_ordering: graph("ordering"),
        g_margin: graph("margin"),
        n_height: node("height"),
        n_width: node("width"),
        n_shape: node("shape"),
        n_fontsize: node("fontsize"),
        n_fontname: node("fontname"),
        n_fontcolor: node("fontcolor"),
        n_label: node("label"),
        n_xlabel: node("xlabel"),
        n_nojustify: node("nojustify"),
        n_style: node("style"),
        n_showboxes: node("showboxes"),
        n_sides: node("sides"),
        n_peripheries: node("peripheries"),
        n_ordering: node("ordering"),
        n_orientation: node("orientation"),
        n_skew: node("skew"),
        n_distortion: node("distortion"),
        n_fixed: node("fixedsize"),
        n_group: node("group"),
        n_penwidth: node("penwidth"),
        e_weight: edge("weight"),
        e_minlen: edge("minlen"),
        e_fontsize: edge("fontsize"),
        e_fontname: edge("fontname"),
        e_fontcolor: edge("fontcolor"),
        e_label: edge("label"),
        e_xlabel: edge("xlabel"),
        e_showboxes: edge("showboxes"),
        e_arrowsz: edge("arrowsize"),
        e_constr: edge("constraint"),
        e_label_float: edge("labelfloat"),
        e_samehead: None,
        e_sametail: None,
        e_headlabel: edge("headlabel"),
        e_taillabel: edge("taillabel"),
        e_labelfontsize: edge("labelfontsize"),
        e_labelfontname: edge("labelfontname"),
        e_labelfontcolor: edge("labelfontcolor"),
        e_labeldistance: edge("labeldistance"),
        e_labelangle: edge("labelangle"),
        e_tailclip: edge("tailclip"),
        e_headclip: edge("headclip"),
        e_penwidth: edge("penwidth"),
    };
}

/// `graph_init(g, use_rankdir)` for dot, which always uses rankdir.
///
/// Left out: fonts, images, background and id, which do not change the layout.
pub fn graph_init(gv: &mut Gv, g: GraphId) -> GvResult<()> {
    gv[g].charset = read_charset(gv, g);

    let rankdir = match gv.agget(g, "rankdir").map(|p| p.as_str()) {
        Some("LR") => RANKDIR_LR,
        Some("BT") => RANKDIR_BT,
        Some("RL") => RANKDIR_RL,
        _ => RANKDIR_TB,
    };
    gv[g].rankdir2 = (rankdir << 2) | rankdir;

    let attr = |name| gv.agfindattr(g, AttrKind::Graph, name);
    let nodesep = gv.late_double(g, attr("nodesep"), DEFAULT_NODESEP, MIN_NODESEP);
    let showboxes = gv.late_int(g, attr("showboxes"), 0, 0);
    let (ranksep, exact_ranksep) = ranksep(gv, g, nodesep);
    let info = &mut gv[g];
    info.nodesep = points(nodesep);
    info.ranksep = points(ranksep);
    info.exact_ranksep = exact_ranksep;
    info.showboxes = showboxes.min(i32::from(u8::MAX)) as u8;
    init_drawing(gv, g);

    gv.cl_type = match gv.agget(g, "clusterrank").map(|p| p.as_str()) {
        Some("global") => GLOBAL,
        Some("none") => NOCLUST,
        _ => LOCAL,
    };
    gv.concentrate = gv.bool_attr(g, "concentrate");
    gv.state = GVBEGIN;
    gv.edge_labels_done = false;

    do_graph_label(gv, g)?;
    init_symbols(gv, g);
    Ok(())
}
