/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, lib/cdt/dttree.c and dtflatten.c: ordered sets and bags as splay trees.
//!
//! The shape of the tree matters, so a sorted list cannot stand in for it. In a bag a new item comes before the equal one
//! the search meets first. Ortho compares with a tolerance and looks up channels while it walks the same dictionary.

use std::cmp::Ordering;

struct Link<T> {
    item: T,
    left: Option<usize>,
    right: Option<usize>,
}

/// `Dt_t` with the method `Dtoset` or `Dtobag`. Items are numbered in the order of insertion. The functions take the
/// comparison of the wanted key with an item.
pub(crate) struct DtTree<T> {
    links: Vec<Link<T>>,
    here: Option<usize>,
}

/// What a search splits the tree into: items before and after the key, with the open ends where more goes.
#[derive(Default)]
struct Sides {
    before: Option<usize>,
    before_end: Option<usize>,
    after: Option<usize>,
    after_end: Option<usize>,
}

impl<T> Default for DtTree<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> DtTree<T> {
    pub fn new() -> Self {
        Self {
            links: Vec::new(),
            here: None,
        }
    }

    pub fn len(&self) -> usize {
        self.links.len()
    }

    pub fn item(&self, at: usize) -> &T {
        &self.links[at].item
    }

    pub fn item_mut(&mut self, at: usize) -> &mut T {
        &mut self.links[at].item
    }

    /// `RROTATE`: gives the new top.
    fn rotate_right(&mut self, x: usize, y: usize) -> usize {
        self.links[x].left = self.links[y].right;
        self.links[y].right = Some(x);
        y
    }

    /// The leftmost item of the tree `root`, turned to its top.
    fn rotate_first_up(&mut self, mut root: usize) -> usize {
        while let Some(t) = self.links[root].left {
            root = self.rotate_right(root, t);
        }
        root
    }

    fn hang_before_right(&mut self, sides: &mut Sides, t: Option<usize>) {
        match sides.before_end {
            Some(end) => self.links[end].right = t,
            None => sides.before = t,
        }
    }

    fn hang_after_left(&mut self, sides: &mut Sides, t: Option<usize>) {
        match sides.after_end {
            Some(end) => self.links[end].left = t,
            None => sides.after = t,
        }
    }

    /// `llink`
    fn llink(&mut self, sides: &mut Sides, t: usize) {
        self.hang_before_right(sides, Some(t));
        sides.before_end = Some(t);
    }

    /// `rlink`
    fn rlink(&mut self, sides: &mut Sides, t: usize) {
        self.hang_after_left(sides, Some(t));
        sides.after_end = Some(t);
    }

    /// `do_search` up to the isolated root: gives the item that is equal, without its subtrees.
    fn search(&mut self, cmp: &mut impl FnMut(&T) -> Ordering, sides: &mut Sides) -> Option<usize> {
        let found = self.descend(cmp, sides);
        let (left, right) = found.map_or((None, None), |root| {
            (self.links[root].left, self.links[root].right)
        });
        self.hang_before_right(sides, left);
        self.hang_after_left(sides, right);
        found
    }

    fn descend(
        &mut self,
        cmp: &mut impl FnMut(&T) -> Ordering,
        sides: &mut Sides,
    ) -> Option<usize> {
        let mut next = self.here;
        while let Some(root) = next {
            let is_before = match cmp(&self.links[root].item) {
                Ordering::Equal => return Some(root),
                Ordering::Less => true,
                Ordering::Greater => false,
            };
            let child = if is_before {
                self.links[root].left
            } else {
                self.links[root].right
            };
            let Some(t) = child else {
                if is_before {
                    self.rlink(sides, root);
                } else {
                    self.llink(sides, root);
                }
                return None;
            };
            next = match (is_before, cmp(&self.links[t].item)) {
                (true, Ordering::Less) => {
                    self.rotate_right(root, t);
                    self.rlink(sides, t);
                    self.links[t].left
                }
                (true, Ordering::Equal) => {
                    self.rlink(sides, root);
                    return Some(t);
                }
                (true, Ordering::Greater) => {
                    self.llink(sides, t);
                    self.rlink(sides, root);
                    self.links[t].right
                }
                (false, Ordering::Greater) => {
                    self.links[root].right = self.links[t].left;
                    self.links[t].left = Some(root);
                    self.llink(sides, t);
                    self.links[t].right
                }
                (false, Ordering::Equal) => {
                    self.llink(sides, root);
                    return Some(t);
                }
                (false, Ordering::Less) => {
                    self.rlink(sides, t);
                    self.llink(sides, root);
                    self.links[t].left
                }
            };
        }
        None
    }

