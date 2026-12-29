/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, cgraph: graph.c, node.c, edge.c, subg.c, attr.c, apply.c, obj.c.
//!
//! [`Gv`] owns everything a layout works on: graphs with their subgraphs, nodes, edges and labels, and what C keeps in global
//! variables. Functions have the names of the C API. The iteration orders are those of cgraph:
//!
//! - nodes by creation, also in subgraphs;
//! - subgraphs by creation;
//! - out-edges of a node by the creation order of their heads, then of the edges; in-edges by their tails, then the edges.
//!
//! Not kept from C: ids. There they are addresses of names; here the creation order stands for it. It only has a say in which
//! of several parallel edges `agfindedge` returns.
mod attr;
pub mod list;
mod utils;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::{Bound, Index, IndexMut};

pub use attr::{Agsym, AttrKind};
pub use utils::*;

use crate::cdt::DtTree;
use crate::dotgen::mincross::MincrossOptions;
use crate::label::{ImageSizes, NoImages};
use crate::model::{
    AgStr, EdgeId, EdgeInfo, GraphId, GraphInfo, LabelId, NodeId, NodeInfo, TextLabel, VIRTUAL,
    VList,
};
use crate::text::{EstimatedText, TextMeasurer};
use attr::SymDict;

/// Why a layout stopped.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum GvError {
    /// The caller's cancel function returned true.
    Cancelled,
    /// The input needs more objects, ranks or iterations than we allow.
    Limit(String),
    /// Graphviz gives up on such input too (`graphviz_exit` or an error code).
    Failed(String),
    /// The graph attribute `layout` names an engine that is not here.
    Engine(String),
    /// A node, edge or subgraph that this graph does not have.
    Unknown(String),
}

impl std::fmt::Display for GvError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => write!(f, "layout cancelled"),
            Self::Limit(what) => write!(f, "graph too large: {what}"),
            Self::Failed(what) => write!(f, "layout failed: {what}"),
            Self::Engine(name) => write!(
                f,
                "layout engine \"{name}\" is not supported, only \"dot\" is"
            ),
            Self::Unknown(what) => write!(f, "the graph has no {what}"),
        }
    }
}

impl std::error::Error for GvError {}

pub type GvResult<T> = Result<T, GvError>;

/// `Agdesc_t`
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Agdesc {
    pub directed: bool,
    pub strict: bool,
}

impl Agdesc {
    pub const DIRECTED: Self = Self {
        directed: true,
        strict: false,
    };
    pub const STRICT_DIRECTED: Self = Self {
        directed: true,
        strict: true,
    };
    pub const UNDIRECTED: Self = Self {
        directed: false,
        strict: false,
    };
}

/// A graph, node or edge, for functions that take any object (`void *obj`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Obj {
    Graph(GraphId),
    Node(NodeId),
    Edge(EdgeId),
}

impl From<GraphId> for Obj {
    fn from(g: GraphId) -> Self {
        Self::Graph(g)
    }
}

impl From<NodeId> for Obj {
    fn from(n: NodeId) -> Self {
        Self::Node(n)
    }
}

impl From<EdgeId> for Obj {
    fn from(e: EdgeId) -> Self {
        Self::Edge(e)
    }
}

/// Order of an edge in a node's edge set: sequence of the other end, then of the edge.
type EdgeKey = (u64, u64);

/// Order of an edge in the tree that finds it by its ids: tail, whether it has a name, edge.
type EdgeIdKey = (u64, bool, u64);

/// `Agsubnode_t`: the edges of a node in one graph.
#[derive(Default)]
struct SubNode {
    out_seq: BTreeMap<EdgeKey, EdgeId>,
    in_seq: BTreeMap<EdgeKey, EdgeId>,
    /// Every search changes the shape of the tree, and that decides which of several parallel edges `agfindedge` finds.
    in_id: RefCell<DtTree<(EdgeIdKey, EdgeId)>>,
}

/// `Agraph_t`
struct GraphRec {
    name: AgStr,
    desc: Agdesc,
    root: GraphId,
    parent: Option<GraphId>,
    n_seq: BTreeMap<u64, NodeId>,
    subgraphs: Vec<GraphId>,
    subgraph_names: HashMap<AgStr, GraphId>,
    dicts: [SymDict; 3],
    attrs: Vec<AgStr>,
    /// Only in root graphs.
    closure: Closure,
    info: GraphInfo,
}

/// `Agclos_t`: what all subgraphs of a root graph share.
#[derive(Default)]
struct Closure {
    node_seq: u64,
    edge_seq: u64,
    anonymous: u64,
    node_names: HashMap<AgStr, NodeId>,
    /// names of subgraphs with the prefix of unnamed objects
    local_names: HashSet<AgStr>,
}

/// `Agnode_t`
struct NodeRec {
    name: AgStr,
    root: GraphId,
    seq: u64,
    /// The graphs that contain the node, sorted by id. A virtual node is in none.
    subnodes: Vec<(GraphId, SubNode)>,
    attrs: Vec<AgStr>,
    info: NodeInfo,
}

/// `Agedgepair_t`
struct EdgeRec {
    name: Option<AgStr>,
    seq: u64,
    tail: NodeId,
    head: NodeId,
    attrs: Vec<AgStr>,
    info: EdgeInfo,
}

