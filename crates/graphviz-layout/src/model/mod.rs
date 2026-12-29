/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/types.h, common/const.h, common/geom.h, common/textspan.h, common/arith.h.
//!
//! The records dot attaches to graphs, nodes and edges. C reaches them with macros such as `ND_rank(n)`; here the graph
//! [`Gv`](crate::graph::Gv) is indexed: `gv[n].rank`, `gv[e].minlen`, `gv[g].nodesep`. NULL pointers are `None`. Lists that end
//! in NULL in C are plain vectors: read one past the end with `get`, not by index.
pub mod consts;

use crate::text::{HTML_BF, HTML_IF, HTML_OL, HTML_S, HTML_SUB, HTML_SUP, HTML_UL};
use std::num::NonZeroU32;
use std::ops::{Add, Deref, Index, IndexMut, Sub};
use std::sync::Arc;

pub use consts::*;

macro_rules! arena_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        pub struct $name(NonZeroU32);

        impl $name {
            /// The id of the arena slot `index`; `None` when the arena is full.
            pub fn new(index: usize) -> Option<Self> {
                u32::try_from(index).ok()?.checked_add(1).and_then(NonZeroU32::new).map(Self)
            }

            /// The arena slot.
            pub fn index(self) -> usize {
                self.0.get() as usize - 1
            }
        }
    };
}

arena_id!(
    /// A graph or subgraph (`Agraph_t *`).
    GraphId
);
arena_id!(
    /// A node, also a virtual one (`Agnode_t *`). A node is the same id in all its subgraphs.
    NodeId
);
arena_id!(
    /// A text label (`textlabel_t *`). Virtual nodes and edges share the label of the original edge.
    LabelId
);

/// One half of an edge (`Agedge_t *`). The out-half and the in-half are different ids with the same record, as in C:
/// `agfstout` gives out-halves, `agfstin` gives in-halves.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct EdgeId(NonZeroU32);

impl EdgeId {
    /// The out-half of the arena slot `index`; `None` when the arena is full.
    pub fn new(index: usize) -> Option<Self> {
        let index = u32::try_from(index).ok()?.checked_add(1)?;
        NonZeroU32::new(index.checked_mul(2)?).map(Self)
    }

    /// The arena slot, the same for both halves.
    pub fn index(self) -> usize {
        (self.0.get() >> 1) as usize - 1
    }

    /// `AGTYPE(e) == AGINEDGE`
    pub fn is_in(self) -> bool {
        self.0.get() & 1 == 1
    }

    /// `AGMKOUT(e)`
    pub fn out_half(self) -> Self {
        // The slot number starts at 1, so the value stays above 0.
        NonZeroU32::new(self.0.get() & !1).map_or(self, Self)
    }

    /// `AGMKIN(e)`
    pub fn in_half(self) -> Self {
        Self(self.0 | 1)
    }

    /// `AGOPP(e)`
    pub fn opposite(self) -> Self {
        if self.is_in() {
            self.out_half()
        } else {
            self.in_half()
        }
    }
}

/// An interned string of cgraph. Two values are equal when C has the same pointer: same text and both or neither HTML.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct AgStr {
    text: Arc<str>,
    html: bool,
}

impl AgStr {
    /// `agstrdup`
    pub fn text(s: &str) -> Self {
        Self {
            text: Arc::from(s),
            html: false,
        }
    }

    /// `agstrdup_html`: `s` is the content of `<...>` without the outer brackets.
    pub fn html(s: &str) -> Self {
        Self {
            text: Arc::from(s),
            html: true,
        }
    }

    /// `aghtmlstr`
    pub fn is_html(&self) -> bool {
        self.html
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }
}

impl AsRef<[u8]> for AgStr {
    fn as_ref(&self) -> &[u8] {
        self.text.as_bytes()
    }
}

impl Deref for AgStr {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

/// `pointf`
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Pointf {
    pub x: f64,
    pub y: f64,
}

impl Pointf {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// `exch_xyf`
    pub fn exch_xy(self) -> Self {
        Self::new(self.y, self.x)
    }
}

/// `add_pointf`
impl Add for Pointf {
    type Output = Self;

