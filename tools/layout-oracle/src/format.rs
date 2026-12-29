//! The dump of one run of the original `dot`, and what our layout is turned into to be compared with it.
//! The README beside this crate explains units, indices and stages.
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::collections::BTreeMap;

pub const FORMAT: u32 = 1;

/// A double; infinities and NaN are strings in JSON.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Number(pub f64);

impl Serialize for Number {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0.is_finite() {
            return serializer.serialize_f64(self.0);
        }
        if self.0.is_nan() {
            return serializer.serialize_str("nan");
        }
        serializer.serialize_str(if self.0 > 0.0 { "inf" } else { "-inf" })
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum NumberText {
    Finite(f64),
    Named(String),
}

impl<'de> Deserialize<'de> for Number {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match NumberText::deserialize(deserializer)? {
            NumberText::Finite(value) => Ok(Self(value)),
            NumberText::Named(name) => match name.as_str() {
                "nan" => Ok(Self(f64::NAN)),
                "inf" => Ok(Self(f64::INFINITY)),
                "-inf" => Ok(Self(f64::NEG_INFINITY)),
                _ => Err(D::Error::custom(format!("{name:?} is not a number"))),
            },
        }
    }
}

/// `[x, y]`
pub type Point = [Number; 2];
/// `[ll.x, ll.y, ur.x, ur.y]`
pub type Bounds = [Number; 4];

/// A string of the original; `Hex` holds the bytes of one that is not UTF-8.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Text {
    Plain(String),
    Hex { hex: String },
}

/// An attribute value; `Html` is one written between angle brackets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Text(Text),
    Html { html: Text },
}

/// A node of the input by position, or by name when the layout made it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum NodeRef {
    Input(usize),
    Made(Text),
}

