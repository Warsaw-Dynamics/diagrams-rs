/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/ns.c.
//!
//! Network Simplex algorithm for ranking nodes of a DAG. The graph is the fast graph: nodes from `GD_nlist` on, linked with
//! `ND_next`, and edges in `ND_out` and `ND_in`. Recursive functions of the original are loops here.
//! They work on a copy, [`Net`], which holds only what they need: that is several times faster in large graphs.
mod net;
#[cfg(test)]
mod tests;

use crate::graph::{Gv, GvError, GvResult, atoi, qsort};
use crate::model::{EdgeId, GraphId, NORMAL, NodeId};
use net::Net;

/// How `rank` spreads the nodes once the cost is minimal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Balance {
    /// 0
    None,
    /// 1: top to bottom, to less crowded ranks
    TopBottom,
    /// 2: left to right, for x coordinates
    LeftRight,
}

/// What `rank2` returns in C as 0, 1 or 2.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RankOutcome {
    Done,
    NotConnected,
    Broken,
}

const SEARCHSIZE: i32 = 30;

/// More ranks than this are refused: memory and time grow with them, not with the size of the input.
pub const MAX_RANKS: i32 = 1 << 16;

struct Ctx {
    tree_edge: Vec<EdgeId>,
    /// search index for enter_edge
    s_i: usize,
    n_nodes: usize,
    search_size: i32,
}

/// What is left of the steps that a walk through a tree can take. C trusts its lists: when some edge leads out of them, as
/// with a node in clusters that exclude each other, the tree can have a cycle, and the walk would not end.
struct Steps(usize);

impl Steps {
    fn new(gv: &Net) -> Self {
        Self(gv.object_count())
    }

    fn take(&mut self) -> GvResult<()> {
        self.0 = self
            .0
            .checked_sub(1)
            .ok_or_else(|| GvError::Failed("network simplex: the tree has a cycle".to_owned()))?;
        Ok(())
    }
}

fn length(gv: &Net, e: EdgeId) -> i32 {
    gv[gv.aghead(e)].rank.wrapping_sub(gv[gv.agtail(e)].rank)
}

fn slack(gv: &Net, e: EdgeId) -> i32 {
    length(gv, e).wrapping_sub(gv[e].minlen)
}

fn seq(a: i32, b: i32, c: i32) -> bool {
    a <= b && b <= c
}

fn is_tree_edge(gv: &Net, e: EdgeId) -> bool {
    gv[e].tree_index >= 0
}

/// The nodes of the fast graph, from `GD_nlist` on.
pub fn fast_nodes(gv: &Gv, g: GraphId) -> impl Iterator<Item = NodeId> {
    std::iter::successors(gv[g].nlist, |&n| gv[n].next)
}

/// False when the tree is broken (C returns -1).
fn add_tree_edge(gv: &mut Net, ctx: &mut Ctx, e: EdgeId) -> bool {
    if is_tree_edge(gv, e) {
        gv.warn("add_tree_edge: missing tree edge");
        return false;
    }
    gv[e].tree_index = ctx.tree_edge.len() as i32;
    ctx.tree_edge.push(e);
    let n = gv.agtail(e);
    gv[n].mark = 1;
    gv[n].tree_out.push(e);
    if gv[n].tree_out.len() > gv[n].out.len() {
        gv.warn("add_tree_edge: empty outedge list");
        return false;
    }
    let n = gv.aghead(e);
    gv[n].mark = 1;
    gv[n].tree_in.push(e);
    if gv[n].tree_in.len() > gv[n].in_.len() {
        gv.warn("add_tree_edge: empty inedge list");
        return false;
    }
    true
}

/// The end of the tree edge `e` that is nearer to the root.
fn upper_end(gv: &Net, e: EdgeId) -> NodeId {
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    if gv[tail].lim > gv[head].lim {
        tail
    } else {
        head
    }
}

/// Invalidate DFS attributes by walking up the tree from to_node till lca (inclusively). Called when updating tree to
/// improve pruning in dfs_range(). Assigns ND_low(n) = -1 for the affected nodes.
fn invalidate_path(gv: &mut Net, lca: NodeId, mut to_node: NodeId) {
    while gv[to_node].low != -1 {
        gv[to_node].low = -1;
        let Some(e) = gv[to_node].par else { break };
        if gv[to_node].lim >= gv[lca].lim {
            if to_node != lca {
                gv.warn("invalidate_path: skipped over LCA");
            }
            break;
        }
        to_node = upper_end(gv, e);
    }
}

