//! The only calls into graphviz-layout: a dumped input graph in, our layout in the format of the dumps out.
use crate::format::{
    Bounds, Component, Init, InitEdge, InitNode, Input, Label, NodeRef, Number, OrderedCluster,
    OrderedItem, OrderedRank, Ordering, PlacedCluster, PlacedEdge, PlacedItem, PlacedLabel,
    PlacedNode, PlacedRank, Placement, Point, Port, PositionedCluster, Positions, RankedCluster,
    RankedEdge, RankedNode, Ranking, Subgraph, Text, Value,
};
use graphviz_layout::internals::{
    self as gv, Boxf, EdgeId, GraphId, Gv, HtmlChild, HtmlData, HtmlLabel, HtmlTable, HtmlText,
    LabelBody, LabelId, NodeId, Phase, Pointf, ShapeInfo, TextLabel, TextSpan,
};
use graphviz_layout::{Element, Graph, GraphKind};
use serde_json::json;
use std::collections::{BTreeMap, HashMap};

/// What a layout gives for one graph. A stage it does not report yet stays `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub components: Vec<Component>,
    pub placement: Option<Placement>,
}

/// Something that lays a graph out as `dot` does.
pub trait Engine {
    fn lay_out(&self, graph: &Input) -> Result<Layout, String>;
}

pub struct GraphvizLayout;

impl Engine for GraphvizLayout {
    fn lay_out(&self, input: &Input) -> Result<Layout, String> {
        let (graph, reader) = build(input).map_err(|error| error.to_string())?;
        let mut components: Vec<Component> = Vec::new();
        let root = graph.root();
        let (state, result) = graph.lay_out_observed(&mut |gv, g, phase| {
            if phase == Phase::Init {
                components.push(Component {
                    init: None,
                    rank: None,
                    mincross: None,
                    position: None,
                    splines: None,
                });
            }
            let Some(component) = components.last_mut() else {
                return;
            };
            match phase {
                Phase::Init => component.init = Some(reader.init(gv, g)),
                Phase::Rank => component.rank = Some(reader.rank(gv, g)),
                Phase::Mincross => component.mincross = Some(reader.mincross(gv, g)),
                Phase::Position => component.position = Some(reader.position(gv, g)),
                Phase::Splines => component.splines = Some(reader.placement(gv, g)),
            }
        });
        // The original leaves a drawing behind too when it gives up; only a layout of ours that was refused is an error.
        if let Err(error) = &result
            && components.is_empty()
        {
            return Err(error.to_string());
        }
        let rankdir = i64::from(state[root].rankdir2);
        let placement = Placement {
            rankdir: Some(rankdir),
            ..reader.placement(&state, root)
        };
        Ok(Layout {
            components,
            placement: Some(placement),
        })
    }
}

/// How the bytes of a DOT file become text for the layout.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Utf8,
    /// One character for each byte, as `charset=latin1` reads them.
    Bytes,
}

impl Encoding {
    fn of(input: &Input) -> Self {
        let charset = input
            .graph_attrs
            .iter()
            .find(|(name, _)| matches!(name, Text::Plain(name) if name == "charset"));
        let Some((_, Value::Text(Text::Plain(charset)))) = charset else {
            return Self::Utf8;
        };
        let latin1 = [
            "latin-1",
            "latin1",
            "l1",
            "iso-8859-1",
            "iso_8859-1",
            "iso8859-1",
            "iso-ir-100",
        ];
        if latin1.iter().any(|name| charset.eq_ignore_ascii_case(name)) {
            Self::Bytes
        } else {
            Self::Utf8
        }
    }

    fn decode(self, text: &Text) -> String {
        match text {
            Text::Plain(text) if self == Self::Utf8 => text.clone(),
            Text::Plain(text) => text.bytes().map(char::from).collect(),
            Text::Hex { hex } => {
                let byte =
                    |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok();
                hex.as_bytes()
                    .chunks(2)
                    .filter_map(byte)
                    .map(char::from)
                    .collect()
            }
        }
    }
}

struct OwnedValue {
    text: String,
    is_html: bool,
}

impl OwnedValue {
    fn new(enc: Encoding, value: &Value) -> Self {
        match value {
            Value::Text(text) => Self {
                text: enc.decode(text),
                is_html: false,
            },
            Value::Html { html } => Self {
                text: enc.decode(html),
                is_html: true,
            },
        }
    }

