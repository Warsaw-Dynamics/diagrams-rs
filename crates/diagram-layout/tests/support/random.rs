//! Pseudo-random graphs that depend on their seed only.

use diagram_layout::*;

pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x1234_5678_9abc_def1)
    }

    /// A number below `bound`.
    pub fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % bound.max(1) as u64) as usize
    }

    fn one_in(&mut self, count: usize) -> bool {
        self.below(count) == 0
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    fn size(&mut self) -> Size {
        Size::new(20.0 + self.below(100) as f64, 14.0 + self.below(60) as f64)
    }
}

const SIDES: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];
const DIRECTIONS: [Direction; 4] = [
    Direction::TopToBottom,
    Direction::BottomToTop,
    Direction::LeftToRight,
    Direction::RightToLeft,
];

/// A graph that uses every feature now and then.
pub fn make_graph(seed: u64, edge_style: EdgeStyle) -> Graph {
    let mut random = Random::new(seed);
    let cluster_count = random.below(5);
    let node_count = 1 + random.below(24);
    let clusters: Vec<Cluster> = (0..cluster_count)
        .map(|index| make_cluster(&mut random, index))
        .collect();
    let nodes: Vec<Node> = (0..node_count)
        .map(|index| make_node(&mut random, index, cluster_count))
        .collect();
    let edge_count = random.below(2 * node_count);
    let edges = (0..edge_count)
        .map(|index| make_edge(&mut random, index, &nodes))
        .collect();
    let group_count = random.below(3);
    let kinds = [
        RankKind::Same,
        RankKind::Same,
        RankKind::Min,
        RankKind::Max,
        RankKind::Source,
        RankKind::Sink,
    ];
    let rank_groups = (0..group_count)
        .map(|_| RankGroup {
            kind: random.pick(&kinds),
            nodes: (0..1 + random.below(3))
                .map(|_| format!("n{}", random.below(node_count)))
                .collect(),
        })
        .collect();
    let settings = Settings {
        direction: random.pick(&DIRECTIONS),
        cluster_ranking: random.pick(&[ClusterRanking::Shared, ClusterRanking::Apart]),
        edge_style,
        ..Settings::default()
    };
    Graph {
        settings,
        nodes,
        clusters,
        edges,
        rank_groups,
    }
}

fn make_cluster(random: &mut Random, index: usize) -> Cluster {
    let has_parent = index > 0 && random.one_in(2);
    let label = ClusterLabel {
        size: Size::new(random.below(160) as f64, 15.0),
        side: random.pick(&[LabelSide::Top, LabelSide::Bottom]),
        align: random.pick(&[LabelAlign::Left, LabelAlign::Centre, LabelAlign::Right]),
    };
    Cluster {
        parent: has_parent.then(|| format!("c{}", random.below(index))),
        margin: random.below(12) as f64,
        label: random.one_in(2).then_some(label),
        ..Cluster::new(format!("c{index}"))
    }
}

fn make_node(random: &mut Random, index: usize, cluster_count: usize) -> Node {
    let size = random.size();
    let (x, y) = (size.width / 2.0, size.height / 2.0);
    let diamond = [(0.0, -y), (x, 0.0), (0.0, y), (-x, 0.0)]
        .map(|(x, y)| Point::new(x, y))
        .to_vec();
    let outline = match random.below(4) {
        0 => Outline::Ellipse,
        1 => Outline::Polygon(diamond),
        _ => Outline::Rectangle,
    };
    let side = random.pick(&SIDES);
    let at = match side {
        Side::North => Point::new(0.0, -y),
        Side::East => Point::new(x, 0.0),
        Side::South => Point::new(0.0, y),
        Side::West => Point::new(-x, 0.0),
    };
    let aim = Point::new(x * 0.5, 0.0);
    let loose = if random.one_in(2) {
        PortPosition::Aim(aim)
    } else {
        PortPosition::Level(aim)
    };
    Node {
        outline,
        ports: vec![
            Port {
                id: "exact".into(),
                position: PortPosition::Exact { at, side },
            },
            Port {
                id: "aim".into(),
                position: loose,
            },
        ],
        cluster: (cluster_count > 0 && random.one_in(2))
            .then(|| format!("c{}", random.below(cluster_count))),
        edge_order: random.pick(&[
            EdgeOrder::Free,
            EdgeOrder::Free,
            EdgeOrder::Outgoing,
            EdgeOrder::Incoming,
        ]),
        ..Node::new(format!("n{index}"), size)
    }
}

