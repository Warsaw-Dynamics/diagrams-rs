/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/label/index.c, node.c and split.q.c: an R-tree with quadratic split.

use super::rectangle::Rect;
use crate::graph::{GvError, GvResult};

/// branching factor of a node
const NODECARD: usize = 64;

/// `Branch_t`: `child` is a node, or in a leaf the number of the data.
#[derive(Clone, Copy)]
struct Branch {
    rect: Rect,
    child: usize,
}

/// `Node_t`. Branches are only added, except in a split that takes all of them, so there are never holes.
struct Node {
    /// 0 is leaf, others positive
    level: i32,
    branch: Vec<Branch>,
}

/// `RTree_t`
pub(super) struct RTree {
    nodes: Vec<Node>,
    root: usize,
}

/// `PartitionVars` with the branches to share out (`SplitQ_t`).
struct Split {
    branch_buf: Vec<Branch>,
    partition: [Option<usize>; NODECARD + 1],
    count: [usize; 2],
    cover: [Rect; 2],
    area: [u64; 2],
}

impl RTree {
    /// `RTreeOpen`
    pub fn new() -> Self {
        Self {
            nodes: vec![Node {
                level: 0,
                branch: Vec::new(),
            }],
            root: 0,
        }
    }

    fn new_node(&mut self, level: i32) -> usize {
        self.nodes.push(Node {
            level,
            branch: Vec::new(),
        });
        self.nodes.len() - 1
    }

    /// `NodeCover`
    fn node_cover(&self, n: usize) -> Rect {
        let mut rects = self.nodes[n].branch.iter().map(|b| b.rect);
        let first = rects.next().unwrap_or_default();
        rects.fold(first, |r, rect| r.combine(&rect))
    }

    /// `PickBranch`
    fn pick_branch(&self, r: &Rect, n: usize) -> GvResult<usize> {
        let mut best: Option<(usize, u64, u64)> = None;
        for (i, branch) in self.nodes[n].branch.iter().enumerate() {
            let area = branch.rect.area()?;
            let increase = r.combine(&branch.rect).area()?.wrapping_sub(area);
            let is_better = best.is_none_or(|(_, best_incr, best_area)| {
                increase < best_incr || (increase == best_incr && area < best_area)
            });
            if is_better {
                best = Some((i, increase, area));
            }
        }
        Ok(best.map_or(0, |(i, _, _)| i))
    }

    /// `AddBranch`: gives the new node when `n` was split.
    fn add_branch(&mut self, b: Branch, n: usize) -> GvResult<Option<usize>> {
        if self.nodes[n].branch.len() < NODECARD {
            self.nodes[n].branch.push(b);
            return Ok(None);
        }
        self.split_node(n, b).map(Some)
    }

    /// `SplitNode`
    fn split_node(&mut self, n: usize, b: Branch) -> GvResult<usize> {
        let level = self.nodes[n].level;
        let mut branch_buf = std::mem::take(&mut self.nodes[n].branch);
        branch_buf.push(b);
        // C exits when the area of all of them is too large, though it does not use the area.
        let cover = branch_buf[1..]
            .iter()
            .fold(branch_buf[0].rect, |r, branch| r.combine(&branch.rect));
        cover.area()?;
        let split = Split::method_zero(branch_buf)?;
        let nn = self.new_node(level);
        for (branch, group) in split.branch_buf.iter().zip(split.partition) {
            let to = if group == Some(0) { n } else { nn };
            self.nodes[to].branch.push(*branch);
        }
        Ok(nn)
    }

    /// `RTreeSearch`: the data of the rectangles that overlap `r`.
    pub fn search(&self, r: &Rect) -> Vec<usize> {
        let mut found = Vec::new();
        self.search_node(self.root, r, &mut found);
        found
    }

    fn search_node(&self, n: usize, r: &Rect, found: &mut Vec<usize>) {
        let node = &self.nodes[n];
        let hits = node.branch.iter().filter(|b| r.overlaps(&b.rect));
        if node.level > 0 {
            for b in hits {
                self.search_node(b.child, r, found);
            }
        } else {
            // the list of a leaf is built from its end
            found.extend(hits.rev().map(|b| b.child));
        }
    }

