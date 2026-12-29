//! A line-based notation for graphs, to keep samples and tests short.
//!
//! ```text
//! set LR ortho nodesep=20 ranksep=40
//! node a 60x40 ellipse port:f1=aim(10,0) port:e=east
//! cluster c in=outer label=Title : a b
//! edge a:f1 b label=text tail=1 head=* min=2 weight=3 free lhead=c
//! rank same a b
//! ```
//!
//! Nodes that only edges, clusters or ranks mention get a size from their name.

use diagram_layout::*;

/// Size of a text in the gallery's font, roughly.
pub fn text_size(text: &str) -> Size {
    Size::new(text.chars().count() as f64 * 7.2 + 2.0, 15.0)
}

pub fn read(notation: &str) -> Graph {
    let mut graph = Graph::default();
    for line in notation
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        match word {
            "set" => rest
                .split(' ')
                .for_each(|word| read_setting(&mut graph.settings, word)),
            "node" => read_node(&mut graph, rest),
            "cluster" => read_cluster(&mut graph, rest),
            "edge" => read_edge(&mut graph, rest),
            "rank" => read_rank(&mut graph, rest),
            _ => panic!("unknown line: {line}"),
        }
    }
    graph
}

fn read_setting(settings: &mut Settings, word: &str) {
    match word.split_once('=') {
        Some(("nodesep", value)) => settings.node_separation = number(value),
        Some(("ranksep", value)) => settings.rank_separation = number(value),
        _ => match word {
            "TB" => settings.direction = Direction::TopToBottom,
            "BT" => settings.direction = Direction::BottomToTop,
            "LR" => settings.direction = Direction::LeftToRight,
            "RL" => settings.direction = Direction::RightToLeft,
            "splines" => settings.edge_style = EdgeStyle::Splines,
            "polyline" => settings.edge_style = EdgeStyle::Polyline,
            "ortho" => settings.edge_style = EdgeStyle::Orthogonal,
            "straight" => settings.edge_style = EdgeStyle::Straight,
            "apart" => settings.cluster_ranking = ClusterRanking::Apart,
            _ => panic!("unknown setting: {word}"),
        },
    }
}

fn number(text: &str) -> f64 {
    text.parse()
        .unwrap_or_else(|_| panic!("not a number: {text}"))
}

fn pair(text: &str, separator: char) -> (f64, f64) {
    let (a, b) = text
        .split_once(separator)
        .unwrap_or_else(|| panic!("not a pair: {text}"));
    (number(a), number(b))
}

/// The node's index; a new node is as large as its name needs.
fn node_index(graph: &mut Graph, id: &str) -> usize {
    if let Some(index) = graph.nodes.iter().position(|node| node.id == id) {
        return index;
    }
    let size = Size::new((text_size(id).width + 20.0).max(54.0), 36.0);
    graph.nodes.push(Node::new(id, size));
    graph.nodes.len() - 1
}

fn read_node(graph: &mut Graph, rest: &str) {
    let mut words = rest.split(' ');
    let index = node_index(graph, words.next().unwrap_or(""));
    let node = &mut graph.nodes[index];
    for word in words {
        match word {
            "ellipse" => node.outline = Outline::Ellipse,
            "diamond" => {
                let (x, y) = (node.size.width / 2.0, node.size.height / 2.0);
                let corners = [(0.0, -y), (x, 0.0), (0.0, y), (-x, 0.0)];
                node.outline = Outline::Polygon(corners.map(|(x, y)| Point::new(x, y)).to_vec());
            }
            "out" => node.edge_order = EdgeOrder::Outgoing,
            "in" => node.edge_order = EdgeOrder::Incoming,
            _ => match word
                .strip_prefix("port:")
                .and_then(|port| port.split_once('='))
            {
                Some((id, position)) => node.ports.push(Port {
                    id: id.into(),
                    position: read_port(position),
                }),
                None => {
                    let (width, height) = pair(word, 'x');
                    node.size = Size::new(width, height);
                }
            },
        }
    }
}