fn make_edge(random: &mut Random, index: usize, nodes: &[Node]) -> Edge {
    let port = |random: &mut Random| {
        random
            .one_in(5)
            .then(|| random.pick(&["exact", "aim"]).to_owned())
    };
    let (tail_port, head_port) = (port(random), port(random));
    let label = |random: &mut Random| {
        random
            .one_in(5)
            .then(|| Size::new(10.0 + random.below(60) as f64, 15.0))
    };
    let (tail, head) = (
        &nodes[random.below(nodes.len())],
        &nodes[random.below(nodes.len())],
    );
    Edge {
        tail_port,
        head_port,
        min_length: random.pick(&[1, 1, 1, 1, 0, 2, 3]),
        weight: random.pick(&[1, 1, 1, 0, 5]),
        ranking: if random.one_in(8) {
            Ranking::Free
        } else {
            Ranking::Constrained
        },
        label: label(random),
        tail_label: label(random),
        head_label: label(random),
        tail_cluster: tail.cluster.clone().filter(|_| random.one_in(6)),
        head_cluster: head.cluster.clone().filter(|_| random.one_in(6)),
        ..Edge::new(format!("e{index}"), tail.id.clone(), head.id.clone())
    }
}

/// A large graph without extras, for timing: most edges are short.
pub fn make_large_graph(node_count: usize, edge_count: usize) -> Graph {
    let mut random = Random::new(1);
    let nodes = (0..node_count)
        .map(|index| Node::new(format!("n{index}"), random.size()))
        .collect();
    let edges = (0..edge_count)
        .map(|index| {
            let head = 1 + random.below(node_count - 1);
            let tail = if index < node_count - 1 {
                (index + 1) / 3
            } else {
                head.saturating_sub(1 + random.below(60))
            };
            let head = if index < node_count - 1 {
                index + 1
            } else {
                head
            };
            Edge::new(format!("e{index}"), format!("n{tail}"), format!("n{head}"))
        })
        .collect();
    Graph {
        nodes,
        edges,
        ..Graph::default()
    }
}

/// A graph whose edges join any two nodes, which is as bad as it gets for long edges.
pub fn make_tangle(node_count: usize, edge_count: usize) -> Graph {
    let mut random = Random::new(2);
    let nodes = (0..node_count)
        .map(|index| Node::new(format!("n{index}"), random.size()))
        .collect();
    let edges = (0..edge_count)
        .map(|index| {
            let (tail, head) = (random.below(node_count), random.below(node_count));
            Edge::new(format!("e{index}"), format!("n{tail}"), format!("n{head}"))
        })
        .collect();
    Graph {
        nodes,
        edges,
        ..Graph::default()
    }
}

/// The large graph with 20 nodes to a cluster and 5 clusters to an outer one.
pub fn make_clustered(node_count: usize, edge_count: usize) -> Graph {
    let graph = make_large_graph(node_count, edge_count);
    let inner = node_count.div_ceil(20);
    let outer = (0..inner.div_ceil(5)).map(|index| Cluster::new(format!("outer{index}")));
    let clusters = outer.chain((0..inner).map(|index| Cluster {
        parent: Some(format!("outer{}", index / 5)),
        ..Cluster::new(format!("inner{index}"))
    }));
    let assign = |(index, node): (usize, Node)| Node {
        cluster: Some(format!("inner{}", index / 20)),
        ..node
    };
    Graph {
        clusters: clusters.collect(),
        nodes: graph.nodes.into_iter().enumerate().map(assign).collect(),
        ..graph
    }
}
