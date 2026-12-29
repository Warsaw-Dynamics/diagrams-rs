/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/emit.c: which objects are on which layer.

use super::Job;
use crate::graph::{Gv, atoi};
use crate::model::*;
use crate::shapes::attrs_of;
use crate::shapes::utils::late_string;

/// More layers than this are left out.
const MOST_LAYERS: usize = 64;

pub(super) struct Layers {
    names: Vec<String>,
    count: i32,
    /// `layersep`
    delims: String,
    /// `layerlistsep`
    list_delims: String,
    selected: Vec<i32>,
}

/// `is_natural_number` and `atoi`
fn natural_number(text: &str) -> Option<i32> {
    text.bytes().all(|c| c.is_ascii_digit()).then(|| atoi(text))
}

/// `strtok`
fn tokens<'a>(text: &'a str, delims: &'a str) -> impl Iterator<Item = &'a str> {
    text.split(|c| delims.contains(c))
        .filter(|token| !token.is_empty())
}

impl Layers {
    pub(super) fn new(gv: &mut Gv, g: GraphId) -> Self {
        let get = |name: &str| gv.agget(g, name).map(|value| value.as_str().to_owned());
        let Some(text) = get("layers") else {
            return Self {
                names: Vec::new(),
                count: 1,
                delims: String::new(),
                list_delims: String::new(),
                selected: vec![1],
            };
        };
        let delims = get("layersep").unwrap_or_else(|| ":\t ".to_owned());
        let mut list_delims = get("layerlistsep").unwrap_or_else(|| ",".to_owned());
        let select = get("layerselect").filter(|spec| !spec.is_empty());
        if delims.contains(|c| list_delims.contains(c)) {
            gv.messages.push(
                "a character is in both layersep and layerlistsep; layerlistsep is ignored"
                    .to_owned(),
            );
            list_delims.clear();
        }
        let mut names: Vec<String> = tokens(&text, &delims).map(str::to_owned).collect();
        if names.len() > MOST_LAYERS {
            gv.messages.push(format!(
                "only the first {MOST_LAYERS} of {} layers are drawn",
                names.len()
            ));
            names.truncate(MOST_LAYERS);
        }
        let count = names.len() as i32;
        let mut layers = Self {
            names,
            count,
            delims,
            list_delims,
            selected: (1..=count).collect(),
        };
        if let Some(spec) = select {
            let selected: Vec<i32> = (1..=count)
                .filter(|&layer| layers.is_selected(layer, &spec))
                .collect();
            if selected.is_empty() {
                gv.messages.push(format!(
                    "layerselect={spec:?} names none of the layers and is ignored"
                ));
            } else {
                layers.selected = selected;
            }
        }
        layers
    }

    pub(super) fn selected(&self) -> Vec<i32> {
        self.selected.clone()
    }

    fn index_of(&self, name: &str, all: i32) -> i32 {
        if name == "all" {
            return all;
        }
        let find = || {
            self.names
                .iter()
                .position(|known| known == name)
                .map(|i| i as i32 + 1)
        };
        natural_number(name).or_else(find).unwrap_or(-1)
    }

    /// `selectedLayer`
    fn is_selected(&self, layer: i32, spec: &str) -> bool {
        tokens(spec, &self.list_delims).any(|part| {
            let mut ends = tokens(part, &self.delims);
            match (ends.next(), ends.next()) {
                (Some(from), Some(to)) => {
                    let (n0, n1) = (self.index_of(from, 0), self.index_of(to, self.count));
                    (n0 >= 0 || n1 >= 0) && n0.min(n1) <= layer && layer <= n0.max(n1)
                }
                (Some(name), None) => self.index_of(name, layer) == layer,
                _ => false,
            }
        })
    }
}

impl Job<'_> {
    /// Whether an object with this attribute `layer` is on the layer; None when it does not say.
    fn layer_of(&self, spec: &str) -> Option<bool> {
        if self.layers.count <= 1 || self.layers.is_selected(self.layer, spec) {
            return Some(true);
        }
        (!spec.is_empty()).then_some(false)
    }

    fn spec(&self, obj: impl Into<crate::graph::Obj>) -> String {
        late_string(&attrs_of(self.gv, obj), "layer", "")
    }

    pub(super) fn node_in_layer(&self, n: NodeId) -> bool {
        self.layer_of(&self.spec(n)).unwrap_or_else(|| {
            let mut edges = self.gv.agoutedges(self.g, n);
            edges.extend(self.gv.aginedges(self.g, n));
            edges.is_empty()
                || edges
                    .into_iter()
                    .any(|e| self.layer_of(&self.spec(e)) != Some(false))
        })
    }

    pub(super) fn edge_in_layer(&self, e: EdgeId) -> bool {
        self.layer_of(&self.spec(e)).unwrap_or_else(|| {
            let ends = [self.gv.agtail(e), self.gv.aghead(e)];
            ends.into_iter()
                .any(|n| self.layer_of(&self.spec(n)) != Some(false))
        })
    }

    pub(super) fn clust_in_layer(&self, sg: GraphId) -> bool {
        self.layer_of(&self.spec(sg)).unwrap_or_else(|| {
            self.gv
                .agnodes(sg)
                .into_iter()
                .any(|n| self.node_in_layer(n))
        })
    }
}