    /// `RTreeInsert`
    pub fn insert(&mut self, r: Rect, data: usize) -> GvResult<()> {
        if let Some(newnode) = self.insert2(r, data, self.root)? {
            /* grow a new root, make tree taller */
            let old = self.root;
            let newroot = self.new_node(self.nodes[old].level + 1);
            for child in [old, newnode] {
                let rect = self.node_cover(child);
                self.nodes[newroot].branch.push(Branch { rect, child });
            }
            self.root = newroot;
        }
        Ok(())
    }

    /// `RTreeInsert2`. The recursion is as deep as the tree, whose levels each need dozens of nodes below.
    fn insert2(&mut self, r: Rect, data: usize, n: usize) -> GvResult<Option<usize>> {
        if self.nodes[n].level == 0 {
            return self.add_branch(
                Branch {
                    rect: r,
                    child: data,
                },
                n,
            );
        }
        let i = self.pick_branch(&r, n)?;
        let child = self.nodes[n].branch[i].child;
        let Some(n2) = self.insert2(r, data, child)? else {
            /* child was not split */
            self.nodes[n].branch[i].rect = r.combine(&self.nodes[n].branch[i].rect);
            return Ok(None);
        };
        self.nodes[n].branch[i].rect = self.node_cover(child);
        let b = Branch {
            rect: self.node_cover(n2),
            child: n2,
        };
        self.add_branch(b, n)
    }
}

impl Split {
    /// `MethodZero`, with `InitPVars`
    fn method_zero(branch_buf: Vec<Branch>) -> GvResult<Self> {
        let mut split = Self {
            branch_buf,
            partition: [None; NODECARD + 1],
            count: [0; 2],
            cover: [Rect::null(); 2],
            area: [0; 2],
        };
        split.pick_seeds()?;
        while split.count[0] + split.count[1] < NODECARD + 1 {
            let (chosen, group) = split.most_attracted()?;
            split.classify(chosen, group)?;
        }
        Ok(split)
    }

    /// The branch with the greatest difference in area expansion, depending on which group it joins, and its group.
    fn most_attracted(&self) -> GvResult<(usize, usize)> {
        let mut best: Option<(u64, usize, usize)> = None;
        for i in 0..=NODECARD {
            if self.partition[i].is_some() {
                continue;
            }
            let r = self.branch_buf[i].rect;
            let growth0 = r.combine(&self.cover[0]).area()?.wrapping_sub(self.area[0]);
            let growth1 = r.combine(&self.cover[1]).area()?.wrapping_sub(self.area[1]);
            let (diff, group) = if growth1 >= growth0 {
                (growth1 - growth0, 0)
            } else {
                (growth0 - growth1, 1)
            };
            let is_better = best.is_none_or(|(biggest, _, better_group)| {
                diff > biggest || (diff == biggest && self.count[group] < self.count[better_group])
            });
            if is_better {
                best = Some((diff, i, group));
            }
        }
        Ok(best.map_or((0, 0), |(_, chosen, group)| (chosen, group)))
    }

    /// `PickSeeds`
    fn pick_seeds(&mut self) -> GvResult<()> {
        let mut area = [0; NODECARD + 1];
        for (area, branch) in area.iter_mut().zip(&self.branch_buf) {
            *area = branch.rect.area()?;
        }
        let mut seeds = (0, 0);
        let mut worst = 0;
        for i in 0..NODECARD {
            for j in i + 1..=NODECARD {
                let rect = self.branch_buf[i].rect.combine(&self.branch_buf[j].rect);
                let waste = rect.area()?.wrapping_sub(area[i]).wrapping_sub(area[j]);
                if waste > worst {
                    worst = waste;
                    seeds = (i, j);
                }
            }
        }
        if seeds.0 == seeds.1 {
            // C stops at an assertion here.
            return Err(GvError::Failed(
                "label: cannot split an rtree node of rectangles without area".to_owned(),
            ));
        }
        self.classify(seeds.0, 0)?;
        self.classify(seeds.1, 1)
    }

    /// `Classify`
    fn classify(&mut self, i: usize, group: usize) -> GvResult<()> {
        let rect = self.branch_buf[i].rect;
        self.partition[i] = Some(group);
        self.cover[group] = if self.count[group] == 0 {
            rect
        } else {
            rect.combine(&self.cover[group])
        };
        self.area[group] = self.cover[group].area()?;
        self.count[group] += 1;
        Ok(())
    }
}