macro_rules! records {
    ($($(#[$meta:meta])* $name:ident { $($(#[$field_meta:meta])* $field:ident: $type:ty,)* })*) => {
        $(
            $(#[$meta])*
            #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
            #[serde(deny_unknown_fields)]
            pub struct $name { $($(#[$field_meta])* pub $field: $type,)* }
        )*
    };
}

records! {
    Dump {
        format: u32,
        graphviz: String,
        graphs: Vec<Graph>,
    }

    Graph {
        engine: String,
        input: Input,
        components: Vec<Component>,
        #[serde(rename = "final")]
        placement: Placement,
    }

    /// The graph as cgraph read it. Nodes and edges are in creation order.
    Input {
        name: Text,
        directed: bool,
        strict: bool,
        graph_attrs: Vec<(Text, Value)>,
        node_attrs: Vec<(Text, Value)>,
        edge_attrs: Vec<(Text, Value)>,
        nodes: Vec<InputNode>,
        edges: Vec<InputEdge>,
        subgraphs: Vec<Subgraph>,
    }

    InputNode {
        name: Text,
        attrs: BTreeMap<String, Value>,
    }

    InputEdge {
        tail: usize,
        head: usize,
        key: Option<Text>,
        attrs: BTreeMap<String, Value>,
    }

    Subgraph {
        name: Text,
        attrs: BTreeMap<String, Value>,
        nodes: Vec<usize>,
        edges: Vec<usize>,
        subgraphs: Vec<Subgraph>,
    }

    /// One run of dotLayout. A stage that was not reached is absent.
    Component {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        init: Option<Init>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rank: Option<Ranking>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mincross: Option<Ordering>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        position: Option<Positions>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        splines: Option<Placement>,
    }

    Init {
        nodesep: i64,
        ranksep: i64,
        exact_ranksep: bool,
        rankdir: i64,
        flags: i64,
        has_labels: i64,
        charset: i64,
        quantum: Number,
        dpi: Number,
        ratio_kind: i64,
        ratio: Number,
        size: Point,
        landscape: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<Label>,
        nodes: Vec<InitNode>,
        edges: Vec<InitEdge>,
    }

    InitNode {
        node: NodeRef,
        shape: Option<Text>,
        width: Number,
        height: Number,
        width_in: Number,
        height_in: Number,
        lw: Number,
        rw: Number,
        ht: Number,
        has_port: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<Label>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        xlabel: Option<Label>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<serde_json::Value>,
    }

    InitEdge {
        edge: usize,
        minlen: i64,
        weight: i64,
        xpenalty: i64,
        count: i64,
        label_ontop: bool,
        tail_port: Port,
        head_port: Port,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<Label>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        xlabel: Option<Label>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tail_label: Option<Label>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        head_label: Option<Label>,
    }

    Port {
        name: Option<Text>,
        p: Point,
        theta: Number,
        r#box: Option<Bounds>,
        defined: bool,
        constrained: bool,
        clip: bool,
        dyna: bool,
        order: i64,
        side: i64,
    }

    /// The size of a label, before it has a position.
    Label {
        text: Option<Text>,
        is_html: bool,
        fontname: Option<Text>,
        fontsize: Number,
        dimen: Point,
        space: Point,
        valign: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<serde_json::Value>,
    }

    Ranking {
        nodesep: i64,
        ranksep: i64,
        exact_ranksep: bool,
        rankdir: i64,
        flags: i64,
        has_labels: i64,
        min_rank: i64,
        max_rank: i64,
        nodes: Vec<RankedNode>,
        edges: Vec<RankedEdge>,
        clusters: Vec<RankedCluster>,
    }

    RankedNode {
        node: NodeRef,
        rank: i64,
    }

    RankedEdge {
        edge: usize,
        minlen: i64,
        weight: i64,
    }

    RankedCluster {
        name: Text,
        parent: Option<usize>,
        min_rank: i64,
        max_rank: i64,
        label_pos: i64,
        border: [Point; 4],
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<Label>,
    }

    Ordering {
        min_rank: i64,
        max_rank: i64,
        has_flat_edges: bool,
        ranks: Vec<OrderedRank>,
        clusters: Vec<OrderedCluster>,
    }

    OrderedRank {
        rank: i64,
        items: Vec<OrderedItem>,
    }

    /// A place in a rank: an input node, a virtual node of an edge, or the space for a flat edge's label.
    OrderedItem {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node: Option<NodeRef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        edge: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        flat_label: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        has_label: Option<bool>,
        order: i64,
    }

    OrderedCluster {
        name: Text,
        parent: Option<usize>,
        min_rank: i64,
        max_rank: i64,
        /// For each rank the order of the first node and the number of nodes.
        spans: Vec<[i64; 2]>,
    }

    Positions {
        nodesep: i64,
        ranksep: i64,
        exact_ranksep: bool,
        rankdir: i64,
        flags: i64,
        has_labels: i64,
        min_rank: i64,
        max_rank: i64,
        bb: Bounds,
        ht1: Number,
        ht2: Number,
        border: [Point; 4],
        ranks: Vec<PlacedRank>,
        clusters: Vec<PositionedCluster>,
    }

    PlacedRank {
        rank: i64,
        ht1: Number,
        ht2: Number,
        pht1: Number,
        pht2: Number,
        items: Vec<PlacedItem>,
    }

    PlacedItem {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node: Option<NodeRef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        edge: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        flat_label: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        has_label: Option<bool>,
        pos: Point,
        lw: Number,
        rw: Number,
        ht: Number,
    }

    PositionedCluster {
        name: Text,
        parent: Option<usize>,
        bb: Bounds,
        ht1: Number,
        ht2: Number,
        border: [Point; 4],
    }

    /// The state after the splines of a component, or the finished layout.
    Placement {
        /// Only for the finished layout.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rankdir: Option<i64>,
        bb: Bounds,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<PlacedLabel>,
        nodes: Vec<PlacedNode>,
        edges: Vec<PlacedEdge>,
        clusters: Vec<PlacedCluster>,
    }

    PlacedNode {
        node: NodeRef,
        pos: Point,
        width: Number,
        height: Number,
        lw: Number,
        rw: Number,
        ht: Number,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<PlacedLabel>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        xlabel: Option<PlacedLabel>,
    }

    PlacedEdge {
        edge: usize,
        splines: Option<Vec<Bezier>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bb: Option<Bounds>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<PlacedLabel>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        xlabel: Option<PlacedLabel>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tail_label: Option<PlacedLabel>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        head_label: Option<PlacedLabel>,
    }

    PlacedCluster {
        name: Text,
        parent: Option<usize>,
        bb: Bounds,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<PlacedLabel>,
    }

    /// `pos` is there when the label has a position.
    PlacedLabel {
        is_set: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pos: Option<Point>,
        dimen: Point,
        space: Point,
    }

    /// `sp` and `ep` are the tips of the arrows, there when `sflag` and `eflag` are not 0.
    Bezier {
        sflag: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sp: Option<Point>,
        eflag: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ep: Option<Point>,
        points: Vec<Point>,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_back_every_bit_of_a_number() {
        // given
        let values = [0.1 + 0.2, 87.49315749940165, 5e-324, -0.0, f64::MAX];

        // when
        let read = values.map(|value| {
            let text = serde_json::to_string(&Number(value)).unwrap();
            serde_json::from_str::<Number>(&text).unwrap().0
        });

        // then
        assert_eq!(read.map(f64::to_bits), values.map(f64::to_bits));
    }

    #[test]
    fn should_write_infinity_as_a_string() {
        // given
        let value = Number(f64::NEG_INFINITY);

        // when
        let text = serde_json::to_string(&value).unwrap();

        // then
        assert_eq!(text, "\"-inf\"");
        assert_eq!(serde_json::from_str::<Number>(&text).unwrap(), value);
    }
}