fn exchange_tree_edges(gv: &mut Net, ctx: &mut Ctx, e: EdgeId, f: EdgeId) {
    let index = gv[e].tree_index;
    gv[f].tree_index = index;
    ctx.tree_edge[index as usize] = f;
    gv[e].tree_index = -1;

    let n = gv.agtail(e);
    crate::graph::list::zapinlist(&mut gv[n].tree_out, e);
    let n = gv.aghead(e);
    crate::graph::list::zapinlist(&mut gv[n].tree_in, e);

    let n = gv.agtail(f);
    gv[n].tree_out.push(f);
    let n = gv.aghead(f);
    gv[n].tree_in.push(f);
}

fn init_rank(gv: &mut Net, ctx: &Ctx) -> GvResult<()> {
    let mut steps = Steps::new(gv);
    let mut queue: std::collections::VecDeque<NodeId> =
        gv.members().filter(|&v| gv[v].priority == 0).collect();
    let mut ctr = 0;

    while let Some(v) = queue.pop_front() {
        steps.take()?;
        ctr += 1;
        let mut rank = 0;
        for &e in &gv[v].in_ {
            rank = rank.max(gv[gv.agtail(e)].rank.wrapping_add(gv[e].minlen));
        }
        gv[v].rank = rank;
        for i in 0..gv[v].out.len() {
            let head = gv.aghead(gv[v].out[i]);
            gv[head].priority -= 1;
            if gv[head].priority <= 0 {
                queue.push_back(head);
            }
        }
    }
    if ctr != ctx.n_nodes {
        gv.warn("trouble in init_rank");
    }
    Ok(())
}

fn leave_edge(gv: &Net, ctx: &mut Ctx) -> Option<EdgeId> {
    let mut rv: Option<EdgeId> = None;
    let mut cnt = 0;

    // From the last position to the end, then from the start to the last position.
    let start = ctx.s_i;
    for i in (start..ctx.tree_edge.len()).chain(0..start) {
        ctx.s_i = i;
        let f = ctx.tree_edge[i];
        if gv[f].cutvalue < 0 {
            if rv.is_none_or(|rv| gv[rv].cutvalue > gv[f].cutvalue) {
                rv = Some(f);
            }
            cnt += 1;
            if cnt >= ctx.search_size {
                return rv;
            }
        }
    }
    // C leaves the position where the scan stopped, which is where it began unless that was 0.
    ctx.s_i = if start == 0 {
        ctx.tree_edge.len()
    } else {
        start
    };
    rv
}

fn dfs_enter_outedge(gv: &Net, v: NodeId, low: i32, lim: i32) -> Option<EdgeId> {
    let mut enter = None;
    let mut best = i32::MAX;
    let mut todo = vec![v];

    while let Some(v) = todo.pop() {
        for &e in &gv[v].out {
            let head = gv.aghead(e);
            if !is_tree_edge(gv, e) {
                if !seq(low, gv[head].lim, lim) {
                    let slack = slack(gv, e);
                    if slack < best || enter.is_none() {
                        enter = Some(e);
                        best = slack;
                    }
                }
            } else if gv[head].lim < gv[v].lim {
                todo.push(head);
            }
        }
        if best <= 0 {
            continue;
        }
        for &e in &gv[v].tree_in {
            let tail = gv.agtail(e);
            if gv[tail].lim < gv[v].lim {
                todo.push(tail);
            }
        }
    }
    enter
}

fn dfs_enter_inedge(gv: &Net, v: NodeId, low: i32, lim: i32) -> Option<EdgeId> {
    let mut enter = None;
    let mut best = i32::MAX;
    let mut todo = vec![v];

    while let Some(v) = todo.pop() {
        for &e in &gv[v].in_ {
            let tail = gv.agtail(e);
            if !is_tree_edge(gv, e) {
                if !seq(low, gv[tail].lim, lim) {
                    let slack = slack(gv, e);
                    if slack < best || enter.is_none() {
                        enter = Some(e);
                        best = slack;
                    }
                }
            } else if gv[tail].lim < gv[v].lim {
                todo.push(tail);
            }
        }
        if best <= 0 {
            continue;
        }
        for &e in &gv[v].tree_out {
            let head = gv.aghead(e);
            if gv[head].lim < gv[v].lim {
                todo.push(head);
            }
        }
    }
    enter
}

fn enter_edge(gv: &Net, e: EdgeId) -> Option<EdgeId> {
    // v is the down node
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    if gv[tail].lim < gv[head].lim {
        dfs_enter_inedge(gv, tail, gv[tail].low, gv[tail].lim)
    } else {
        dfs_enter_outedge(gv, head, gv[head].low, gv[head].lim)
    }
}

fn init_cutvalues(gv: &mut Net) -> GvResult<()> {
    let Some(first) = gv.members().next() else {
        return Ok(());
    };
    dfs_range_init(gv, first)?;
    dfs_cutval(gv, first)
}

