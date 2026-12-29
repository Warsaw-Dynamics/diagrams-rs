/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, cgraph/attr.c.

use std::collections::BTreeMap;

use super::{GraphId, Gv, Obj};
use crate::model::AgStr;

/// `AGRAPH`, `AGNODE`, `AGEDGE`
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AttrKind {
    Graph = 0,
    Node = 1,
    Edge = 2,
}

/// A declared attribute (`Agsym_t *`). The value of an object is read with `Gv::agxget`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Agsym {
    pub kind: AttrKind,
    id: usize,
}

#[derive(Clone)]
pub(super) struct Sym {
    id: usize,
    defval: AgStr,
}

/// Attributes declared in one graph; a subgraph also sees those of the graphs around it (`dtview`).
pub(super) type SymDict = BTreeMap<String, Sym>;

impl Gv {
    fn dict(&self, g: GraphId, kind: AttrKind) -> &SymDict {
        &self.graphs[g.index()].dicts[kind as usize]
    }

    fn dict_mut(&mut self, g: GraphId, kind: AttrKind) -> &mut SymDict {
        &mut self.graphs[g.index()].dicts[kind as usize]
    }

    /// `agdictsym`: looks in `g`, then in the graphs around it.
    fn dict_sym(&self, g: GraphId, kind: AttrKind, name: &str) -> Option<&Sym> {
        std::iter::successors(Some(g), |&g| self.agparent(g))
            .find_map(|g| self.dict(g, kind).get(name))
    }

    /// The defaults a new object of `g` gets (`agmakeattrs`).
    pub(super) fn default_attrs(&self, g: GraphId, kind: AttrKind) -> Vec<AgStr> {
        let declared = self.dict(self.agroot(g), kind);
        let mut values = vec![AgStr::text(""); declared.len()];
        for (name, sym) in declared {
            values[sym.id] = self.dict_sym(g, kind, name).unwrap_or(sym).defval.clone();
        }
        values
    }

    /// `agattr(g, kind, name, NULL)`: `agfindgraphattr`, `agfindnodeattr`, `agfindedgeattr`
    pub fn agfindattr(&self, g: GraphId, kind: AttrKind, name: &str) -> Option<Agsym> {
        self.dict_sym(g, kind, name)
            .map(|sym| Agsym { kind, id: sym.id })
    }

    /// `agattr(g, kind, name, value)`: declares an attribute or changes its default in `g`. The first declaration of a
    /// name gives existing objects the default; later ones only affect objects created afterwards. For `Graph` it also sets
    /// the value of `g`.
    pub fn agattr(&mut self, g: GraphId, kind: AttrKind, name: &str, value: &AgStr) -> Agsym {
        let root = self.agroot(g);
        let id = if let Some(local) = self.dict(g, kind).get(name) {
            let id = local.id;
            if kind == AttrKind::Graph {
                self.unview_subgraphs_attr(g, name, id);
            }
            self.dict_mut(g, kind).insert(
                name.to_owned(),
                Sym {
                    id,
                    defval: value.clone(),
                },
            );
            id
        } else if let Some(outer) = self.dict_sym(g, kind, name) {
            let id = outer.id;
            self.dict_mut(g, kind).insert(
                name.to_owned(),
                Sym {
                    id,
                    defval: value.clone(),
                },
            );
            id
        } else {
            let id = self.dict(root, kind).len();
            self.dict_mut(root, kind).insert(
                name.to_owned(),
                Sym {
                    id,
                    defval: value.clone(),
                },
            );
            self.add_attr(root, kind, value);
            id
        };
        let sym = Agsym { kind, id };
        if kind == AttrKind::Graph {
            self.agxset(g, sym, value);
        }
        sym
    }

    /// `addattr` on all objects of a kind
    fn add_attr(&mut self, root: GraphId, kind: AttrKind, value: &AgStr) {
        match kind {
            AttrKind::Graph => {
                let mut todo = vec![root];
                while let Some(g) = todo.pop() {
                    self.graphs[g.index()].attrs.push(value.clone());
                    todo.extend_from_slice(self.agsubgs(g));
                }
            }
            AttrKind::Node => {
                for n in self.agnodes(root) {
                    self.nodes[n.index()].attrs.push(value.clone());
                }
            }
            AttrKind::Edge => {
                for n in self.agnodes(root) {
                    for e in self.agoutedges(root, n) {
                        self.edges[e.index()].attrs.push(value.clone());
                    }
                }
            }
        }
    }

