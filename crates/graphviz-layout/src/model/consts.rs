/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/const.h.

/* node, edge types */
/// an original input node
pub const NORMAL: i8 = 0;
/// virtual nodes in long edge chains
pub const VIRTUAL: i8 = 1;
/// encode edges in node position phase
pub const SLACKNODE: i8 = 2;
/// reverse of an original edge
pub const REVERSED: i8 = 3;
/// for ordered edges
pub const FLATORDER: i8 = 4;
/// for ranking clusters
pub const CLUSTER_EDGE: i8 = 5;
/// concentrated multi-edges
pub const IGNORED: i8 = 6;

/* collapsed node classifications */
/// place on same rank
pub const SAMERANK: i8 = 1;
/// place on "least" rank
pub const MINRANK: i8 = 2;
/// strict version of MINRANK
pub const SOURCERANK: i8 = 3;
/// place on "greatest" rank
pub const MAXRANK: i8 = 4;
/// strict version of MAXRANK
pub const SINKRANK: i8 = 5;
/// set of collapsed leaf nodes
pub const LEAFSET: i8 = 6;
/// set of clustered nodes
pub const CLUSTER: i8 = 7;

/* type of cluster rank assignment */
pub const LOCAL: i32 = 100;
pub const GLOBAL: i32 = 101;
pub const NOCLUST: i32 = 102;

/* default attributes */
pub const DEFAULT_COLOR: &str = "black";
pub const DEFAULT_FONTSIZE: f64 = 14.0;
pub const MIN_FONTSIZE: f64 = 1.0;
pub const DEFAULT_FONTNAME: &str = "Times-Roman";
pub const DEFAULT_FILL: &str = "lightgrey";
pub const LINESPACING: f64 = 1.20;
pub const MIN_NODEHEIGHT: f64 = 0.02;
pub const MIN_NODEWIDTH: f64 = 0.01;
pub const NODENAME_ESC: &str = "\\N";
pub const DEFAULT_NODESEP: f64 = 0.25;
pub const MIN_NODESEP: f64 = 0.02;
pub const DEFAULT_RANKSEP: f64 = 0.5;
pub const MIN_RANKSEP: f64 = 0.02;

pub const SELF_EDGE_SIZE: i32 = 18;
/// for mincross
pub const MC_SCALE: i32 = 256;
pub const PORT_LABEL_DISTANCE: i32 = 10;
/// degrees; pos is CCW, neg is CW
pub const PORT_LABEL_ANGLE: i32 = -25;

/* sides (e.g. of cluster margins) */
pub const BOTTOM_IX: usize = 0;
pub const RIGHT_IX: usize = 1;
pub const TOP_IX: usize = 2;
pub const LEFT_IX: usize = 3;

/* sides of boxes for SHAPE_path */
pub const BOTTOM: u8 = 1 << BOTTOM_IX;
pub const RIGHT: u8 = 1 << RIGHT_IX;
pub const TOP: u8 = 1 << TOP_IX;
pub const LEFT: u8 = 1 << LEFT_IX;

/* for clusters */
/// cost of backward pointing edge
pub const CL_BACK: i32 = 10;
/// margin of cluster box in PS points
pub const CL_OFFSET: i32 = 8;
/// cost of cluster skeleton edge crossing
pub const CL_CROSS: i32 = 1000;

/* edge types */
pub const REGULAREDGE: i32 = 1;
pub const FLATEDGE: i32 = 2;
pub const SELFWPEDGE: i32 = 4;
pub const SELFNPEDGE: i32 = 8;
/// the OR of the above
pub const EDGETYPEMASK: i32 = 15;

/* drawing phases */
pub const GVBEGIN: i32 = 0;
pub const GVSPLINES: i32 = 1;

/* existence of labels */
pub const EDGE_LABEL: u8 = 1 << 0;
pub const HEAD_LABEL: u8 = 1 << 1;
pub const TAIL_LABEL: u8 = 1 << 2;
pub const GRAPH_LABEL: u8 = 1 << 3;
pub const NODE_XLABEL: u8 = 1 << 4;
pub const EDGE_XLABEL: u8 = 1 << 5;

/* type of graph label: GD_label_pos */
pub const LABEL_AT_BOTTOM: u8 = 0;
pub const LABEL_AT_TOP: u8 = 1;
pub const LABEL_AT_LEFT: u8 = 2;
pub const LABEL_AT_RIGHT: u8 = 4;

/* values specifying rankdir */
pub const RANKDIR_TB: i32 = 0;
pub const RANKDIR_LR: i32 = 1;
pub const RANKDIR_BT: i32 = 2;
pub const RANKDIR_RL: i32 = 3;

/* allowed charsets */
pub const CHAR_UTF8: u8 = 0;
pub const CHAR_LATIN1: u8 = 1;
pub const CHAR_BIG5: u8 = 2;

/* edge types in GD_flags */
pub const EDGETYPE_NONE: u16 = 0;
pub const EDGETYPE_LINE: u16 = 1 << 1;
pub const EDGETYPE_CURVED: u16 = 2 << 1;
pub const EDGETYPE_PLINE: u16 = 3 << 1;
pub const EDGETYPE_ORTHO: u16 = 4 << 1;
pub const EDGETYPE_SPLINE: u16 = 5 << 1;
pub const EDGETYPE_COMPOUND: u16 = 6 << 1;
/// New ranking is used
pub const NEW_RANK: u16 = 1 << 4;