    fn get(&self) -> graphviz_layout::Value<'_> {
        if self.is_html {
            graphviz_layout::Value::Html(&self.text)
        } else {
            graphviz_layout::Value::Text(&self.text)
        }
    }
}

type Result2<T> = graphviz_layout::GvResult<T>;

fn build(input: &Input) -> Result2<(Graph, Reader)> {
    let kind = if input.directed {
        GraphKind::Directed
    } else {
        GraphKind::Undirected
    };
    let enc = Encoding::of(input);
    let name = enc.decode(&input.name);
    let mut graph = if input.strict {
        Graph::new_strict(&name, kind)?
    } else {
        Graph::new(&name, kind)?
    };
    let root = graph.root();
    for (name, value) in &input.graph_attrs {
        graph.set(root, &enc.decode(name), OwnedValue::new(enc, value).get())?;
    }
    for (name, value) in &input.node_attrs {
        graph.set_node_default(root, &enc.decode(name), OwnedValue::new(enc, value).get())?;
    }
    for (name, value) in &input.edge_attrs {
        graph.set_edge_default(root, &enc.decode(name), OwnedValue::new(enc, value).get())?;
    }
    let mut nodes = Vec::new();
    for node in &input.nodes {
        let n = graph.add_node(root, &enc.decode(&node.name))?;
        set_attrs(&mut graph, n, &node.attrs, enc)?;
        nodes.push(n);
    }
    let mut subgraphs = Vec::new();
    for subgraph in &input.subgraphs {
        add_subgraph(&mut graph, root, (subgraph, enc), &nodes, &mut subgraphs)?;
    }
    let mut homes = vec![root; input.edges.len()];
    for (id, subgraph) in &subgraphs {
        subgraph.edges.iter().for_each(|&e| homes[e] = *id);
    }
    let mut edges = Vec::new();
    // The text has an edge in the innermost subgraph, so it is added there and not to the graph first: which of several
    // parallel edges the layout finds depends on it.
    for (edge, home) in input.edges.iter().zip(homes) {
        let key = edge.key.as_ref().map(|key| enc.decode(key));
        let e = graph.add_edge(home, nodes[edge.tail], nodes[edge.head], key.as_deref())?;
        set_attrs(&mut graph, e, &edge.attrs, enc)?;
        edges.push(e);
    }
    for (id, subgraph) in subgraphs {
        for &e in &subgraph.edges {
            graph.include_edge(id, edges[e])?;
        }
        // Last, so that the subgraphs do not inherit them: the dump has the values that differ from those of the root graph.
        set_attrs(&mut graph, id, &subgraph.attrs, enc)?;
    }
    let reader = Reader {
        nodes: nodes.into_iter().zip(0..).collect(),
        edges: edges.into_iter().zip(0..).collect(),
    };
    Ok((graph, reader))
}

fn set_attrs(
    graph: &mut Graph,
    element: impl Into<Element>,
    attrs: &BTreeMap<String, Value>,
    enc: Encoding,
) -> Result2<()> {
    let element = element.into();
    attrs
        .iter()
        .try_for_each(|(name, value)| graph.set(element, name, OwnedValue::new(enc, value).get()))
}