/* functions for initial tight tree construction */

/// `subtree_t`
struct Subtree {
    /// some node in the tree
    rep: NodeId,
    /// total tight tree size
    size: i32,
    /// where it is in the heap, `None` when it is not
    heap_index: Option<usize>,
    /// union find
    par: usize,
}

/// State for use in `tight_subtree_search`.
struct TightSearch {
    v: NodeId,
    in_i: usize,
    out_i: usize,
    rv: i32,
}

fn subtree_of(gv: &Net, n: NodeId) -> Option<usize> {
    (gv[n].subtree as usize).checked_sub(1)
}

/// Finds the next edge of `top.v` to a node outside of all subtrees that is tight, and moves the counters behind it.
fn next_tight_edge(gv: &Net, top: &mut TightSearch) -> Option<(EdgeId, NodeId)> {
    while let Some(&e) = gv[top.v].in_.get(top.in_i) {
        let tail = gv.agtail(e);
        if !is_tree_edge(gv, e) && subtree_of(gv, tail).is_none() && slack(gv, e) == 0 {
            return Some((e, tail));
        }
        top.in_i += 1;
    }
    while let Some(&e) = gv[top.v].out.get(top.out_i) {
        let head = gv.aghead(e);
        if !is_tree_edge(gv, e) && subtree_of(gv, head).is_none() && slack(gv, e) == 0 {
            return Some((e, head));
        }
        top.out_i += 1;
    }
    None
}

/// find initial tight subtrees; gives the size, or -1
fn tight_subtree_search(gv: &mut Net, ctx: &mut Ctx, v: NodeId, st: u32) -> i32 {
    let mut rv = 1;
    gv[v].subtree = st;

    let mut todo = vec![TightSearch {
        v,
        in_i: 0,
        out_i: 0,
        rv: 1,
    }];
    while let Some(top) = todo.last_mut() {
        if let Some((e, other)) = next_tight_edge(gv, top) {
            if add_tree_edge(gv, ctx, e) {
                if top.in_i < gv[top.v].in_.len() {
                    top.in_i += 1;
                } else {
                    top.out_i += 1;
                }
                gv[other].subtree = st;
                todo.push(TightSearch {
                    v: other,
                    in_i: 0,
                    out_i: 0,
                    rv: 1,
                });
            } else {
                todo.pop();
                match todo.last_mut() {
                    None => rv = -1,
                    Some(below) => below.rv -= 1,
                }
            }
            continue;
        }
        let last = top.rv;
        todo.pop();
        match todo.last_mut() {
            None => rv = last,
            Some(below) => below.rv += last,
        }
    }
    rv
}

/// `STsetFind` on a subtree
fn st_set_find(trees: &mut [Subtree], mut s0: usize) -> usize {
    while trees[s0].par != s0 {
        // path compression for the code weary
        trees[s0].par = trees[trees[s0].par].par;
        s0 = trees[s0].par;
    }
    s0
}

fn st_set_find_node(gv: &Net, trees: &mut [Subtree], n: NodeId) -> usize {
    st_set_find(trees, subtree_of(gv, n).unwrap_or(0))
}

fn st_set_union(trees: &mut [Subtree], s0: usize, s1: usize) -> usize {
    let root = |mut s: usize| {
        while trees[s].par != s {
            s = trees[s].par;
        }
        s
    };
    let (r0, r1) = (root(s0), root(s1));
    if r0 == r1 {
        return r0;
    }
    let r = if trees[r1].heap_index.is_none() {
        r0
    } else if trees[r0].heap_index.is_none() {
        r1
    } else if trees[r1].size < trees[r0].size {
        r0
    } else {
        r1
    };
    let size = trees[r0].size + trees[r1].size;
    trees[r0].par = r;
    trees[r1].par = r;
    trees[r].size = size;
    r
}

/// State for use in `inter_tree_edge_search`.
struct InterTree {
    v: NodeId,
    ts: usize,
    from: Option<NodeId>,
    out_i: usize,
    in_i: usize,
}

/// Looks at the edges of `s.v` and updates `best`. Stops at a tree edge and gives the node behind it.
fn scan_for_inter_tree_edge(
    gv: &Net,
    trees: &mut [Subtree],
    s: &mut InterTree,
    best: &mut Option<EdgeId>,
) -> Option<NodeId> {
    let mut consider = |e: EdgeId, other: NodeId, ts: usize| {
        let found_other_tree = st_set_find_node(gv, trees, other) != ts;
        if found_other_tree && best.is_none_or(|best| slack(gv, e) < slack(gv, best)) {
            *best = Some(e);
        }
    };
    while let Some(&e) = gv[s.v].out.get(s.out_i) {
        s.out_i += 1;
        let head = gv.aghead(e);
        if !is_tree_edge(gv, e) {
            consider(e, head, s.ts);
        } else if Some(head) != s.from {
            return Some(head);
        }
    }
    while let Some(&e) = gv[s.v].in_.get(s.in_i) {
        s.in_i += 1;
        let tail = gv.agtail(e);
        if !is_tree_edge(gv, e) {
            consider(e, tail, s.ts);
        } else if Some(tail) != s.from {
            return Some(tail);
        }
    }
    None
}