    fn add(self, q: Self) -> Self {
        Self::new(self.x + q.x, self.y + q.y)
    }
}

/// `sub_pointf`
impl Sub for Pointf {
    type Output = Self;

    fn sub(self, q: Self) -> Self {
        Self::new(self.x - q.x, self.y - q.y)
    }
}

/// `point`
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// `boxf`: lower left and upper right corner.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Boxf {
    pub ll: Pointf,
    pub ur: Pointf,
}

/// The cast `(int)f`. Values out of range and NaN give `INT_MIN` on x86-64; `as i32` would saturate.
pub fn c_int(f: f64) -> i32 {
    if f > -2_147_483_649.0 && f < 2_147_483_648.0 {
        f as i32
    } else {
        i32::MIN
    }
}

/// `fmax` of glibc: the first argument for 0 and -0.
pub fn fmax(a: f64, b: f64) -> f64 {
    if a >= b || b.is_nan() { a } else { b }
}

/// `fmin` of glibc: the first argument for 0 and -0.
pub fn fmin(a: f64, b: f64) -> f64 {
    if a <= b || b.is_nan() { a } else { b }
}

/// `ROUND`: half away from zero, then a C cast to `int`.
pub fn round_int(f: f64) -> i32 {
    c_int(if f >= 0.0 { f + 0.5 } else { f - 0.5 })
}

/// `INCH2PS`
pub fn inch2ps(inches: f64) -> f64 {
    inches * 72.0
}

/// `PS2INCH`
pub fn ps2inch(points: f64) -> f64 {
    points / 72.0
}

/// `POINTS`
pub fn points(inches: f64) -> i32 {
    round_int(inches * 72.0)
}

/// The macro `MIN` for doubles. Unlike `f64::min` it gives `b` when either is NaN.
pub fn c_min(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

/// The macro `MAX` for doubles. Unlike `f64::max` it gives `b` when either is NaN.
pub fn c_max(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

/// `port`: where an edge meets a node, relative to the node's centre.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Port {
    /// aiming point relative to node center
    pub p: Pointf,
    /// slope in radians
    pub theta: f64,
    /// if set, the rectangular area that is the port target
    pub bp: Option<Boxf>,
    /// if true, edge has port info at this end
    pub defined: bool,
    /// if true, constraints such as theta are set
    pub constrained: bool,
    /// if true, clip end to node/port shape
    pub clip: bool,
    /// if true, assign compass point dynamically
    pub dyna: bool,
    /// for mincross
    pub order: u8,
    /// if port is on perimeter of node, the bitwise OR of the sides (TOP, BOTTOM, etc.) it is on
    pub side: u8,
    /// port name, if it was explicitly given
    pub name: Option<AgStr>,
}

/// `bezier`
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Bezier {
    pub list: Vec<Pointf>,
    pub sflag: u32,
    pub eflag: u32,
    pub sp: Pointf,
    pub ep: Pointf,
}

/// `splines`
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Splines {
    pub list: Vec<Bezier>,
    pub bb: Boxf,
}

/// `textfont_t`; `None` or a negative size means unspecified.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct TextFont {
    pub name: Option<AgStr>,
    pub color: Option<AgStr>,
    pub size: f64,
    /// `HTML_BF` and the other bits
    pub flags: u32,
}

impl TextFont {
    pub fn is_bold(&self) -> bool {
        self.flags & HTML_BF != 0
    }

    pub fn is_italic(&self) -> bool {
        self.flags & HTML_IF != 0
    }

    pub fn is_underlined(&self) -> bool {
        self.flags & HTML_UL != 0
    }

    pub fn is_struck_through(&self) -> bool {
        self.flags & HTML_S != 0
    }

    pub fn is_overlined(&self) -> bool {
        self.flags & HTML_OL != 0
    }

    pub fn is_superscript(&self) -> bool {
        self.flags & HTML_SUP != 0
    }

    pub fn is_subscript(&self) -> bool {
        self.flags & HTML_SUB != 0
    }
}

/// `textspan_t`: one line of text in one font.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct TextSpan {
    pub str: String,
    pub font: Arc<TextFont>,
    pub yoffset_layout: f64,
    pub yoffset_centerline: f64,
    pub size: Pointf,
    /// `l`, `n` or `r`
    pub just: u8,
}

