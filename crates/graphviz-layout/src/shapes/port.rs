/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/shapes.c.: where edges meet a node.

use std::f64::consts::PI;

use super::geom::{Boxf, Pointf, ccwrotatepf, cwrotatepf, dist2, fmax, pointf};
use super::record::map_rec_port;
use super::utils::{bezier_clip, cstr, lossy};
use super::{InsideContext, NodeView, is_box};
use crate::graph::Gv;
use crate::html::html_port;
use crate::model::{
    AgStr, BOTTOM, LEFT, LabelBody, MC_SCALE, NodeId, Port, RANKDIR_BT, RANKDIR_LR, RANKDIR_RL,
    RIGHT, ShapeInfo, TOP,
};

/// The port of an edge that names none.
const CENTER: Port = Port {
    p: pointf(0.0, 0.0),
    theta: -1.0,
    bp: None,
    defined: false,
    constrained: false,
    clip: true,
    dyna: false,
    order: 0,
    side: 0,
    name: None,
};

const ALL_SIDES: u8 = BOTTOM | RIGHT | TOP | LEFT;

fn invflip_side(side: u8, rankdir: i32) -> u8 {
    match (rankdir, side) {
        (RANKDIR_BT, TOP) => BOTTOM,
        (RANKDIR_BT, BOTTOM) => TOP,
        (RANKDIR_LR | RANKDIR_RL, TOP) => RIGHT,
        (RANKDIR_LR | RANKDIR_RL, BOTTOM) => LEFT,
        (RANKDIR_LR, LEFT) | (RANKDIR_RL, RIGHT) => TOP,
        (RANKDIR_LR, RIGHT) | (RANKDIR_RL, LEFT) => BOTTOM,
        _ => side,
    }
}

#[expect(
    clippy::float_cmp,
    reason = "the angles are the constants of compass_port"
)]
fn invflip_angle(angle: f64, rankdir: i32) -> f64 {
    match rankdir {
        RANKDIR_BT => -angle,
        RANKDIR_LR => angle - PI * 0.5,
        RANKDIR_RL => {
            let flipped = [
                (PI, -0.5 * PI),
                (PI * 0.75, -0.25 * PI),
                (PI * 0.5, 0.0),
                (0.0, PI * 0.5),
                (PI * -0.25, PI * 0.75),
                (PI * -0.5, PI),
            ];
            flipped
                .iter()
                .find(|(from, _)| *from == angle)
                .map_or(angle, |(_, to)| *to)
        }
        _ => angle,
    }
}

/// Where the line from the centre to (x, y) leaves the shape.
fn compass_point(n: &NodeView, ictxt: &mut InsideContext, y: f64, x: f64) -> Pointf {
    let p = cwrotatepf(pointf(x, y), 90 * n.rankdir);
    let o = Pointf::default();
    let mut curve = [o, o, p, p];
    bezier_clip(&mut |p| n.inside(ictxt, p), &mut curve, true);
    ccwrotatepf(curve[0], 90 * n.rankdir)
}

/// The box of the node in its own coordinates. The right half is taken to be as wide as the left one.
fn node_box(n: &NodeView) -> Boxf {
    let ur = if n.rankdir & 1 != 0 {
        pointf(n.ht / 2.0, n.lw)
    } else {
        pointf(n.lw, n.ht / 2.0)
    };
    Boxf {
        ll: pointf(-ur.x, -ur.y),
        ur,
    }
}

/// How compass points are found.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Outline {
    /// On the box of the port or node.
    Box,
    /// On the shape of the node.
    Shape,
}

/// Whether the compass point of a port is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CompassVerdict {
    Fine,
    Unrecognized,
}

/// The port at a compass point of "bp", or of the node. "sides" are the sides of the node that the port touches.
/// Unrecognized compass points give the centre.
fn compass_port(
    n: &NodeView,
    bp: Option<Boxf>,
    compass: &[u8],
    sides: u8,
    outline: Outline,
) -> (Port, CompassVerdict) {
    let b = bp.unwrap_or_else(|| node_box(n));
    let ctr = bp.map_or_else(Pointf::default, |b| {
        pointf((b.ll.x + b.ur.x) / 2.0, (b.ll.y + b.ur.y) / 2.0)
    });
    // far outside the node
    let maxv = fmax(b.ur.x, b.ur.y) * 4.0;
    let mut ictxt = InsideContext::default();
    let mut point = |x: f64, y: f64| -> Pointf {
        let on_box = |v: f64, ll: f64, ur: f64, ctr: f64| {
            if v > 0.0 {
                ur
            } else if v < 0.0 {
                ll
            } else {
                ctr
            }
        };
        match outline {
            Outline::Box => pointf(
                on_box(x, b.ll.x, b.ur.x, ctr.x),
                on_box(y, b.ll.y, b.ur.y, ctr.y),
            ),
            Outline::Shape => {
                let far = |v: f64, ctr: f64| if v == 0.0 { ctr } else { v * maxv };
                compass_point(n, &mut ictxt, far(y, ctr.y), far(x, ctr.x))
            }
        }
    };
    let first = compass.first().copied().unwrap_or(0);
    let second = compass.get(1).copied().unwrap_or(0);
    let found = match (first, second) {
        (b'e', 0) => Some((point(1.0, 0.0), 0.0, RIGHT)),
        (b's', 0) => Some((point(0.0, -1.0), -PI * 0.5, BOTTOM)),
        (b's', b'e') => Some((point(1.0, -1.0), -PI * 0.25, BOTTOM | RIGHT)),
        (b's', b'w') => Some((point(-1.0, -1.0), -PI * 0.75, BOTTOM | LEFT)),
        (b'w', 0) => Some((point(-1.0, 0.0), PI, LEFT)),
        (b'n', 0) => Some((point(0.0, 1.0), PI * 0.5, TOP)),
        (b'n', b'e') => Some((point(1.0, 1.0), PI * 0.25, TOP | RIGHT)),
        (b'n', b'w') => Some((point(-1.0, 1.0), PI * 0.75, TOP | LEFT)),
        _ => None,
    };
    let is_center = matches!(first, 0 | b'c' | b'_');
    let verdict = if found.is_some() || is_center {
        CompassVerdict::Fine
    } else {
        CompassVerdict::Unrecognized
    };
    let dyna = first == b'_';
    let (p, theta, mask) = found.unwrap_or((ctr, 0.0, 0));
    let p = cwrotatepf(p, 90 * n.rankdir);
    let port = Port {
        p,
        theta: invflip_angle(theta, n.rankdir),
        bp,
        defined: bp.is_some() || found.is_some(),
        constrained: found.is_some(),
        clip: found.is_none(),
        dyna,
        order: port_order(p),
        side: if dyna {
            sides
        } else {
            invflip_side(sides & mask, n.rankdir)
        },
        name: None,
    };
    (port, verdict)
}