/// The attributes `graph_init` looks up once (common/globals.h): `syms.n_width` is `N_width`.
#[derive(Clone, Default, Debug)]
pub struct AttrSyms {
    pub g_ordering: Option<Agsym>,
    pub g_margin: Option<Agsym>,
    pub n_height: Option<Agsym>,
    pub n_width: Option<Agsym>,
    pub n_shape: Option<Agsym>,
    pub n_fontsize: Option<Agsym>,
    pub n_fontname: Option<Agsym>,
    pub n_fontcolor: Option<Agsym>,
    pub n_label: Option<Agsym>,
    pub n_xlabel: Option<Agsym>,
    pub n_nojustify: Option<Agsym>,
    pub n_style: Option<Agsym>,
    pub n_showboxes: Option<Agsym>,
    pub n_sides: Option<Agsym>,
    pub n_peripheries: Option<Agsym>,
    pub n_ordering: Option<Agsym>,
    pub n_orientation: Option<Agsym>,
    pub n_skew: Option<Agsym>,
    pub n_distortion: Option<Agsym>,
    pub n_fixed: Option<Agsym>,
    pub n_group: Option<Agsym>,
    pub n_penwidth: Option<Agsym>,
    pub e_weight: Option<Agsym>,
    pub e_minlen: Option<Agsym>,
    pub e_fontsize: Option<Agsym>,
    pub e_fontname: Option<Agsym>,
    pub e_fontcolor: Option<Agsym>,
    pub e_label: Option<Agsym>,
    pub e_xlabel: Option<Agsym>,
    pub e_showboxes: Option<Agsym>,
    pub e_arrowsz: Option<Agsym>,
    pub e_constr: Option<Agsym>,
    pub e_label_float: Option<Agsym>,
    pub e_samehead: Option<Agsym>,
    pub e_sametail: Option<Agsym>,
    pub e_headlabel: Option<Agsym>,
    pub e_taillabel: Option<Agsym>,
    pub e_labelfontsize: Option<Agsym>,
    pub e_labelfontname: Option<Agsym>,
    pub e_labelfontcolor: Option<Agsym>,
    pub e_labeldistance: Option<Agsym>,
    pub e_labelangle: Option<Agsym>,
    pub e_tailclip: Option<Agsym>,
    pub e_headclip: Option<Agsym>,
    pub e_penwidth: Option<Agsym>,
}

impl AttrSyms {
    /// The symbol that C reads this attribute through when it sets up a node or an edge; `None` for one that it looks up by
    /// its name. The difference matters in the copy that flat edges are laid out in, where some symbols are missing.
    pub(crate) fn find(&self, kind: AttrKind, name: &str) -> Option<Option<Agsym>> {
        Some(match (kind, name) {
            (AttrKind::Node, "height") => self.n_height,
            (AttrKind::Node, "width") => self.n_width,
            (AttrKind::Node, "shape") => self.n_shape,
            (AttrKind::Node, "fontsize") => self.n_fontsize,
            (AttrKind::Node, "fontname") => self.n_fontname,
            (AttrKind::Node, "fontcolor") => self.n_fontcolor,
            (AttrKind::Node, "label") => self.n_label,
            (AttrKind::Node, "xlabel") => self.n_xlabel,
            (AttrKind::Node, "nojustify") => self.n_nojustify,
            (AttrKind::Node, "style") => self.n_style,
            (AttrKind::Node, "showboxes") => self.n_showboxes,
            (AttrKind::Node, "sides") => self.n_sides,
            (AttrKind::Node, "peripheries") => self.n_peripheries,
            (AttrKind::Node, "orientation") => self.n_orientation,
            (AttrKind::Node, "skew") => self.n_skew,
            (AttrKind::Node, "distortion") => self.n_distortion,
            (AttrKind::Node, "fixedsize") => self.n_fixed,
            (AttrKind::Node, "penwidth") => self.n_penwidth,
            (AttrKind::Edge, "fontsize") => self.e_fontsize,
            (AttrKind::Edge, "fontname") => self.e_fontname,
            (AttrKind::Edge, "fontcolor") => self.e_fontcolor,
            (AttrKind::Edge, "label") => self.e_label,
            (AttrKind::Edge, "xlabel") => self.e_xlabel,
            (AttrKind::Edge, "labelfloat") => self.e_label_float,
            (AttrKind::Edge, "headlabel") => self.e_headlabel,
            (AttrKind::Edge, "taillabel") => self.e_taillabel,
            (AttrKind::Edge, "labelfontsize") => self.e_labelfontsize,
            (AttrKind::Edge, "labelfontname") => self.e_labelfontname,
            (AttrKind::Edge, "labelfontcolor") => self.e_labelfontcolor,
            (AttrKind::Edge, "headclip") => self.e_headclip,
            (AttrKind::Edge, "tailclip") => self.e_tailclip,
            (AttrKind::Edge, "arrowsize") => self.e_arrowsz,
            (AttrKind::Edge, "penwidth") => self.e_penwidth,
            _ => return None,
        })
    }
}

/// Graphs and the state of a layout. Index it for the records: `gv[n]` is the node's `Agnodeinfo_t`.
pub struct Gv {
    graphs: Vec<GraphRec>,
    nodes: Vec<NodeRec>,
    edges: Vec<EdgeRec>,
    labels: Vec<TextLabel>,
    node_arrays: Vec<Vec<Option<NodeId>>>,
    cancel: Option<Box<dyn Fn() -> bool>>,
    pub(crate) budget: Budget,