/// The union `u` of `textlabel_t`.
#[derive(Debug)]
pub enum LabelBody {
    Text(Vec<TextSpan>),
    Html(Box<crate::html::HtmlLabel>),
}

/// `textlabel_t`
#[derive(Debug)]
pub struct TextLabel {
    pub text: String,
    pub fontname: AgStr,
    pub fontcolor: AgStr,
    pub fontsize: f64,
    /// the diagonal size of the label (estimated by layout)
    pub dimen: Pointf,
    /// the diagonal size of the space for the label, without pad and margin
    pub space: Pointf,
    /// the center of the space for the label
    pub pos: Pointf,
    pub u: LabelBody,
    /// Whether the text was written as `<...>`; stays true when it has errors and for records.
    pub html: bool,
    /// `t`, `c` or `b`
    pub valign: u8,
    /// true if position is set
    pub set: bool,
}

/// `graphviz_polygon_style_t`
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct PolygonStyle {
    pub filled: bool,
    pub radial: bool,
    pub rounded: bool,
    pub diagonals: bool,
    pub auxlabels: bool,
    pub invisible: bool,
    pub striped: bool,
    pub dotted: bool,
    pub dashed: bool,
    pub wedged: bool,
    pub underline: bool,
    pub fixedshape: bool,
    /// `DOGEAR` and the other shape values
    pub shape: u8,
}

/// `polygon_t`
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Polygon {
    /// true for symmetric shapes
    pub regular: bool,
    pub peripheries: usize,
    pub sides: usize,
    /// orientation of shape (+ve degrees)
    pub orientation: f64,
    /// distortion factor - as in trapezium
    pub distortion: f64,
    /// skew factor - as in parallelogram
    pub skew: f64,
    pub option: PolygonStyle,
    pub vertices: Vec<Pointf>,
    /// set in the shape table when the vertices come from functions (`poly_desc_t`)
    pub desc: Option<PolyDesc>,
}

/// The `poly_desc_t` values of common/shapes.c.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PolyDesc {
    Star,
    Cylinder,
}

/// `field_t`: a field of a record shape.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Field {
    /// its dimension
    pub size: Pointf,
    /// its placement in node's coordinates
    pub b: Boxf,
    /// set when the field has no parts
    pub lp: Option<LabelId>,
    /// the parts
    pub fld: Vec<Field>,
    /// user's identifier
    pub id: Option<String>,
    /// if box list is horizontal (left to right)
    pub lr: bool,
    /// sides of node exposed to field
    pub sides: u8,
}

/// `ND_shape_info`
#[derive(Clone, PartialEq, Default, Debug)]
pub enum ShapeInfo {
    #[default]
    None,
    Polygon(Box<Polygon>),
    Record(Box<Field>),
}

/// The table of functions a shape uses (`shape_functions *`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShapeFns {
    Poly,
    Point,
    Record,
    Epsf,
    Star,
    Cylinder,
}

/// `shape_desc`
#[derive(Clone, PartialEq, Debug)]
pub struct ShapeDesc {
    pub name: AgStr,
    pub fns: ShapeFns,
    /// base polygon info
    pub polygon: Option<Polygon>,
    pub usershape: bool,
}

/// `ratio_t`
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum RatioKind {
    #[default]
    None,
    Value,
    Fill,
    Compress,
    Auto,
    Expand,
}

/// `layout_t`
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Layout {
    pub quantum: f64,
    pub scale: f64,
    /// set only if ratio_kind is `Value`
    pub ratio: f64,
    pub dpi: f64,
    pub margin: Pointf,
    pub page: Pointf,
    pub size: Pointf,
    pub filled: bool,
    pub landscape: bool,
    pub centered: bool,
    pub ratio_kind: RatioKind,
}

/// Bit matrix of `adjmatrix_t`; dotgen/mincross.c has its functions.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct AdjMatrix {
    pub nrows: usize,
    pub ncols: usize,
    pub data: Vec<u8>,
}

/// A `node_t **` into one of the node arrays in [`Gv`](crate::graph::Gv). In C the ranks of a cluster point into the
/// middle of the root graph's arrays, so a write through one is seen through the other.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct VList {
    pub array: u32,
    pub offset: i32,
}