/// find tightest edge to another tree incident on the given tree
fn inter_tree_edge(gv: &Net, trees: &mut [Subtree], tree: usize) -> GvResult<Option<EdgeId>> {
    let mut steps = Steps::new(gv);
    let v = trees[tree].rep;
    let ts = st_set_find_node(gv, trees, v);
    let mut todo = vec![InterTree {
        v,
        ts,
        from: None,
        out_i: 0,
        in_i: 0,
    }];
    let mut best: Option<EdgeId> = None;

    while let Some(s) = todo.last_mut() {
        let is_fresh = s.out_i == 0 && s.in_i == 0;
        if is_fresh && best.is_some_and(|best| slack(gv, best) == 0) {
            todo.pop();
            continue;
        }
        match scan_for_inter_tree_edge(gv, trees, s, &mut best) {
            Some(next) => {
                steps.take()?;
                let from = Some(s.v);
                let ts = st_set_find_node(gv, trees, next);
                todo.push(InterTree {
                    v: next,
                    ts,
                    from,
                    out_i: 0,
                    in_i: 0,
                });
            }
            None => {
                todo.pop();
            }
        }
    }
    Ok(best)
}

/// `STheap_t`: subtrees by size, smallest first
struct StHeap {
    elt: Vec<usize>,
    size: usize,
}

fn st_heapify(heap: &mut StHeap, trees: &mut [Subtree], mut i: usize) {
    loop {
        let left = 2 * (i + 1) - 1;
        let right = 2 * (i + 1);
        let mut smallest = i;
        if left < heap.size && trees[heap.elt[left]].size < trees[heap.elt[smallest]].size {
            smallest = left;
        }
        if right < heap.size && trees[heap.elt[right]].size < trees[heap.elt[smallest]].size {
            smallest = right;
        }
        if smallest == i {
            break;
        }
        heap.elt.swap(i, smallest);
        trees[heap.elt[i]].heap_index = Some(i);
        trees[heap.elt[smallest]].heap_index = Some(smallest);
        i = smallest;
    }
}

fn st_buildheap(trees: &mut [Subtree]) -> StHeap {
    let size = trees.len();
    let mut heap = StHeap {
        elt: (0..size).collect(),
        size,
    };
    for (i, tree) in trees.iter_mut().enumerate() {
        tree.heap_index = Some(i);
    }
    for i in (0..=size / 2).rev() {
        if i < size {
            st_heapify(&mut heap, trees, i);
        }
    }
    heap
}

fn st_extractmin(heap: &mut StHeap, trees: &mut [Subtree]) -> usize {
    let rv = heap.elt[0];
    trees[rv].heap_index = None;
    heap.elt.swap(0, heap.size - 1);
    let first = heap.elt[0];
    if first != rv {
        trees[first].heap_index = Some(0);
    }
    heap.size -= 1;
    st_heapify(heap, trees, 0);
    rv
}

fn tree_adjust(gv: &mut Net, v: NodeId, delta: i32) -> GvResult<()> {
    let mut steps = Steps::new(gv);
    let mut todo = vec![(v, None)];
    while let Some((v, from)) = todo.pop() {
        steps.take()?;
        gv[v].rank = gv[v].rank.wrapping_add(delta);
        for &e in &gv[v].tree_in {
            let w = gv.agtail(e);
            if Some(w) != from {
                todo.push((w, Some(v)));
            }
        }
        for &e in &gv[v].tree_out {
            let w = gv.aghead(e);
            if Some(w) != from {
                todo.push((w, Some(v)));
            }
        }
    }
    Ok(())
}

/// `e` is the entering tree edge
fn merge_trees(
    gv: &mut Net,
    ctx: &mut Ctx,
    trees: &mut [Subtree],
    e: EdgeId,
) -> GvResult<Option<usize>> {
    let t0 = st_set_find_node(gv, trees, gv.agtail(e));
    let t1 = st_set_find_node(gv, trees, gv.aghead(e));

    let delta = slack(gv, e);
    if delta != 0 {
        if trees[t0].heap_index.is_none() {
            tree_adjust(gv, trees[t0].rep, delta)?;
        } else {
            tree_adjust(gv, trees[t1].rep, delta.wrapping_neg())?;
        }
    }
    Ok(add_tree_edge(gv, ctx, e).then(|| st_set_union(trees, t0, t1)))
}