    /// `agwarningf` and `agerrorf` output
    pub messages: Vec<String>,
    pub syms: AttrSyms,
    /// `Concentrate`: if parallel edges should be merged
    pub concentrate: bool,
    /// `CL_type`: `LOCAL`, `GLOBAL` or `NOCLUST`
    pub cl_type: i32,
    /// `State`: last finished phase
    pub state: i32,
    /// `EdgeLabelsDone`: true if edge labels have been positioned
    pub edge_labels_done: bool,
    pub(crate) mincross: MincrossOptions,
    pub(crate) measurer: Box<dyn TextMeasurer>,
    pub(crate) images: Box<dyn ImageSizes>,
    /// `Cmark` of dotgen/decomp.c
    pub(crate) cmark: usize,
    /// `id` in `weak` of dotgen/rank.c
    pub(crate) weak_id: usize,
}

/// The bytes left for texts and shapes. A default or an escape such as "\G" repeats what the source has once, so that
/// the size of the source bounds nothing.
pub(crate) struct Budget(Cell<usize>);

impl Default for Budget {
    fn default() -> Self {
        Self(Cell::new(Self::MOST_BYTES))
    }
}

impl Budget {
    const MOST_BYTES: usize = 192 << 20;

    pub(crate) fn spend(&self, bytes: usize) {
        self.0.set(self.0.get().saturating_sub(bytes));
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.get() == 0
    }
}

/// More objects than this are refused, so that hostile input cannot take all memory.
const MAX_OBJECTS: usize = 1 << 18;

impl Index<GraphId> for Gv {
    type Output = GraphInfo;

    fn index(&self, g: GraphId) -> &GraphInfo {
        &self.graphs[g.index()].info
    }
}

impl IndexMut<GraphId> for Gv {
    fn index_mut(&mut self, g: GraphId) -> &mut GraphInfo {
        &mut self.graphs[g.index()].info
    }
}

impl Index<NodeId> for Gv {
    type Output = NodeInfo;

    fn index(&self, n: NodeId) -> &NodeInfo {
        &self.nodes[n.index()].info
    }
}

impl IndexMut<NodeId> for Gv {
    fn index_mut(&mut self, n: NodeId) -> &mut NodeInfo {
        &mut self.nodes[n.index()].info
    }
}

impl Index<EdgeId> for Gv {
    type Output = EdgeInfo;

    fn index(&self, e: EdgeId) -> &EdgeInfo {
        &self.edges[e.index()].info
    }
}

impl IndexMut<EdgeId> for Gv {
    fn index_mut(&mut self, e: EdgeId) -> &mut EdgeInfo {
        &mut self.edges[e.index()].info
    }
}

impl Index<LabelId> for Gv {
    type Output = TextLabel;

    fn index(&self, l: LabelId) -> &TextLabel {
        &self.labels[l.index()]
    }
}

impl IndexMut<LabelId> for Gv {
    fn index_mut(&mut self, l: LabelId) -> &mut TextLabel {
        &mut self.labels[l.index()]
    }
}

fn too_many(what: &str) -> GvError {
    GvError::Limit(format!("more than {MAX_OBJECTS} {what}"))
}

/// Checks for the public interface; the functions of cgraph need objects that exist.
impl Gv {
    pub(crate) fn has_graph(&self, g: GraphId) -> bool {
        g.index() < self.graphs.len()
    }

    pub(crate) fn has_node(&self, n: NodeId) -> bool {
        n.index() < self.nodes.len()
    }

    pub(crate) fn has_edge(&self, e: EdgeId) -> bool {
        e.index() < self.edges.len()
    }
}

impl Default for Gv {
    fn default() -> Self {
        Self::new()
    }
}

/// Cancellation, messages and storage that C gets from `malloc`.
impl Gv {
    /// Estimates text sizes as Graphviz does without a text plugin, and knows no images.
    pub fn new() -> Self {
        Self {
            graphs: Vec::new(),
            nodes: Vec::new(),
            edges: Vec::new(),
            labels: Vec::new(),
            node_arrays: Vec::new(),
            cancel: None,
            budget: Budget::default(),
            messages: Vec::new(),
            syms: AttrSyms::default(),
            concentrate: false,
            cl_type: 0,
            state: 0,
            edge_labels_done: false,
            mincross: MincrossOptions::default(),
            measurer: Box::new(EstimatedText),
            images: Box::new(NoImages),
            cmark: 0,
            weak_id: 0,
        }
    }

    /// Sets the function that long loops ask whether to stop.
    pub fn set_cancel(&mut self, cancel: Box<dyn Fn() -> bool>) {
        self.cancel = Some(cancel);
    }

    pub fn set_measurer(&mut self, measurer: Box<dyn TextMeasurer>) {
        self.measurer = measurer;
    }

    pub fn set_images(&mut self, images: Box<dyn ImageSizes>) {
        self.images = images;
    }