/// `rank_t`. Read and write the nodes with `Gv::rank_v` and `Gv::set_rank_v`.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Rank {
    /// number of nodes in this rank
    pub n: i32,
    /// ordered list of nodes in rank
    pub v: VList,
    /// globally allocated number of nodes
    pub an: i32,
    /// allocated list of nodes in rank
    pub av: VList,
    /// height below/above centerline
    pub ht1: f64,
    pub ht2: f64,
    /// as above, but only primitive nodes
    pub pht1: f64,
    pub pht2: f64,
    /// for transpose ()
    pub candidate: bool,
    pub valid: bool,
    /// caches number of crossings
    pub cache_nc: i64,
    pub flat: Option<Box<AdjMatrix>>,
}

/// `GD_rank`: indexed by rank number. The lowest rank can be -1 after `flat_edges` has added a rank for labels.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Ranks {
    pub base: i32,
    pub items: Vec<Rank>,
}

impl Ranks {
    pub fn new(len: usize) -> Self {
        Self {
            base: 0,
            items: vec![Rank::default(); len],
        }
    }

    pub fn get(&self, r: i32) -> Option<&Rank> {
        self.items
            .get(usize::try_from(r.checked_sub(self.base)?).ok()?)
    }

    pub fn get_mut(&mut self, r: i32) -> Option<&mut Rank> {
        self.items
            .get_mut(usize::try_from(r.checked_sub(self.base)?).ok()?)
    }
}

impl Index<i32> for Ranks {
    type Output = Rank;

    fn index(&self, r: i32) -> &Rank {
        &self.items[(r - self.base) as usize]
    }
}

impl IndexMut<i32> for Ranks {
    fn index_mut(&mut self, r: i32) -> &mut Rank {
        &mut self.items[(r - self.base) as usize]
    }
}

/// `elist`
pub type Elist = Vec<EdgeId>;

/// `Agraphinfo_t`: `gv[g].field` is `GD_field(g)`.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct GraphInfo {
    pub drawing: Option<Box<Layout>>,
    /// if the cluster has a title
    pub label: Option<LabelId>,
    /// bounding box
    pub bb: Boxf,
    /// sizes of margins for graph labels, by `BOTTOM_IX` and so on
    pub border: [Pointf; 4],
    /// `EDGE_LABEL` and the other bits
    pub has_labels: u8,
    pub has_images: bool,
    /// input character set
    pub charset: u8,
    /// `GD_rankdir2`: the effective direction in the low two bits, the one asked for in the next two
    pub rankdir2: i32,
    /// below and above extremal ranks
    pub ht1: f64,
    pub ht2: f64,
    /// `EDGETYPE_*` and `NEW_RANK`
    pub flags: u16,

    /// The clusters. C counts from 1 to `GD_n_cluster`: `GD_clust(g)[c]` is `clust[c - 1]`.
    pub clust: Vec<GraphId>,
    /// set on the root graph only, use `Gv::dot_root`
    pub dotroot: Option<GraphId>,
    pub nlist: Option<NodeId>,
    pub rank: Ranks,
    /// containing cluster (not parent subgraph)
    pub parent: Option<GraphId>,
    /// cluster nesting level (not node level!)
    pub level: i32,
    /// set leaders for min and max rank
    pub minrep: Option<NodeId>,
    pub maxrep: Option<NodeId>,
    /// connected components
    pub comp: Vec<Option<NodeId>>,
    /// set leaders
    pub minset: Option<NodeId>,
    pub maxset: Option<NodeId>,
    /// includes virtual
    pub minrank: i32,
    pub maxrank: i32,
    pub has_flat_edges: bool,
    pub showboxes: u8,
    pub nodesep: i32,
    pub ranksep: i32,
    /// left and right nodes of bounding box
    pub ln: Option<NodeId>,
    pub rn: Option<NodeId>,
    /// for clusters
    pub leader: Option<NodeId>,
    /// empty where C has NULL; indexed by rank
    pub rankleader: Vec<Option<NodeId>>,
    pub expanded: bool,
    pub installed: i8,
    pub set_type: i8,
    /// `LABEL_AT_*`
    pub label_pos: u8,
    pub exact_ranksep: bool,
}

impl GraphInfo {
    /// `GD_n_cluster`
    pub fn n_cluster(&self) -> usize {
        self.clust.len()
    }