/// Construct initial tight tree. Graph must be connected, feasible. Adjust ND_rank(v) as needed. add_tree_edge() on tight
/// tree edges.
fn feasible_tree(gv: &mut Net, ctx: &mut Ctx) -> GvResult<RankOutcome> {
    let nodes: Vec<NodeId> = gv.members().collect();
    for &n in &nodes {
        gv[n].subtree = 0;
    }

    // given init_rank, find all tight subtrees
    let mut trees: Vec<Subtree> = Vec::new();
    for &n in &nodes {
        if gv[n].subtree != 0 {
            continue;
        }
        let index = trees.len();
        let size = tight_subtree_search(gv, ctx, n, index as u32 + 1);
        if size < 0 {
            return Ok(RankOutcome::Broken);
        }
        trees.push(Subtree {
            rep: n,
            size,
            heap_index: None,
            par: index,
        });
    }

    // incrementally merge subtrees
    let mut heap = st_buildheap(&mut trees);
    while heap.size > 1 {
        gv.poll()?;
        let tree0 = st_extractmin(&mut heap, &mut trees);
        let Some(ee) = inter_tree_edge(gv, &mut trees, tree0)? else {
            return Ok(RankOutcome::NotConnected);
        };
        let Some(tree1) = merge_trees(gv, ctx, &mut trees, ee)? else {
            return Ok(RankOutcome::Broken);
        };
        if let Some(at) = trees[tree1].heap_index {
            st_heapify(&mut heap, &mut trees, at);
        }
    }
    if ctx.tree_edge.len() + 1 != ctx.n_nodes {
        // an assertion in C
        let count = ctx.tree_edge.len();
        return Err(GvError::Failed(format!(
            "network simplex: a tree of {count} edges for {} nodes",
            ctx.n_nodes
        )));
    }
    init_cutvalues(gv)?;
    Ok(RankOutcome::Done)
}

/// walk up from v to LCA(v,w), setting new cutvalues.
fn treeupdate(
    gv: &mut Net,
    mut v: NodeId,
    w: NodeId,
    cutvalue: i32,
    dir: bool,
) -> GvResult<Option<NodeId>> {
    let mut steps = Steps::new(gv);
    while !seq(gv[v].low, gv[w].lim, gv[v].lim) {
        steps.take()?;
        let Some(e) = gv[v].par else { return Ok(None) };
        let d = if v == gv.agtail(e) { dir } else { !dir };
        gv[e].cutvalue = if d {
            gv[e].cutvalue.wrapping_add(cutvalue)
        } else {
            gv[e].cutvalue.wrapping_sub(cutvalue)
        };
        v = upper_end(gv, e);
    }
    Ok(Some(v))
}

fn rerank(gv: &mut Net, v: NodeId, delta: i32) -> GvResult<()> {
    let mut steps = Steps::new(gv);
    let mut todo = vec![v];
    while let Some(v) = todo.pop() {
        steps.take()?;
        gv[v].rank = gv[v].rank.wrapping_sub(delta);
        let par = gv[v].par;
        for &e in &gv[v].tree_out {
            if Some(e) != par {
                todo.push(gv.aghead(e));
            }
        }
        for &e in &gv[v].tree_in {
            if Some(e) != par {
                todo.push(gv.agtail(e));
            }
        }
    }
    Ok(())
}

/// e is the tree edge that is leaving and f is the nontree edge that is entering. compute new cut values, ranks, and
/// exchange e and f.
fn update(gv: &mut Net, ctx: &mut Ctx, e: EdgeId, f: EdgeId) -> GvResult<RankOutcome> {
    let delta = slack(gv, f);
    // "for (v = in nodes in tail side of e) do ND_rank(v) -= delta;"
    if delta > 0 {
        let (tail, head) = (gv.agtail(e), gv.aghead(e));
        if gv[tail].tree_in.len() + gv[tail].tree_out.len() == 1 {
            rerank(gv, tail, delta)?;
        } else if gv[head].tree_in.len() + gv[head].tree_out.len() == 1 {
            rerank(gv, head, -delta)?;
        } else if gv[tail].lim < gv[head].lim {
            rerank(gv, tail, delta)?;
        } else {
            rerank(gv, head, -delta)?;
        }
    }

    let cutvalue = gv[e].cutvalue;
    let (tail, head) = (gv.agtail(f), gv.aghead(f));
    let up_from_tail = treeupdate(gv, tail, head, cutvalue, true)?;
    let up_from_head = treeupdate(gv, head, tail, cutvalue, false)?;
    let Some(lca) = up_from_tail.filter(|_| up_from_tail == up_from_head) else {
        gv.warn("update: mismatched lca in treeupdates");
        return Ok(RankOutcome::Broken);
    };

    // invalidate paths from LCA till affected nodes:
    let lca_low = gv[lca].low;
    invalidate_path(gv, lca, head);
    invalidate_path(gv, lca, tail);

    gv[f].cutvalue = cutvalue.wrapping_neg();
    gv[e].cutvalue = 0;
    exchange_tree_edges(gv, ctx, e, f);
    let par = gv[lca].par;
    dfs_range(gv, lca, par, lca_low)?;
    Ok(RankOutcome::Done)
}