    /// Fails when the caller wants to stop.
    pub fn poll(&self) -> GvResult<()> {
        if self.cancel.as_ref().is_some_and(|cancel| cancel()) {
            return Err(GvError::Cancelled);
        }
        if self.budget.is_empty() {
            let most = Budget::MOST_BYTES >> 20;
            return Err(GvError::Limit(format!(
                "the labels and shapes take more than {most} MiB"
            )));
        }
        Ok(())
    }

    /// `agwarningf` and `agerrorf`
    pub fn warn(&mut self, message: impl Into<String>) {
        const MAX_MESSAGES: usize = 1000;
        if self.messages.len() < MAX_MESSAGES {
            self.messages.push(message.into());
        }
    }

    pub fn new_label(&mut self, label: TextLabel) -> GvResult<LabelId> {
        let id = LabelId::new(self.labels.len()).ok_or_else(|| too_many("labels"))?;
        self.labels.push(label);
        Ok(id)
    }

    /// A zeroed `node_t **` array for `rank_t`.
    pub fn new_node_array(&mut self, len: usize) -> VList {
        let array = u32::try_from(self.node_arrays.len()).unwrap_or(u32::MAX);
        self.node_arrays.push(vec![None; len]);
        VList { array, offset: 0 }
    }

    /// `list[i]`; `None` also outside of the array.
    pub fn vlist_get(&self, list: VList, i: i32) -> Option<NodeId> {
        let array = self.node_arrays.get(list.array as usize)?;
        *array.get(usize::try_from(i64::from(list.offset) + i64::from(i)).ok()?)?
    }

    /// `list[i] = n`. The array grows when needed: C reallocates it in `make_vn_slot`.
    pub fn vlist_set(&mut self, list: VList, i: i32, n: Option<NodeId>) {
        let Ok(at) = usize::try_from(i64::from(list.offset) + i64::from(i)) else {
            return;
        };
        let Some(array) = self.node_arrays.get_mut(list.array as usize) else {
            return;
        };
        if at >= array.len() {
            array.resize(at + 1, None);
        }
        array[at] = n;
    }

    /// `GD_rank(g)[r].v[i]`
    pub fn rank_v(&self, g: GraphId, r: i32, i: i32) -> Option<NodeId> {
        self.vlist_get(self[g].rank.get(r)?.v, i)
    }

    /// `GD_rank(g)[r].v[i] = n`
    pub fn set_rank_v(&mut self, g: GraphId, r: i32, i: i32, n: Option<NodeId>) {
        let list = self[g].rank[r].v;
        self.vlist_set(list, i, n);
    }
}

/// Graphs: cgraph/graph.c, subg.c, obj.c.
impl Gv {
    /// `agopen`
    pub fn agopen(&mut self, name: &str, desc: Agdesc) -> GvResult<GraphId> {
        let g = self.next_graph_id()?;
        self.push_graph(g, g, None, AgStr::text(name), desc);
        Ok(g)
    }

    fn next_graph_id(&self) -> GvResult<GraphId> {
        if self.graphs.len() >= MAX_OBJECTS {
            return Err(too_many("graphs"));
        }
        GraphId::new(self.graphs.len()).ok_or_else(|| too_many("graphs"))
    }

    fn push_graph(
        &mut self,
        g: GraphId,
        root: GraphId,
        parent: Option<GraphId>,
        name: AgStr,
        desc: Agdesc,
    ) {
        debug_assert_eq!(g.index(), self.graphs.len());
        // agmakeattrs: the values the parent sees
        let attrs = parent.map_or_else(Vec::new, |parent| {
            self.default_attrs(parent, AttrKind::Graph)
        });
        self.graphs.push(GraphRec {
            name,
            desc,
            root,
            parent,
            n_seq: BTreeMap::new(),
            subgraphs: Vec::new(),
            subgraph_names: HashMap::new(),
            dicts: Default::default(),
            attrs,
            closure: Closure::default(),
            info: GraphInfo::default(),
        });
    }

    /// `agsubg(g, name, cflag)`: a direct subgraph by name.
    pub fn agfindsubg(&self, g: GraphId, name: &str) -> Option<GraphId> {
        self.graphs[g.index()]
            .subgraph_names
            .get(&AgStr::text(name))
            .copied()
    }

    /// `agsubg(g, name, 1)`: finds or creates a direct subgraph; without a name always creates one.
    pub fn agsubg(&mut self, g: GraphId, name: Option<&str>) -> GvResult<GraphId> {
        if let Some(found) = name.and_then(|name| self.agfindsubg(g, name)) {
            return Ok(found);
        }
        let sub = self.next_graph_id()?;
        let root = self.agroot(g);
        if let Some(name) = name {
            self.map_local_name(root, name);
        }
        let key = name.map_or_else(|| self.anonymous_name(root), AgStr::text);
        let desc = self.graphs[g.index()].desc;
        self.push_graph(sub, root, Some(g), key.clone(), desc);
        let parent = &mut self.graphs[g.index()];
        parent.subgraphs.push(sub);
        parent.subgraph_names.insert(key, sub);
        Ok(sub)
    }

    /// `agmapnametoid`: a name that looks like that of an unnamed object gets an id of its own, once.
    fn map_local_name(&mut self, root: GraphId, name: &str) {
        let closure = &mut self.graphs[root.index()].closure;
        if name.starts_with('%') && closure.local_names.insert(AgStr::text(name)) {
            closure.anonymous += 1;
        }
    }