/// The angle of the point, 0 at the top and growing counterclockwise.
fn port_order(p: Pointf) -> u8 {
    if p.x == 0.0 && p.y == 0.0 {
        return (MC_SCALE / 2) as u8;
    }
    let mut angle = p.y.atan2(p.x) + 1.5 * PI;
    if angle >= 2.0 * PI {
        angle -= 2.0 * PI;
    }
    (f64::from(MC_SCALE) * angle / (2.0 * PI)) as i32 as u8
}

/// "portfn" of the shapes: the port with this name, or the compass point if there is none. Compass points that nobody
/// knows give the centre, with a warning in the original.
pub(super) fn shape_port(n: &NodeView, portname: &[u8], compass: Option<&[u8]>) -> Port {
    if portname.is_empty() {
        return CENTER;
    }
    let compass = compass.unwrap_or(b"_");
    if let ShapeInfo::Record(f) = n.info {
        let (bp, compass, sides) = match map_rec_port(f, portname) {
            Some(subf) => (subf.b, compass, subf.sides),
            None => (f.b, portname, ALL_SIDES),
        };
        return compass_port(n, Some(bp), compass, sides, Outline::Box).0;
    }
    if let Some(LabelBody::Html(html)) = n.label.map(|label| &label.u)
        && let Some((bp, sides)) = html_port(html, portname)
    {
        return compass_port(n, Some(bp), compass, sides, Outline::Box).0;
    }
    let outline = if is_box(n.shape) {
        Outline::Box
    } else {
        Outline::Shape
    };
    compass_port(n, None, portname, ALL_SIDES, outline).0
}

/// "chkPort" of common/utils.c: the port for the attribute "tailport" or "headport", "name" or "name:compass". Its name
/// is the part after the colon if there is one.
pub(super) fn chk_port(gv: &Gv, n: NodeId, s: &[u8]) -> Port {
    let s = cstr(s);
    let (portname, compass) = match s.iter().position(|&c| c == b':') {
        Some(colon) => (&s[..colon], Some(&s[colon + 1..])),
        None => (s, None),
    };
    let port = NodeView::new(gv, n).map_or(CENTER, |view| shape_port(&view, portname, compass));
    Port {
        name: Some(AgStr::text(&lossy(compass.unwrap_or(portname)))),
        ..port
    }
}

fn cvt_pt(p: Pointf, rankdir: i32) -> Pointf {
    match rankdir {
        RANKDIR_BT => pointf(p.x, -p.y),
        RANKDIR_LR => pointf(-p.y, p.x),
        RANKDIR_RL => pointf(p.y, p.x),
        _ => p,
    }
}

/// The compass point of the free side that is closest to the centre of the other node.
fn closest_side(n: &NodeView, other: Pointf, oldport: &Port) -> &'static [u8] {
    const SIDE_PORT: [&[u8]; 4] = [b"s", b"e", b"n", b"w"];
    let pt = cvt_pt(n.coord, n.rankdir);
    let opt = cvt_pt(other, n.rankdir);
    let sides = oldport.side;
    if sides == 0 || sides == ALL_SIDES {
        return b"";
    }
    let b = oldport.bp.unwrap_or_else(|| node_box(n));
    let mid = pointf((b.ll.x + b.ur.x) / 2.0, (b.ll.y + b.ur.y) / 2.0);
    let points = [
        pointf(mid.x, b.ll.y),
        pointf(b.ur.x, mid.y),
        pointf(mid.x, b.ur.y),
        pointf(b.ll.x, mid.y),
    ];
    let mut best: Option<(f64, &[u8])> = None;
    for (i, p) in points.iter().enumerate() {
        if sides & (1 << i) == 0 {
            continue;
        }
        let d = dist2(pointf(p.x + pt.x, p.y + pt.y), opt);
        if best.is_none_or(|(mind, _)| d < mind) {
            best = Some((d, SIDE_PORT[i]));
        }
    }
    best.map_or(b"", |(_, side)| side)
}

/// "resolvePort": chooses the compass point of a "dyna" port when both nodes have their places.
pub(crate) fn resolve_port(gv: &Gv, n: NodeId, other: NodeId, oldport: &Port) -> Port {
    let Some(view) = NodeView::new(gv, n) else {
        return oldport.clone();
    };
    let compass = closest_side(&view, gv[other].coord, oldport);
    let (port, _) = compass_port(&view, oldport.bp, compass, oldport.side, Outline::Box);
    Port {
        name: oldport.name.clone(),
        ..port
    }
}