    /// `unviewsubgraphsattr`: a change in `parent` must not reach the subgraphs that exist already.
    fn unview_subgraphs_attr(&mut self, parent: GraphId, name: &str, id: usize) {
        for sub in self.agsubgs(parent).to_vec() {
            if self.dict(sub, AttrKind::Graph).contains_key(name) {
                continue;
            }
            if let Some(defval) = self.graphs[sub.index()].attrs.get(id).cloned() {
                self.dict_mut(sub, AttrKind::Graph)
                    .insert(name.to_owned(), Sym { id, defval });
            }
        }
    }

    fn attr_values(&self, obj: Obj) -> &[AgStr] {
        match obj {
            Obj::Graph(g) => &self.graphs[g.index()].attrs,
            Obj::Node(n) => &self.nodes[n.index()].attrs,
            Obj::Edge(e) => &self.edges[e.index()].attrs,
        }
    }

    /// `agxget`; `None` for an object without attributes, such as a virtual node.
    pub fn agxget(&self, obj: impl Into<Obj>, sym: Agsym) -> Option<&AgStr> {
        self.attr_values(obj.into()).get(sym.id)
    }

    /// `agget`; `None` when the attribute is not declared.
    pub fn agget(&self, obj: impl Into<Obj>, name: &str) -> Option<&AgStr> {
        let obj = obj.into();
        let (root, kind) = match obj {
            Obj::Graph(g) => (self.agroot(g), AttrKind::Graph),
            Obj::Node(n) => (self.node_root(n), AttrKind::Node),
            Obj::Edge(e) => (self.edge_root(e), AttrKind::Edge),
        };
        let id = self.dict(root, kind).get(name)?.id;
        self.attr_values(obj).get(id)
    }

    /// `agxset`
    pub fn agxset(&mut self, obj: impl Into<Obj>, sym: Agsym, value: &AgStr) {
        let obj = obj.into();
        let values = match obj {
            Obj::Graph(g) => &mut self.graphs[g.index()].attrs,
            Obj::Node(n) => &mut self.nodes[n.index()].attrs,
            Obj::Edge(e) => &mut self.edges[e.index()].attrs,
        };
        if let Some(slot) = values.get_mut(sym.id) {
            *slot = value.clone();
        }
        if let Obj::Graph(g) = obj {
            let root = self.agroot(g);
            let name = self
                .dict(root, AttrKind::Graph)
                .iter()
                .find(|(_, s)| s.id == sym.id)
                .map(|(name, _)| name.clone());
            if let Some(name) = name {
                self.dict_mut(g, AttrKind::Graph).insert(
                    name,
                    Sym {
                        id: sym.id,
                        defval: value.clone(),
                    },
                );
            }
        }
    }

    /// `agset`: false when the attribute is not declared.
    pub fn agset(&mut self, obj: impl Into<Obj>, name: &str, value: &AgStr) -> bool {
        let obj = obj.into();
        let (root, kind) = match obj {
            Obj::Graph(g) => (self.agroot(g), AttrKind::Graph),
            Obj::Node(n) => (self.node_root(n), AttrKind::Node),
            Obj::Edge(e) => (self.edge_root(e), AttrKind::Edge),
        };
        let Some(id) = self.dict(root, kind).get(name).map(|sym| sym.id) else {
            return false;
        };
        self.agxset(obj, Agsym { kind, id }, value);
        true
    }

    /// The attributes declared in the root graph `g` with their defaults, in the order of `agnxtattr`.
    pub fn declared_attrs(&self, g: GraphId, kind: AttrKind) -> Vec<(String, AgStr)> {
        self.dict(g, kind)
            .iter()
            .map(|(name, sym)| (name.clone(), sym.defval.clone()))
            .collect()
    }

    /// `agcopyattr`: copies the attribute values to an object of the same kind, up to the first that is not declared there.
    pub fn agcopyattr(&mut self, from: impl Into<Obj>, to: impl Into<Obj>) {
        let (from, to) = (from.into(), to.into());
        let (root, kind) = match from {
            Obj::Graph(g) => (self.agroot(g), AttrKind::Graph),
            Obj::Node(n) => (self.node_root(n), AttrKind::Node),
            Obj::Edge(e) => (self.edge_root(e), AttrKind::Edge),
        };
        let syms: Vec<(String, usize)> = self
            .dict(root, kind)
            .iter()
            .map(|(name, sym)| (name.clone(), sym.id))
            .collect();
        for (name, id) in syms {
            let Some(value) = self.attr_values(from).get(id).cloned() else {
                return;
            };
            if !self.agset(to, &name, &value) {
                return;
            }
        }
    }
}