    fn anonymous_name(&mut self, root: GraphId) -> AgStr {
        let closure = &mut self.graphs[root.index()].closure;
        let id = closure.anonymous * 2 + 1;
        closure.anonymous += 1;
        AgStr::text(&format!("%{id}"))
    }

    /// `agroot(g)`
    pub fn agroot(&self, g: GraphId) -> GraphId {
        self.graphs[g.index()].root
    }

    /// `agroot(n)`, `agraphof(n)`
    pub fn node_root(&self, n: NodeId) -> GraphId {
        self.nodes[n.index()].root
    }

    /// `agroot(e)`, `agraphof(e)`
    pub fn edge_root(&self, e: EdgeId) -> GraphId {
        self.node_root(self.agtail(e))
    }

    /// `dot_root(g)`; the root itself until the layout has set it
    pub fn dot_root(&self, g: GraphId) -> GraphId {
        let root = self.agroot(g);
        self[root].dotroot.unwrap_or(root)
    }

    /// `dot_root(n)`
    pub fn dot_root_of_node(&self, n: NodeId) -> GraphId {
        self.dot_root(self.node_root(n))
    }

    /// `agparent`
    pub fn agparent(&self, g: GraphId) -> Option<GraphId> {
        self.graphs[g.index()].parent
    }

    /// `agfstsubg` and `agnxtsubg`: the direct subgraphs in order.
    pub fn agsubgs(&self, g: GraphId) -> &[GraphId] {
        &self.graphs[g.index()].subgraphs
    }

    /// `agnameof(g)`
    pub fn agnameof_graph(&self, g: GraphId) -> &AgStr {
        &self.graphs[g.index()].name
    }

    pub fn agisdirected(&self, g: GraphId) -> bool {
        self.graphs[g.index()].desc.directed
    }

    pub fn agisstrict(&self, g: GraphId) -> bool {
        self.graphs[g.index()].desc.strict
    }

    /// `agnnodes`
    pub fn agnnodes(&self, g: GraphId) -> usize {
        self.graphs[g.index()].n_seq.len()
    }

    /// Takes a subgraph out of its parent and frees it, like `agdelsubg` and `agclose`. Its nodes and edges stay in the
    /// parent. Freeing a root graph makes its ids invalid.
    pub fn agclose(&mut self, g: GraphId) {
        let mut todo = vec![g];
        while let Some(sub) = todo.pop() {
            todo.extend_from_slice(self.agsubgs(sub));
            let members: Vec<NodeId> = self.graphs[sub.index()].n_seq.values().copied().collect();
            for n in members {
                self.remove_subnode(sub, n);
            }
            let rec = &mut self.graphs[sub.index()];
            rec.n_seq = BTreeMap::new();
            rec.subgraphs = Vec::new();
            rec.subgraph_names = HashMap::new();
            rec.closure = Closure::default();
            rec.attrs = Vec::new();
            rec.dicts = Default::default();
            rec.info = GraphInfo::default();
        }
        if let Some(parent) = self.agparent(g) {
            let name = self.agnameof_graph(g).clone();
            let rec = &mut self.graphs[parent.index()];
            rec.subgraphs.retain(|&sub| sub != g);
            rec.subgraph_names.remove(&name);
        }
    }

    /// `agcontains`: whether the graph, node or edge is in `g`.
    pub fn agcontains(&self, g: GraphId, obj: impl Into<Obj>) -> bool {
        match obj.into() {
            Obj::Graph(sub) => {
                std::iter::successors(Some(sub), |&sub| self.agparent(sub)).any(|sub| sub == g)
            }
            Obj::Node(n) => self.agsubrep(g, n).is_some(),
            Obj::Edge(e) => self.agfindsubedge(g, e).is_some(),
        }
    }

    /// Whether `sub` is `g` or below it.
    fn is_within(&self, sub: GraphId, g: GraphId) -> bool {
        self.agcontains(g, sub)
    }
}

/// Nodes: cgraph/node.c.
impl Gv {
    fn agsubrep(&self, g: GraphId, n: NodeId) -> Option<&SubNode> {
        let subnodes = &self.nodes[n.index()].subnodes;
        let at = subnodes.binary_search_by_key(&g, |(g, _)| *g).ok()?;
        Some(&subnodes[at].1)
    }

    fn agsubrep_mut(&mut self, g: GraphId, n: NodeId) -> Option<&mut SubNode> {
        let subnodes = &mut self.nodes[n.index()].subnodes;
        let at = subnodes.binary_search_by_key(&g, |(g, _)| *g).ok()?;
        Some(&mut subnodes[at].1)
    }

    fn install_node(&mut self, g: GraphId, n: NodeId) {
        let subnodes = &mut self.nodes[n.index()].subnodes;
        if let Err(at) = subnodes.binary_search_by_key(&g, |(g, _)| *g) {
            subnodes.insert(at, (g, SubNode::default()));
            let seq = self.nodes[n.index()].seq;
            self.graphs[g.index()].n_seq.insert(seq, n);
        }
    }

    fn remove_subnode(&mut self, g: GraphId, n: NodeId) {
        self.nodes[n.index()]
            .subnodes
            .retain(|(graph, _)| *graph != g);
        let seq = self.nodes[n.index()].seq;
        self.graphs[g.index()].n_seq.remove(&seq);
    }