fn scan_and_normalize(gv: &mut Net) -> i32 {
    let mut minrank = i32::MAX;
    let mut maxrank = i32::MIN;
    for n in gv.members() {
        if gv[n].node_type == NORMAL {
            minrank = minrank.min(gv[n].rank);
            maxrank = maxrank.max(gv[n].rank);
        }
    }
    for n in gv.members() {
        gv[n].rank = gv[n].rank.wrapping_sub(minrank);
    }
    maxrank.wrapping_sub(minrank)
}

fn free_tree_list(gv: &mut Net) {
    for n in gv.members() {
        gv[n].tree_in = Vec::new();
        gv[n].tree_out = Vec::new();
        gv[n].mark = 0;
    }
}

fn lr_balance(gv: &mut Net, ctx: &Ctx) -> GvResult<()> {
    for &e in &ctx.tree_edge {
        if gv[e].cutvalue != 0 {
            continue;
        }
        gv.poll()?;
        let Some(f) = enter_edge(gv, e) else { continue };
        let delta = slack(gv, f);
        if delta <= 1 {
            continue;
        }
        let (tail, head) = (gv.agtail(e), gv.aghead(e));
        if gv[tail].lim < gv[head].lim {
            rerank(gv, tail, delta / 2)?;
        } else {
            rerank(gv, head, -delta / 2)?;
        }
    }
    free_tree_list(gv);
    Ok(())
}

/// The ranks a node can move to, and whether moving is free.
struct Room {
    low: i32,
    high: i32,
    is_free: bool,
}

fn room_of(gv: &Net, n: NodeId, maxrank: i32) -> Room {
    let mut inweight = 0_i32;
    let mut outweight = 0_i32;
    let mut low = 0;
    let mut high = maxrank;
    for &e in &gv[n].in_ {
        inweight = inweight.wrapping_add(gv[e].weight);
        low = low.max(gv[gv.agtail(e)].rank.wrapping_add(gv[e].minlen));
    }
    for &e in &gv[n].out {
        outweight = outweight.wrapping_add(gv[e].weight);
        high = high.min(gv[gv.aghead(e)].rank.wrapping_sub(gv[e].minlen));
    }
    // vnodes can have ranks < 0
    Room {
        low: low.max(0),
        high,
        is_free: inweight == outweight,
    }
}

fn tb_balance(gv: &mut Net) -> GvResult<()> {
    let maxrank = scan_and_normalize(gv);
    let nodes: Vec<NodeId> = gv.members().collect();

    // find nodes that are not tight and move to less populated ranks
    if !(0..MAX_RANKS).contains(&maxrank) {
        return Err(GvError::Limit(format!(
            "the longest path spans {maxrank} ranks, more than {MAX_RANKS}"
        )));
    }
    let adj = match gv.attribute("TBbalance").map(|s| s.as_str()) {
        Some("min") => 1,
        Some("max") => 2,
        _ => 0,
    };
    for &n in nodes.iter().filter(|_| adj != 0) {
        if gv[n].node_type != NORMAL {
            continue;
        }
        if gv[n].in_.is_empty() && adj == 1 {
            gv[n].rank = 0;
        }
        if gv[n].out.is_empty() && adj == 2 {
            gv[n].rank = maxrank;
        }
    }
    let mut tree_node = nodes;
    let order = |a: &NodeId, b: &NodeId| gv[*a].rank.cmp(&gv[*b].rank) as i32;
    if adj > 1 {
        qsort(&mut tree_node, &mut |a, b| order(b, a));
    } else {
        qsort(&mut tree_node, &mut |a, b| order(a, b));
    }
    let mut nrank = vec![0_i32; maxrank as usize + 1];
    for &n in &tree_node {
        if gv[n].node_type == NORMAL {
            nrank[gv[n].rank as usize] += 1;
        }
    }
    for &n in &tree_node {
        if gv[n].node_type != NORMAL {
            continue;
        }
        let room = room_of(gv, n, maxrank);
        if room.is_free && adj != 0 {
            gv[n].rank = if adj == 1 { room.low } else { room.high };
        } else if room.is_free {
            let mut choice = room.low;
            for i in room.low + 1..=room.high {
                if nrank[i as usize] < nrank[choice as usize] {
                    choice = i;
                }
            }
            nrank[gv[n].rank as usize] -= 1;
            // When the ranks are not feasible the choice can be past the last rank. C counts it outside the array, where
            // nothing reads it.
            if let Some(count) = nrank.get_mut(choice as usize) {
                *count += 1;
            }
            gv[n].rank = choice;
        }
        gv[n].tree_in = Vec::new();
        gv[n].tree_out = Vec::new();
        gv[n].mark = 0;
    }
    Ok(())
}