    /// `has_root`
    fn set_root(&mut self, root: usize, sides: &Sides) {
        self.links[root].left = sides.before;
        self.links[root].right = sides.after;
        self.here = Some(root);
    }

    /// `no_root`
    fn join(&mut self, sides: &Sides) {
        let Some(mut first) = sides.after else {
            self.here = sides.before;
            return;
        };
        while let Some(t) = self.links[first].left {
            first = t;
        }
        self.links[first].left = sides.before;
        self.here = sides.after;
    }

    fn push(&mut self, item: T, sides: &Sides) -> usize {
        self.links.push(Link {
            item,
            left: None,
            right: None,
        });
        self.set_root(self.links.len() - 1, sides);
        self.links.len() - 1
    }

    /// `dtmatch`
    pub fn dtmatch(&mut self, mut cmp: impl FnMut(&T) -> Ordering) -> Option<usize> {
        let mut sides = Sides::default();
        let found = self.search(&mut cmp, &mut sides);
        match found {
            Some(root) => self.set_root(root, &sides),
            None => self.join(&sides),
        }
        found
    }

    /// `dtdelete`: false when there is no such item.
    pub fn dtdelete(&mut self, mut cmp: impl FnMut(&T) -> Ordering) -> bool {
        let mut sides = Sides::default();
        let found = self.search(&mut cmp, &mut sides);
        self.join(&sides);
        found.is_some()
    }

    /// `dtinsert` for `Dtoset`: gives the number of the new item, or of the equal one that is there already.
    pub fn insert_in_set(&mut self, item: T, mut cmp: impl FnMut(&T) -> Ordering) -> usize {
        let mut sides = Sides::default();
        if let Some(root) = self.search(&mut cmp, &mut sides) {
            self.set_root(root, &sides);
            return root;
        }
        self.push(item, &sides)
    }

    /// `dtinsert` for `Dtobag`
    pub fn insert_in_bag(&mut self, item: T, mut cmp: impl FnMut(&T) -> Ordering) -> usize {
        let mut sides = Sides::default();
        if let Some(root) = self.search(&mut cmp, &mut sides) {
            self.links[root].left = None;
            self.links[root].right = sides.after;
            sides.after = Some(root);
        }
        self.push(item, &sides)
    }

    /// `dtnext`: the item after `at`; `cmp` compares the key of `at`.
    pub fn dtnext(&mut self, at: usize, mut cmp: impl FnMut(&T) -> Ordering) -> Option<usize> {
        let mut sides = Sides::default();
        let found = if self.here == Some(at) {
            sides.before = self.links[at].left;
            sides.after = self.links[at].right;
            Some(at)
        } else {
            self.search(&mut cmp, &mut sides)
        };
        if let Some(root) = found {
            self.links[root].left = sides.before;
            self.links[root].right = None;
            sides.before = Some(root);
        }
        let Some(after) = sides.after else {
            self.join(&sides);
            return None;
        };
        let root = self.rotate_first_up(after);
        sides.after = self.links[root].right;
        self.set_root(root, &sides);
        Some(root)
    }

    /// `dtflatten`: makes a list of the tree and gives its first item; go on with [`Self::dtlink`].
    pub fn dtflatten(&mut self) -> Option<usize> {
        let list = self.rotate_first_up(self.here?);
        let mut last = list;
        while let Some(right) = self.links[last].right {
            let r = self.rotate_first_up(right);
            self.links[last].right = Some(r);
            last = r;
        }
        self.here = Some(list);
        Some(list)
    }

    /// `dtlink`: the right child. That is the next item only as long as nothing is searched after `dtflatten`.
    pub fn dtlink(&self, at: usize) -> Option<usize> {
        self.links[at].right
    }
}