    fn push_node(&mut self, rec: NodeRec) -> GvResult<NodeId> {
        if self.nodes.len() >= MAX_OBJECTS {
            return Err(too_many("nodes"));
        }
        let n = NodeId::new(self.nodes.len()).ok_or_else(|| too_many("nodes"))?;
        self.nodes.push(rec);
        Ok(n)
    }

    /// `agnode(g, name, 0)`
    pub fn agfindnode(&self, g: GraphId, name: &str) -> Option<NodeId> {
        let root = self.agroot(g);
        let n = *self.graphs[root.index()]
            .closure
            .node_names
            .get(&AgStr::text(name))?;
        self.agsubrep(g, n).map(|_| n)
    }

    /// `agnode(g, name, 1)`: finds or creates a node and puts it in `g`; without a name always creates one.
    pub fn agnode(&mut self, g: GraphId, name: Option<&str>) -> GvResult<NodeId> {
        let root = self.agroot(g);
        let known = name.and_then(|name| self.agfindnode(root, name));
        if let Some(n) = known {
            self.agsubnode(g, n);
            return Ok(n);
        }
        let name = name.map_or_else(|| self.anonymous_name(root), AgStr::text);
        let closure = &mut self.graphs[root.index()].closure;
        closure.node_seq += 1;
        let seq = closure.node_seq;
        let attrs = self.default_attrs(g, AttrKind::Node);
        let rec = NodeRec {
            name: name.clone(),
            root,
            seq,
            subnodes: Vec::new(),
            attrs,
            info: NodeInfo::default(),
        };
        let n = self.push_node(rec)?;
        self.graphs[root.index()].closure.node_names.insert(name, n);
        self.agsubnode(g, n);
        Ok(n)
    }

    /// A node that is in no graph, as `virtual_node` of dotgen/fastgr.c allocates it.
    pub fn new_loose_node(&mut self, g: GraphId) -> GvResult<NodeId> {
        let root = self.agroot(g);
        let info = NodeInfo {
            node_type: VIRTUAL,
            ..NodeInfo::default()
        };
        let name = AgStr::text("virtual");
        self.push_node(NodeRec {
            name,
            root,
            seq: 0,
            subnodes: Vec::new(),
            attrs: Vec::new(),
            info,
        })
    }

    /// `agsubnode(g, n, 1)`: puts a node of the root graph into `g` and the graphs between.
    pub fn agsubnode(&mut self, g: GraphId, n: NodeId) {
        let mut next = Some(g);
        while let Some(graph) = next.filter(|&graph| self.agsubrep(graph, n).is_none()) {
            self.install_node(graph, n);
            next = self.agparent(graph);
        }
    }

    /// `agfstnode`
    pub fn agfstnode(&self, g: GraphId) -> Option<NodeId> {
        self.graphs[g.index()].n_seq.values().next().copied()
    }

    /// The nodes of `g` in order, for loops that do not change the set.
    pub fn agnodes(&self, g: GraphId) -> Vec<NodeId> {
        self.graphs[g.index()].n_seq.values().copied().collect()
    }

    /// `agnameof(n)`
    pub fn agnameof(&self, n: NodeId) -> &AgStr {
        &self.nodes[n.index()].name
    }

    /// `AGSEQ(n)`
    pub fn node_seq(&self, n: NodeId) -> u64 {
        self.nodes[n.index()].seq
    }

    /// `agdelnode`: takes `n` and its edges out of `g` and the subgraphs of `g`.
    pub fn agdelnode(&mut self, g: GraphId, n: NodeId) {
        let holders: Vec<GraphId> = self.nodes[n.index()]
            .subnodes
            .iter()
            .map(|&(sub, _)| sub)
            .filter(|&sub| self.is_within(sub, g))
            .collect();
        for sub in holders {
            let edges: Vec<EdgeId> = self
                .agsubrep(sub, n)
                .map(|sn| {
                    sn.out_seq
                        .values()
                        .chain(sn.in_seq.values())
                        .copied()
                        .collect()
                })
                .unwrap_or_default();
            for e in edges {
                self.remove_edge_image(sub, e);
            }
            self.remove_subnode(sub, n);
        }
        let root = self.agroot(g);
        if g == root {
            let name = self.agnameof(n).clone();
            self.graphs[root.index()].closure.node_names.remove(&name);
        }
    }
}

/// Edges: cgraph/edge.c.
impl Gv {
    /// `agtail`
    pub fn agtail(&self, e: EdgeId) -> NodeId {
        self.edges[e.index()].tail
    }

    /// `aghead`
    pub fn aghead(&self, e: EdgeId) -> NodeId {
        self.edges[e.index()].head
    }

    /// `agtail(e) = n`
    pub fn set_agtail(&mut self, e: EdgeId, n: NodeId) {
        self.edges[e.index()].tail = n;
    }

    /// `aghead(e) = n`
    pub fn set_aghead(&mut self, e: EdgeId, n: NodeId) {
        self.edges[e.index()].head = n;
    }

    /// `AGSEQ(e)`
    pub fn edge_seq(&self, e: EdgeId) -> u64 {
        self.edges[e.index()].seq
    }

    /// `agnameof(e)`, the edge's key
    pub fn agnameof_edge(&self, e: EdgeId) -> Option<&AgStr> {
        self.edges[e.index()].name.as_ref()
    }