/// The search state, and whether the ranks are feasible already.
fn init_graph(gv: &mut Net, search_size: i32) -> (Ctx, bool) {
    let nodes: Vec<NodeId> = gv.members().collect();
    for &n in &nodes {
        gv[n].mark = 0;
    }
    let mut feasible = true;
    for &n in &nodes {
        gv[n].priority = gv[n].in_.len() as i32;
        for i in 0..gv[n].in_.len() {
            let e = gv[n].in_[i];
            gv[e].cutvalue = 0;
            gv[e].tree_index = -1;
            if length(gv, e) < gv[e].minlen {
                feasible = false;
            }
        }
        gv[n].tree_in = Vec::new();
        gv[n].tree_out = Vec::new();
    }
    let ctx = Ctx {
        tree_edge: Vec::with_capacity(nodes.len()),
        s_i: 0,
        n_nodes: nodes.len(),
        search_size,
    };
    (ctx, feasible)
}

/// Apply network simplex to rank the nodes in a graph.
///
/// Uses ED_minlen as the internode constraint: if a->b with minlen=ml, rank b - rank a >= ml. Assumes the graph has the
/// following additional structure: a list of all nodes, starting at GD_nlist, and linked using ND_next; out and in edges
/// lists stored in ND_out and ND_in. The node rank values are stored in ND_rank. A negative `search_size` means the default.
pub fn rank2(
    gv: &mut Gv,
    g: GraphId,
    balance: Balance,
    maxiter: i32,
    search_size: i32,
) -> GvResult<RankOutcome> {
    if gv[g].nlist.is_none() {
        return Ok(RankOutcome::Done);
    }
    let search_size = if search_size >= 0 {
        search_size
    } else {
        SEARCHSIZE
    };
    let mut net = Net::load(gv, g)?;
    let outcome = solve(&mut net, balance, maxiter, search_size)?;
    net.store();
    Ok(outcome)
}

fn solve(gv: &mut Net, balance: Balance, maxiter: i32, search_size: i32) -> GvResult<RankOutcome> {
    let (mut ctx, feasible) = init_graph(gv, search_size);
    if !feasible {
        init_rank(gv, &ctx)?;
    }

    let outcome = feasible_tree(gv, &mut ctx)?;
    if outcome != RankOutcome::Done {
        free_tree_list(gv);
        return Ok(outcome);
    }
    if maxiter <= 0 {
        free_tree_list(gv);
        return Ok(RankOutcome::Done);
    }

    let mut iter = 0;
    while let Some(e) = leave_edge(gv, &mut ctx) {
        gv.poll()?;
        // C would crash without an entering edge; it only happens when cut values have overflowed.
        let Some(f) = enter_edge(gv, e) else {
            return Err(GvError::Failed(
                "network simplex found no edge to enter the tree".to_owned(),
            ));
        };
        let outcome = update(gv, &mut ctx, e, f)?;
        if outcome != RankOutcome::Done {
            free_tree_list(gv);
            return Ok(outcome);
        }
        iter += 1;
        if iter >= maxiter {
            break;
        }
    }
    match balance {
        Balance::TopBottom => tb_balance(gv)?,
        Balance::LeftRight => lr_balance(gv, &ctx)?,
        Balance::None => {
            scan_and_normalize(gv);
            free_tree_list(gv);
        }
    }
    Ok(RankOutcome::Done)
}

/// `rank2` with the graph's `searchsize`
pub fn rank(gv: &mut Gv, g: GraphId, balance: Balance, maxiter: i32) -> GvResult<RankOutcome> {
    let search_size = gv.agget(g, "searchsize").map_or(SEARCHSIZE, atoi);
    rank2(gv, g, balance, maxiter, search_size)
}

/// set cut value of f, assuming values of edges on one side were already set
fn x_cutval(gv: &mut Net, f: EdgeId) -> GvResult<()> {
    // set v to the node on the side of the edge already searched
    let tail = gv.agtail(f);
    let (v, dir) = if gv[tail].par == Some(f) {
        (tail, 1)
    } else {
        (gv.aghead(f), -1)
    };

    let edges = gv[v].out.iter().chain(&gv[v].in_);
    let sum = edges
        .map(|&e| x_val(gv, e, v, dir))
        .try_fold(0_i32, |sum, value| sum.checked_add(value));
    let Some(sum) = sum else {
        return Err(GvError::Failed(
            "overflow when computing edge weight sum".to_owned(),
        ));
    };
    gv[f].cutvalue = sum;
    Ok(())
}