/// Adds the subgraph with its nodes and those in it; the list gets each before its own.
fn add_subgraph<'a>(
    graph: &mut Graph,
    parent: GraphId,
    (sub, enc): (&'a Subgraph, Encoding),
    nodes: &[NodeId],
    all: &mut Vec<(GraphId, &'a Subgraph)>,
) -> Result2<()> {
    let name = enc.decode(&sub.name);
    // Without a name it takes an id from the counter that also numbers the nodes the layout adds.
    let is_anonymous = name
        .strip_prefix('%')
        .is_some_and(|id| id.parse::<u64>().is_ok());
    let id = graph.add_subgraph(parent, (!is_anonymous).then_some(name.as_str()))?;
    all.push((id, sub));
    for &n in &sub.nodes {
        graph.include_node(id, nodes[n])?;
    }
    sub.subgraphs
        .iter()
        .try_for_each(|part| add_subgraph(graph, id, (part, enc), nodes, all))
}

/// Reads our state in the format of the dumps.
struct Reader {
    nodes: HashMap<NodeId, usize>,
    edges: HashMap<EdgeId, usize>,
}

fn number(value: f64) -> Number {
    Number(value)
}

fn point(p: Pointf) -> Point {
    [Number(p.x), Number(p.y)]
}

fn bounds(b: Boxf) -> Bounds {
    [
        Number(b.ll.x),
        Number(b.ll.y),
        Number(b.ur.x),
        Number(b.ur.y),
    ]
}

fn text(text: &str) -> Text {
    Text::Plain(text.to_owned())
}

/// `put_char` of the dump
fn letter(c: u8) -> String {
    if c > 0x20 && c < 0x7f {
        char::from(c).to_string()
    } else {
        String::new()
    }
}

fn json_point(p: Pointf) -> serde_json::Value {
    json!(point(p))
}

fn span_detail(span: &TextSpan) -> serde_json::Value {
    let mut out = json!({
        "text": span.str,
        "size": json_point(span.size),
        "yoffset_layout": number(span.yoffset_layout),
        "yoffset_centerline": number(span.yoffset_centerline),
        "just": letter(span.just),
    });
    if let Some(name) = &span.font.name {
        out["fontname"] = json!(name.as_str());
        out["fontsize"] = json!(number(span.font.size));
        out["flags"] = json!(span.font.flags);
    }
    out
}

/// A line of a plain label; of an empty one the original sets only the height.
fn line_detail(span: &TextSpan) -> serde_json::Value {
    if span.str.is_empty() {
        return json!({"text": "", "height": number(span.size.y), "just": letter(span.just)});
    }
    span_detail(span)
}

fn html_data(data: &HtmlData) -> serde_json::Value {
    json!({
        "box": bounds(data.boxf),
        "port": data.port,
        "space": data.space,
        "border": data.border,
        "pad": data.pad,
        "sides": data.sides,
    })
}

fn table_detail(table: &HtmlTable) -> serde_json::Value {
    let mut out = html_data(&table.data);
    out["kind"] = json!("table");
    out["rows"] = json!(table.row_count);
    out["columns"] = json!(table.column_count);
    let cells = table.cells.iter().map(|cell| {
        let mut out = html_data(&cell.data);
        out["row"] = json!(cell.row);
        out["column"] = json!(cell.col);
        out["child"] = match &cell.child {
            HtmlChild::Table(table) => table_detail(table),
            HtmlChild::Text(text) => text_detail(text),
            HtmlChild::Image(image) => json!({"kind": "image", "box": bounds(image.boxf)}),
        };
        out
    });
    out["cells"] = cells.collect();
    out
}

fn text_detail(text: &HtmlText) -> serde_json::Value {
    let lines: serde_json::Value = text
        .spans
        .iter()
        .map(|line| {
            let spans: serde_json::Value = line.items.iter().map(span_detail).collect();
            json!({
                "width": number(line.size),
                "baseline": number(line.lfsize),
                "just": letter(line.just),
                "spans": spans,
            })
        })
        .collect();
    json!({"kind": "text", "box": bounds(text.boxf), "simple": text.simple, "lines": lines})
}

fn size_label(label: &TextLabel) -> Label {
    let detail = match &label.u {
        LabelBody::Text(_) if label.html => json!({"html": null}),
        LabelBody::Text(spans) => {
            json!({"spans": spans.iter().map(line_detail).collect::<serde_json::Value>()})
        }
        LabelBody::Html(html) => json!({"html": match &**html {
            HtmlLabel::Table(table) => table_detail(table),
            HtmlLabel::Text(text) => text_detail(text),
        }}),
    };
    Label {
        text: Some(text(&label.text)),
        is_html: label.html,
        fontname: Some(text(&label.fontname)),
        fontsize: number(label.fontsize),
        dimen: point(label.dimen),
        space: point(label.space),
        valign: letter(label.valign),
        detail: Some(detail),
    }
}

fn record_detail(state: &Gv, field: &gv::Field) -> serde_json::Value {
    let mut out = json!({
        "size": json_point(field.size),
        "box": bounds(field.b),
        "port": field.id,
        "is_horizontal": field.lr,
        "sides": field.sides,
        "fields": field.fld.iter().map(|part| record_detail(state, part)).collect::<serde_json::Value>(),
    });
    if let Some(l) = field.lp {
        out["label"] = json!(size_label(&state[l]));
    }
    out
}

fn shape_detail(state: &Gv, n: NodeId) -> Option<serde_json::Value> {
    let info = &state[n];
    let mut out = json!({
        "outline_width_in": number(info.outline_width),
        "outline_height_in": number(info.outline_height),
    });
    match &info.shape_info {
        ShapeInfo::None => return None,
        ShapeInfo::Record(field) => out["record"] = record_detail(state, field),
        ShapeInfo::Polygon(polygon) => {
            // The dump leaves out the last ring, the outline with the width of the pen.
            let count = polygon.sides * polygon.peripheries.max(1);
            out["polygon"] = json!({
                "is_regular": polygon.regular,
                "sides": polygon.sides,
                "peripheries": polygon.peripheries,
                "orientation": number(polygon.orientation),
                "distortion": number(polygon.distortion),
                "skew": number(polygon.skew),
                "vertices": polygon.vertices.iter().take(count).map(|&p| point(p)).collect::<Vec<_>>(),
            });
        }
    }
    Some(out)
}

fn read_port(port: &gv::Port) -> Port {
    Port {
        name: port.name.as_ref().map(|name| text(name)),
        p: point(port.p),
        theta: number(port.theta),
        r#box: port.bp.map(bounds),
        defined: port.defined,
        constrained: port.constrained,
        clip: port.clip,
        dyna: port.dyna,
        order: port.order.into(),
        side: port.side.into(),
    }
}

/// Where a virtual or real node of a rank comes from.
struct Place {
    node: Option<NodeRef>,
    edge: Option<usize>,
    flat_label: Option<usize>,
    has_label: Option<bool>,
}

fn border(state: &Gv, g: GraphId) -> [Point; 4] {
    state[g].border.map(point)
}

/// The clusters below `g`, each before its own, with the position of the one around it.
fn clusters(state: &Gv, g: GraphId) -> Vec<(GraphId, Text, Option<usize>)> {
    fn walk(
        state: &Gv,
        g: GraphId,
        parent: Option<usize>,
        out: &mut Vec<(GraphId, Text, Option<usize>)>,
    ) {
        for &cluster in &state[g].clust {
            let own = out.len();
            out.push((cluster, text(state.agnameof_graph(cluster)), parent));
            walk(state, cluster, Some(own), out);
        }
    }
    let mut out = Vec::new();
    walk(state, g, None, &mut out);
    out
}

impl Reader {
    fn node(&self, state: &Gv, n: NodeId) -> NodeRef {
        self.nodes.get(&n).map_or_else(
            || NodeRef::Made(text(state.agnameof(n))),
            |&at| NodeRef::Input(at),
        )
    }

    /// `put_edge` of the dump: the input edge behind an edge of the layout.
    fn edge(&self, state: &Gv, e: Option<EdgeId>) -> Option<usize> {
        let mut e = e?;
        while let Some(original) = state[e]
            .to_orig
            .filter(|_| state[e].edge_type != gv::NORMAL)
        {
            e = original;
        }
        self.edges
            .get(&e.out_half())
            .copied()
            .filter(|_| state[e].edge_type == gv::NORMAL)
    }

    /// The edges of `g` in creation order.
    fn list_edges(&self, state: &Gv, g: GraphId) -> Vec<(usize, EdgeId)> {
        let edges = state
            .agnodes(g)
            .into_iter()
            .flat_map(|n| state.agoutedges(g, n));
        let mut edges: Vec<(usize, EdgeId)> = edges
            .filter_map(|e| Some((*self.edges.get(&e)?, e)))
            .collect();
        edges.sort_unstable();
        edges
    }

    fn init(&self, state: &Gv, g: GraphId) -> Init {
        let info = &state[g];
        let drawing = info.drawing.as_deref().cloned().unwrap_or_default();
        let label = |l: Option<LabelId>| l.map(|l| size_label(&state[l]));
        let node = |n: NodeId| {
            let info = &state[n];
            InitNode {
                node: self.node(state, n),
                shape: info.shape.as_ref().map(|shape| text(&shape.name)),
                width: number(gv::inch2ps(info.width)),
                height: number(gv::inch2ps(info.height)),
                width_in: number(info.width),
                height_in: number(info.height),
                lw: number(info.lw),
                rw: number(info.rw),
                ht: number(info.ht),
                has_port: info.has_port,
                label: label(info.label),
                xlabel: label(info.xlabel),
                detail: shape_detail(state, n),
            }
        };
        let edge = |(at, e): (usize, EdgeId)| {
            let info = &state[e];
            InitEdge {
                edge: at,
                minlen: info.minlen.into(),
                weight: info.weight.into(),
                xpenalty: info.xpenalty.into(),
                count: info.count.into(),
                label_ontop: info.label_ontop,
                tail_port: read_port(&info.tail_port),
                head_port: read_port(&info.head_port),
                label: label(info.label),
                xlabel: label(info.xlabel),
                tail_label: label(info.tail_label),
                head_label: label(info.head_label),
            }
        };
        Init {
            nodesep: info.nodesep.into(),
            ranksep: info.ranksep.into(),
            exact_ranksep: info.exact_ranksep,
            rankdir: info.rankdir2.into(),
            flags: info.flags.into(),
            has_labels: info.has_labels.into(),
            charset: info.charset.into(),
            quantum: number(drawing.quantum),
            dpi: number(drawing.dpi),
            ratio_kind: drawing.ratio_kind as i64,
            ratio: number(drawing.ratio),
            size: point(drawing.size),
            landscape: drawing.landscape,
            label: label(info.label),
            nodes: state.agnodes(g).into_iter().map(node).collect(),
            edges: self.list_edges(state, g).into_iter().map(edge).collect(),
        }
    }

    fn rank(&self, state: &Gv, g: GraphId) -> Ranking {
        let info = &state[g];
        let node = |n| RankedNode {
            node: self.node(state, n),
            rank: state[n].rank.into(),
        };
        let edge = |(edge, e): (usize, EdgeId)| RankedEdge {
            edge,
            minlen: state[e].minlen.into(),
            weight: state[e].weight.into(),
        };
        let cluster = |(g, name, parent): (GraphId, Text, Option<usize>)| {
            let info = &state[g];
            RankedCluster {
                name,
                parent,
                min_rank: info.minrank.into(),
                max_rank: info.maxrank.into(),
                label_pos: info.label_pos.into(),
                border: border(state, g),
                label: info.label.map(|l| size_label(&state[l])),
            }
        };
        Ranking {
            nodesep: info.nodesep.into(),
            ranksep: info.ranksep.into(),
            exact_ranksep: info.exact_ranksep,
            rankdir: info.rankdir2.into(),
            flags: info.flags.into(),
            has_labels: info.has_labels.into(),
            min_rank: info.minrank.into(),
            max_rank: info.maxrank.into(),
            nodes: state.agnodes(g).into_iter().map(node).collect(),
            edges: self.list_edges(state, g).into_iter().map(edge).collect(),
            clusters: clusters(state, g).into_iter().map(cluster).collect(),
        }
    }

    fn place(&self, state: &Gv, n: NodeId) -> Place {
        let info = &state[n];
        let nothing = Place {
            node: None,
            edge: None,
            flat_label: None,
            has_label: None,
        };
        if info.node_type == gv::NORMAL {
            return Place {
                node: Some(self.node(state, n)),
                ..nothing
            };
        }
        if info.alg.is_some() {
            return Place {
                flat_label: self.edge(state, info.alg),
                ..nothing
            };
        }
        let e = info.out.first().or(info.in_.first()).copied();
        Place {
            edge: self.edge(state, e),
            has_label: Some(info.label.is_some()),
            ..nothing
        }
    }

    fn rank_nodes(state: &Gv, g: GraphId, r: i32) -> Vec<NodeId> {
        let count = state[g].rank.get(r).map_or(0, |rank| rank.n);
        (0..count).filter_map(|i| state.rank_v(g, r, i)).collect()
    }

    fn mincross(&self, state: &Gv, g: GraphId) -> Ordering {
        let info = &state[g];
        let item = |n| {
            let Place {
                node,
                edge,
                flat_label,
                has_label,
            } = self.place(state, n);
            OrderedItem {
                node,
                edge,
                flat_label,
                has_label,
                order: state[n].order.into(),
            }
        };
        let ranks = (info.minrank..=info.maxrank).map(|r| OrderedRank {
            rank: r.into(),
            items: Self::rank_nodes(state, g, r)
                .into_iter()
                .map(item)
                .collect(),
        });
        let cluster = |(g, name, parent): (GraphId, Text, Option<usize>)| {
            let info = &state[g];
            let ranks = (info.minrank..=info.maxrank).filter(|&r| info.rank.get(r).is_some());
            let span = |r: i32| {
                let count = info.rank.get(r).map_or(0, |rank| rank.n);
                let first = state.rank_v(g, r, 0).filter(|_| count > 0);
                [first.map_or(-1, |n| state[n].order.into()), count.into()]
            };
            OrderedCluster {
                name,
                parent,
                min_rank: info.minrank.into(),
                max_rank: info.maxrank.into(),
                spans: ranks.map(span).collect(),
            }
        };
        Ordering {
            min_rank: info.minrank.into(),
            max_rank: info.maxrank.into(),
            has_flat_edges: info.has_flat_edges,
            ranks: ranks.collect(),
            clusters: clusters(state, g).into_iter().map(cluster).collect(),
        }
    }

    fn position(&self, state: &Gv, g: GraphId) -> Positions {
        let info = &state[g];
        let item = |n| {
            let Place {
                node,
                edge,
                flat_label,
                has_label,
            } = self.place(state, n);
            let info = &state[n];
            PlacedItem {
                node,
                edge,
                flat_label,
                has_label,
                pos: point(info.coord),
                lw: number(info.lw),
                rw: number(info.rw),
                ht: number(info.ht),
            }
        };
        let rank = |r: i32| {
            let rank = info.rank.get(r)?;
            Some(PlacedRank {
                rank: r.into(),
                ht1: number(rank.ht1),
                ht2: number(rank.ht2),
                pht1: number(rank.pht1),
                pht2: number(rank.pht2),
                items: Self::rank_nodes(state, g, r)
                    .into_iter()
                    .map(item)
                    .collect(),
            })
        };
        let cluster = |(g, name, parent): (GraphId, Text, Option<usize>)| PositionedCluster {
            name,
            parent,
            bb: bounds(state[g].bb),
            ht1: number(state[g].ht1),
            ht2: number(state[g].ht2),
            border: border(state, g),
        };
        Positions {
            nodesep: info.nodesep.into(),
            ranksep: info.ranksep.into(),
            exact_ranksep: info.exact_ranksep,
            rankdir: info.rankdir2.into(),
            flags: info.flags.into(),
            has_labels: info.has_labels.into(),
            min_rank: info.minrank.into(),
            max_rank: info.maxrank.into(),
            bb: bounds(info.bb),
            ht1: number(info.ht1),
            ht2: number(info.ht2),
            border: border(state, g),
            ranks: (info.minrank..=info.maxrank).filter_map(rank).collect(),
            clusters: clusters(state, g).into_iter().map(cluster).collect(),
        }
    }

    fn placement(&self, state: &Gv, g: GraphId) -> Placement {
        let label = |l: Option<LabelId>| {
            let label = &state[l?];
            Some(PlacedLabel {
                is_set: label.set,
                pos: label.set.then(|| point(label.pos)),
                dimen: point(label.dimen),
                space: point(label.space),
            })
        };
        let node = |n: NodeId| {
            let info = &state[n];
            PlacedNode {
                node: self.node(state, n),
                pos: point(info.coord),
                width: number(gv::inch2ps(info.width)),
                height: number(gv::inch2ps(info.height)),
                lw: number(info.lw),
                rw: number(info.rw),
                ht: number(info.ht),
                label: label(info.label),
                xlabel: label(info.xlabel),
            }
        };
        let bezier = |bz: &gv::Bezier| crate::format::Bezier {
            sflag: bz.sflag.into(),
            sp: (bz.sflag != 0).then(|| point(bz.sp)),
            eflag: bz.eflag.into(),
            ep: (bz.eflag != 0).then(|| point(bz.ep)),
            points: bz.list.iter().map(|&p| point(p)).collect(),
        };
        let edge = |(edge, e): (usize, EdgeId)| {
            let info = &state[e];
            PlacedEdge {
                edge,
                splines: info
                    .spl
                    .as_ref()
                    .map(|spl| spl.list.iter().map(bezier).collect()),
                bb: info.spl.as_ref().map(|spl| bounds(spl.bb)),
                label: label(info.label),
                xlabel: label(info.xlabel),
                tail_label: label(info.tail_label),
                head_label: label(info.head_label),
            }
        };
        let cluster = |(g, name, parent): (GraphId, Text, Option<usize>)| PlacedCluster {
            name,
            parent,
            bb: bounds(state[g].bb),
            label: label(state[g].label),
        };
        Placement {
            rankdir: None,
            bb: bounds(state[g].bb),
            label: label(state[g].label),
            nodes: state.agnodes(g).into_iter().map(node).collect(),
            edges: self.list_edges(state, g).into_iter().map(edge).collect(),
            clusters: clusters(state, g).into_iter().map(cluster).collect(),
        }
    }
}