    fn out_key(&self, e: EdgeId) -> EdgeKey {
        (self.node_seq(self.aghead(e)), self.edge_seq(e))
    }

    fn in_key(&self, e: EdgeId) -> EdgeKey {
        (self.node_seq(self.agtail(e)), self.edge_seq(e))
    }

    /// `agfstout`
    pub fn agfstout(&self, g: GraphId, n: NodeId) -> Option<EdgeId> {
        self.agsubrep(g, n)?.out_seq.values().next().copied()
    }

    /// `agnxtout`
    pub fn agnxtout(&self, g: GraphId, e: EdgeId) -> Option<EdgeId> {
        let after = (Bound::Excluded(self.out_key(e)), Bound::Unbounded);
        self.agsubrep(g, self.agtail(e))?
            .out_seq
            .range(after)
            .next()
            .map(|(_, &e)| e)
    }

    /// `agfstin`
    pub fn agfstin(&self, g: GraphId, n: NodeId) -> Option<EdgeId> {
        self.agsubrep(g, n)?.in_seq.values().next().copied()
    }

    /// `agnxtin`
    pub fn agnxtin(&self, g: GraphId, e: EdgeId) -> Option<EdgeId> {
        let after = (Bound::Excluded(self.in_key(e)), Bound::Unbounded);
        self.agsubrep(g, self.aghead(e))?
            .in_seq
            .range(after)
            .next()
            .map(|(_, &e)| e)
    }

    /// `e->node`: the end that is not the owner of this half.
    fn other_node(&self, e: EdgeId) -> NodeId {
        if e.is_in() {
            self.agtail(e)
        } else {
            self.aghead(e)
        }
    }

    /// `agfstedge`
    pub fn agfstedge(&self, g: GraphId, n: NodeId) -> Option<EdgeId> {
        self.agfstout(g, n).or_else(|| self.agfstin(g, n))
    }

    /// `agnxtedge`: out-edges, then in-edges without loops.
    pub fn agnxtedge(&self, g: GraphId, e: EdgeId, n: NodeId) -> Option<EdgeId> {
        let mut next = if e.is_in() {
            self.agnxtin(g, e)
        } else {
            let out = self.agnxtout(g, e);
            if out.is_some() {
                return out;
            }
            self.agfstin(g, n)
        };
        while let Some(e) = next.filter(|&e| self.other_node(e) == n) {
            next = self.agnxtin(g, e);
        }
        next
    }

    /// The out-edges of `n` in order, for loops that do not change the set.
    pub fn agoutedges(&self, g: GraphId, n: NodeId) -> Vec<EdgeId> {
        self.agsubrep(g, n)
            .map(|sn| sn.out_seq.values().copied().collect())
            .unwrap_or_default()
    }

    /// The in-edges of `n` in order, for loops that do not change the set.
    pub fn aginedges(&self, g: GraphId, n: NodeId) -> Vec<EdgeId> {
        self.agsubrep(g, n)
            .map(|sn| sn.in_seq.values().copied().collect())
            .unwrap_or_default()
    }

    fn id_key(&self, e: EdgeId) -> EdgeIdKey {
        // Unnamed edges have small ids; that of a named one is the address of the name.
        (
            self.node_seq(self.agtail(e)),
            self.agnameof_edge(e).is_some(),
            self.edge_seq(e),
        )
    }

    /// `agfindedge_by_key`: gives in-halves, as in C. Without a key any edge will do.
    fn find_edge_by_key(
        &self,
        g: GraphId,
        t: NodeId,
        h: NodeId,
        key: Option<&AgStr>,
    ) -> Option<EdgeId> {
        let seq = self.node_seq(t);
        let sn = self.agsubrep(g, h)?;
        if key.is_some() {
            let mut parallel = sn.in_seq.range((seq, 0)..=(seq, u64::MAX)).map(|(_, &e)| e);
            let e = parallel.find(|&e| self.agnameof_edge(e) == key);
            return e.and_then(|e| self.agfindsubedge(g, e));
        }
        let mut tree = sn.in_id.borrow_mut();
        let at = tree.dtmatch(|((tail, ..), _)| seq.cmp(tail))?;
        Some(tree.item(at).1)
    }

    fn probe_edge(&self, g: GraphId, t: NodeId, h: NodeId, key: Option<&AgStr>) -> Option<EdgeId> {
        self.find_edge_by_key(g, t, h, key).or_else(|| {
            if self.agisdirected(g) {
                return None;
            }
            self.find_edge_by_key(g, h, t, key)
        })
    }

    /// `agfindedge(g, t, h)`: the in-half of an edge between the nodes.
    pub fn agfindedge(&self, g: GraphId, t: NodeId, h: NodeId) -> Option<EdgeId> {
        self.probe_edge(g, t, h, None)
    }

    /// `agedge(g, t, h, name, 1)`: finds or creates an edge. `None` when a strict graph has no place for it.
    pub fn agedge(
        &mut self,
        g: GraphId,
        t: NodeId,
        h: NodeId,
        name: Option<&str>,
    ) -> GvResult<Option<EdgeId>> {
        let key = name.map(AgStr::text);
        if key.is_some() || self.agisstrict(g) {
            if let Some(e) = self.probe_edge(g, t, h, key.as_ref()) {
                return Ok(Some(e));
            }
            if let Some(e) = self.probe_edge(self.agroot(g), t, h, key.as_ref()) {
                self.install_edge(g, e);
                return Ok(Some(e));
            }
        }
        if self.agisstrict(g) && self.find_edge_by_key(g, t, h, None).is_some() {
            return Ok(None);
        }
        self.new_edge(g, t, h, key).map(Some)
    }