fn read_side(text: &str) -> Side {
    match text {
        "north" => Side::North,
        "east" => Side::East,
        "south" => Side::South,
        "west" => Side::West,
        _ => panic!("unknown side: {text}"),
    }
}

fn read_port(text: &str) -> PortPosition {
    let Some((kind, at)) = text.strip_suffix(')').and_then(|text| text.split_once('(')) else {
        return PortPosition::Side(read_side(text));
    };
    let (x, y) = pair(at, ',');
    match kind {
        "aim" => PortPosition::Aim(Point::new(x, y)),
        side => PortPosition::Exact {
            at: Point::new(x, y),
            side: read_side(side),
        },
    }
}

fn read_cluster(graph: &mut Graph, rest: &str) {
    let (head, members) = rest.split_once(':').unwrap_or((rest, ""));
    let mut words = head.split_whitespace();
    let mut cluster = Cluster::new(words.next().unwrap_or(""));
    for word in words {
        match word.split_once('=') {
            Some(("in", parent)) => cluster.parent = Some(parent.into()),
            Some(("margin", margin)) => cluster.margin = number(margin),
            Some(("label", text)) => {
                cluster.label = Some(ClusterLabel {
                    size: text_size(text),
                    side: LabelSide::Top,
                    align: LabelAlign::Centre,
                });
            }
            Some(("bottom", text)) => {
                cluster.label = Some(ClusterLabel {
                    size: text_size(text),
                    side: LabelSide::Bottom,
                    align: LabelAlign::Left,
                });
            }
            _ => panic!("unknown word: {word}"),
        }
    }
    for member in members.split_whitespace() {
        let index = node_index(graph, member);
        graph.nodes[index].cluster = Some(cluster.id.clone());
    }
    graph.clusters.push(cluster);
}

fn read_edge(graph: &mut Graph, rest: &str) {
    let mut words = rest.split(' ');
    let mut end = || {
        let word = words.next().unwrap_or("");
        let (node, port) = word
            .split_once(':')
            .map_or((word, None), |(node, port)| (node, Some(port.to_owned())));
        node_index(graph, node);
        (node.to_owned(), port)
    };
    let ((tail, tail_port), (head, head_port)) = (end(), end());
    let id = format!("{}:{tail}-{head}", graph.edges.len());
    let mut edge = Edge {
        tail_port,
        head_port,
        ..Edge::new(id, tail, head)
    };
    for word in words {
        match word.split_once('=') {
            Some(("label", text)) => edge.label = Some(text_size(text)),
            Some(("tail", text)) => edge.tail_label = Some(text_size(text)),
            Some(("head", text)) => edge.head_label = Some(text_size(text)),
            Some(("min", value)) => edge.min_length = number(value) as u32,
            Some(("weight", value)) => edge.weight = number(value) as u32,
            Some(("ltail", id)) => edge.tail_cluster = Some(id.into()),
            Some(("lhead", id)) => edge.head_cluster = Some(id.into()),
            _ if word == "free" => edge.ranking = Ranking::Free,
            _ => panic!("unknown word: {word}"),
        }
    }
    graph.edges.push(edge);
}

fn read_rank(graph: &mut Graph, rest: &str) {
    let mut words = rest.split(' ');
    let kind = match words.next() {
        Some("same") => RankKind::Same,
        Some("min") => RankKind::Min,
        Some("max") => RankKind::Max,
        Some("source") => RankKind::Source,
        Some("sink") => RankKind::Sink,
        other => panic!("unknown rank: {other:?}"),
    };
    let nodes: Vec<String> = words.map(str::to_owned).collect();
    nodes.iter().for_each(|id| {
        node_index(graph, id);
    });
    graph.rank_groups.push(RankGroup { kind, nodes });
}