    /// `GD_rankdir`
    pub fn rankdir(&self) -> i32 {
        self.rankdir2 & 0x3
    }

    /// `GD_flip`
    pub fn flip(&self) -> bool {
        self.rankdir2 & 1 != 0
    }

    /// `GD_realrankdir`
    pub fn realrankdir(&self) -> i32 {
        self.rankdir2 >> 2
    }

    /// `GD_realflip`
    pub fn realflip(&self) -> bool {
        self.realrankdir() & 1 != 0
    }

    /// `EDGE_TYPE`
    pub fn edge_type(&self) -> u16 {
        self.flags & (7 << 1)
    }
}

/// `Agnodeinfo_t`: `gv[n].field` is `ND_field(n)`.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct NodeInfo {
    pub shape: Option<Arc<ShapeDesc>>,
    pub shape_info: ShapeInfo,
    pub coord: Pointf,
    /// inches
    pub width: f64,
    /// inches
    pub height: f64,
    pub bb: Boxf,
    pub ht: f64,
    pub lw: f64,
    pub rw: f64,
    /// width in points with penwidth taken into account
    pub outline_width: f64,
    pub outline_height: f64,
    pub label: Option<LabelId>,
    pub xlabel: Option<LabelId>,
    /// the flat edge whose label this virtual node is
    pub alg: Option<EdgeId>,
    pub state: i8,
    pub clustnode: bool,
    pub pinned: u8,
    pub id: i32,
    pub hops: i32,
    /// inches, only while packing components
    pub pos: Option<[f64; 2]>,
    pub showboxes: u8,
    pub has_port: bool,
    pub rep: Option<NodeId>,
    pub set: Option<NodeId>,

    /// `NORMAL`, `VIRTUAL` or `SLACKNODE`
    pub node_type: i8,
    /// also used as a flag: 0 is false and 1 is true
    pub mark: usize,
    pub onstack: bool,
    /// `SAMERANK` to `CLUSTER`
    pub ranktype: i8,
    pub weight_class: i8,
    pub next: Option<NodeId>,
    pub prev: Option<NodeId>,
    pub in_: Elist,
    pub out: Elist,
    pub flat_out: Elist,
    pub flat_in: Elist,
    pub other: Elist,
    pub clust: Option<GraphId>,

    /// for union-find and collapsing nodes
    pub uf_size: i32,
    pub uf_parent: Option<NodeId>,

    /// for placing nodes
    pub rank: i32,
    /// initially, order = 1 for ordered edges
    pub order: i32,
    pub mval: f64,
    pub save_in: Elist,
    pub save_out: Elist,

    /// for network-simplex
    pub tree_in: Elist,
    pub tree_out: Elist,
    pub par: Option<EdgeId>,
    /// `ND_subtree` of common/ns.c, which C keeps in `par`: 0 for none
    pub subtree: u32,
    pub low: i32,
    pub lim: i32,
    pub priority: i32,
}

/// `Agedgeinfo_t`: `gv[e].field` is `ED_field(e)`, the same record for both halves of an edge.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct EdgeInfo {
    pub spl: Option<Box<Splines>>,
    pub tail_port: Port,
    pub head_port: Port,
    pub label: Option<LabelId>,
    pub head_label: Option<LabelId>,
    pub tail_label: Option<LabelId>,
    pub xlabel: Option<LabelId>,
    /// `NORMAL`, `VIRTUAL`, `REVERSED`, `FLATORDER`, `CLUSTER_EDGE` or `IGNORED`
    pub edge_type: i8,
    pub compound: i8,
    /// true for flat edge with adjacent nodes
    pub adjacent: bool,
    pub label_ontop: bool,
    /// for dot's shapes.c
    pub to_orig: Option<EdgeId>,
    pub alg: Option<EdgeId>,
    pub factor: f64,
    pub dist: f64,
    pub path: Vec<Pointf>,
    pub showboxes: u8,
    pub conc_opp_flag: bool,
    pub xpenalty: i16,
    pub weight: i32,
    pub cutvalue: i32,
    pub tree_index: i32,
    pub count: i16,
    pub minlen: i32,
    pub to_virt: Option<EdgeId>,
}