    fn push_edge(&mut self, rec: EdgeRec) -> GvResult<EdgeId> {
        if self.edges.len() >= MAX_OBJECTS {
            return Err(too_many("edges"));
        }
        let e = EdgeId::new(self.edges.len()).ok_or_else(|| too_many("edges"))?;
        self.edges.push(rec);
        Ok(e)
    }

    fn new_edge(
        &mut self,
        g: GraphId,
        t: NodeId,
        h: NodeId,
        name: Option<AgStr>,
    ) -> GvResult<EdgeId> {
        self.agsubnode(g, t);
        self.agsubnode(g, h);
        let root = self.agroot(g);
        let closure = &mut self.graphs[root.index()].closure;
        closure.edge_seq += 1;
        // Unnamed edges take an id from the same counter as unnamed nodes and graphs.
        closure.anonymous += u64::from(name.is_none());
        let seq = closure.edge_seq;
        let attrs = self.default_attrs(g, AttrKind::Edge);
        let e = self.push_edge(EdgeRec {
            name,
            seq,
            tail: t,
            head: h,
            attrs,
            info: EdgeInfo::default(),
        })?;
        self.install_edge(g, e);
        Ok(e)
    }

    /// An edge that is in no graph, as `new_virtual_edge` of dotgen/fastgr.c allocates it.
    pub fn new_loose_edge(&mut self, t: NodeId, h: NodeId, seq: u64) -> GvResult<EdgeId> {
        self.push_edge(EdgeRec {
            name: None,
            seq,
            tail: t,
            head: h,
            attrs: Vec::new(),
            info: EdgeInfo::default(),
        })
    }

    /// `installedge`
    fn install_edge(&mut self, g: GraphId, e: EdgeId) {
        let (tail, head) = (self.agtail(e), self.aghead(e));
        let (out_key, in_key, id_key) = (self.out_key(e), self.in_key(e), self.id_key(e));
        let mut next = Some(g);
        while let Some(graph) = next {
            self.agsubnode(graph, tail);
            self.agsubnode(graph, head);
            if self.agfindsubedge(graph, e).is_some() {
                return;
            }
            if let Some(sn) = self.agsubrep_mut(graph, tail) {
                sn.out_seq.insert(out_key, e.out_half());
            }
            if let Some(sn) = self.agsubrep_mut(graph, head) {
                sn.in_seq.insert(in_key, e.in_half());
                sn.in_id
                    .get_mut()
                    .insert_in_set((id_key, e.in_half()), |(key, _)| id_key.cmp(key));
            }
            next = self.agparent(graph);
        }
    }

    /// `agsubedge(g, e, 0)`
    pub fn agfindsubedge(&self, g: GraphId, e: EdgeId) -> Option<EdgeId> {
        let id_key = self.id_key(e);
        let mut tree = self.agsubrep(g, self.aghead(e))?.in_id.borrow_mut();
        let at = tree.dtmatch(|(key, _)| id_key.cmp(key))?;
        (tree.item(at).1.index() == e.index()).then_some(e)
    }

    /// `agsubedge(g, e, 1)`: puts an edge of the root graph and its nodes into `g` and the graphs between.
    pub fn agsubedge(&mut self, g: GraphId, e: EdgeId) {
        self.install_edge(g, e);
    }

    /// `graphviz_node_induce`: adds the edges of `edgeset` between nodes of `g` to `g`.
    pub fn node_induce(&mut self, g: GraphId, edgeset: GraphId) {
        if g == edgeset {
            return;
        }
        for n in self.agnodes(g) {
            for e in self.agoutedges(edgeset, n) {
                if self.agcontains(g, self.aghead(e)) {
                    self.agsubedge(g, e);
                }
            }
        }
    }

    /// `agdeledgeimage`
    fn remove_edge_image(&mut self, g: GraphId, e: EdgeId) {
        let (tail, head) = (self.agtail(e), self.aghead(e));
        let (out_key, in_key, id_key) = (self.out_key(e), self.in_key(e), self.id_key(e));
        if let Some(sn) = self.agsubrep_mut(g, tail) {
            sn.out_seq.remove(&out_key);
        }
        if let Some(sn) = self.agsubrep_mut(g, head) {
            sn.in_seq.remove(&in_key);
            sn.in_id.get_mut().dtdelete(|(key, _)| id_key.cmp(key));
        }
    }

    /// `agdeledge`: takes `e` out of `g` and the subgraphs of `g`.
    pub fn agdeledge(&mut self, g: GraphId, e: EdgeId) {
        let holders: Vec<GraphId> = self.nodes[self.aghead(e).index()]
            .subnodes
            .iter()
            .map(|&(sub, _)| sub)
            .filter(|&sub| self.is_within(sub, g) && self.agfindsubedge(sub, e).is_some())
            .collect();
        for sub in holders {
            self.remove_edge_image(sub, e);
        }
    }
}

#[cfg(test)]
mod tests;