fn x_val(gv: &Net, e: EdgeId, v: NodeId, dir: i32) -> i32 {
    let other = if gv.agtail(e) == v {
        gv.aghead(e)
    } else {
        gv.agtail(e)
    };
    let is_outside = !seq(gv[v].low, gv[other].lim, gv[v].lim);
    let rv = if is_outside {
        gv[e].weight
    } else {
        let inner = if is_tree_edge(gv, e) {
            gv[e].cutvalue
        } else {
            0
        };
        inner.wrapping_sub(gv[e].weight)
    };
    let toward = if dir > 0 { gv.aghead(e) } else { gv.agtail(e) };
    let is_positive = (toward == v) != is_outside;
    if is_positive { rv } else { rv.wrapping_neg() }
}

/// A node on the way through the tree.
struct TreeWalk {
    v: NodeId,
    par: Option<EdgeId>,
    lim: i32,
    out_i: usize,
    in_i: usize,
}

impl TreeWalk {
    fn new(v: NodeId, par: Option<EdgeId>, lim: i32) -> Self {
        Self {
            v,
            par,
            lim,
            out_i: 0,
            in_i: 0,
        }
    }

    /// The next tree edge that does not lead back, and the node behind it.
    fn step(&mut self, gv: &Net) -> Option<(EdgeId, NodeId)> {
        while let Some(&e) = gv[self.v].tree_out.get(self.out_i) {
            self.out_i += 1;
            if Some(e) != self.par {
                return Some((e, gv.aghead(e)));
            }
        }
        while let Some(&e) = gv[self.v].tree_in.get(self.in_i) {
            self.in_i += 1;
            if Some(e) != self.par {
                return Some((e, gv.agtail(e)));
            }
        }
        None
    }
}

fn dfs_cutval(gv: &mut Net, v: NodeId) -> GvResult<()> {
    let mut steps = Steps::new(gv);
    let mut todo = vec![TreeWalk::new(v, None, 0)];
    while let Some(top) = todo.last_mut() {
        if let Some((e, n)) = top.step(gv) {
            steps.take()?;
            todo.push(TreeWalk::new(n, Some(e), 0));
            continue;
        }
        if let Some(par) = top.par {
            x_cutval(gv, par)?;
        }
        todo.pop();
    }
    Ok(())
}

/// Initializes DFS range attributes (par, low, lim) over tree nodes such that: ND_par(n) - parent tree edge; ND_low(n) - min
/// DFS index for nodes in sub-tree (>= 1); ND_lim(n) - max DFS index for nodes in sub-tree
fn dfs_range_init(gv: &mut Net, v: NodeId) -> GvResult<()> {
    let mut steps = Steps::new(gv);
    gv[v].par = None;
    gv[v].low = 1;
    let mut todo = vec![TreeWalk::new(v, None, 1)];
    while let Some(s) = todo.last_mut() {
        if let Some((e, n)) = s.step(gv) {
            steps.take()?;
            let lim = s.lim;
            gv[n].par = Some(e);
            gv[n].low = lim;
            todo.push(TreeWalk::new(n, Some(e), lim));
            continue;
        }
        finish_range(gv, &mut todo);
    }
    Ok(())
}

/// Incrementally updates DFS range attributes
fn dfs_range(gv: &mut Net, v: NodeId, par: Option<EdgeId>, low: i32) -> GvResult<()> {
    if gv[v].par == par && gv[v].low == low {
        return Ok(());
    }
    let mut steps = Steps::new(gv);
    gv[v].par = par;
    gv[v].low = low;
    let mut todo = vec![TreeWalk::new(v, par, low)];
    while let Some(s) = todo.last_mut() {
        if let Some((e, n)) = s.step(gv) {
            steps.take()?;
            if gv[n].par == Some(e) && gv[n].low == s.lim {
                s.lim = gv[n].lim + 1;
                continue;
            }
            let lim = s.lim;
            gv[n].par = Some(e);
            gv[n].low = lim;
            todo.push(TreeWalk::new(n, Some(e), lim));
            continue;
        }
        finish_range(gv, &mut todo);
    }
    Ok(())
}

fn finish_range(gv: &mut Net, todo: &mut Vec<TreeWalk>) {
    let Some(done) = todo.pop() else { return };
    gv[done.v].lim = done.lim;
    if let Some(below) = todo.last_mut() {
        below.lim = done.lim + 1;
    }
}
