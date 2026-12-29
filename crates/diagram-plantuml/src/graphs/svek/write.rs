//! Writes a plan as the graph that PlantUML sends to dot, statement by statement in its order.
//! Follows PlantUML MIT DotStringFactory, Cluster and ClusterDotString. Copyright 2009-2024 Arnaud Roques.
use super::{
    graph::{Attribute, Graph, Statement, Tip},
    markup::{self, write_inches},
    plan::{Cluster, Flow, Gap, Node, Plan, Position, Splines, Target, TitleSide},
};
use std::collections::BTreeMap;

pub(crate) fn write_graph(plan: &Plan) -> Graph {
    let writer = Writer::new(plan);
    let sides = |length_is_one: bool| {
        plan.ordered_lines()
            .into_iter()
            .filter(move |line| (line.length == 1) == length_is_one)
            .map(|line| writer.write_line(line))
    };
    let settings = writer.write_settings();
    let (first, rest) = (writer.write_starts(None), writer.write_inside(None));
    Graph {
        statements: settings
            .into_iter()
            .chain(first)
            .chain(sides(true))
            .chain(rest)
            .chain(sides(false))
            .collect(),
    }
}

/// The name of a node in the graph.
pub(crate) fn name_node(node: &Node) -> String {
    format!("sh{:04}", node.number)
}

/// The name of a group in the graph, without the helpers around and inside it.
pub(crate) fn name_cluster(cluster: &Cluster) -> String {
    format!("cluster{}", cluster.number)
}

const POINT: [(&str, &str); 3] = [("shape", "point"), ("width", ".01"), ("label", "")];

fn write_point(name: String) -> Statement {
    Statement::Node {
        name,
        attributes: POINT
            .into_iter()
            .map(|(name, value)| Attribute::new(name, value))
            .collect(),
    }
}

/// Opens subgraphs around `inside`; the last name is the innermost.
fn wrap(names: Vec<String>, inside: Vec<Statement>) -> Vec<Statement> {
    names.into_iter().rev().fold(inside, |statements, name| {
        let label = Statement::set("label", "");
        vec![Statement::Subgraph {
            name: Some(name),
            statements: [label].into_iter().chain(statements).collect(),
        }]
    })
}

struct Writer<'p> {
    plan: &'p Plan,
    /// The nodes of each group in their order; the diagram's own under `None`.
    nodes: BTreeMap<Option<usize>, Vec<usize>>,
    children: BTreeMap<Option<usize>, Vec<usize>>,
}

impl<'p> Writer<'p> {
    fn new(plan: &'p Plan) -> Self {
        let mut nodes: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (index, node) in plan.nodes.iter().enumerate() {
            nodes.entry(node.place.cluster).or_default().push(index);
        }
        let mut children: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (index, cluster) in plan.clusters.iter().enumerate() {
            children
                .entry(cluster.place.cluster)
                .or_default()
                .push(index);
        }
        Self {
            plan,
            nodes,
            children,
        }
    }

    fn write_settings(&self) -> Vec<Statement> {
        let settings = &self.plan.settings;
        let mut statements = Vec::new();
        if let Some(gap) = resolve_gap(settings.between_nodes, self.plan.widest_level_line()) {
            statements.push(Statement::set("nodesep", write_inches(gap)));
        }
        if let Some(gap) = resolve_gap(settings.between_ranks, self.plan.highest_steep_line()) {
            statements.push(Statement::set("ranksep", write_inches(gap)));
        }
        for (name, value) in &settings.extras {
            statements.push(Statement::set(name, value.clone()));
        }
        statements.push(Statement::set("remincross", "true"));
        statements.push(Statement::set("searchsize", "500"));
        match settings.splines {
            Splines::Curved => {}
            Splines::Polyline => statements.push(Statement::set("splines", "polyline")),
            Splines::Orthogonal => {
                statements.push(Statement::set("splines", "ortho"));
                statements.push(Statement::set("forcelabels", "true"));
            }
        }
        if settings.flow == Flow::Right {
            statements.push(Statement::set("rankdir", "LR"));
        }
        if settings.has_swimlanes && !self.plan.clusters.is_empty() {
            statements.push(self.write_lane_ends("min"));
            statements.push(self.write_lane_ends("max"));
        }
        statements
    }

    fn write_lane_ends(&self, rank: &str) -> Statement {
        let points = self.plan.clusters.iter();
        let points = points.map(|cluster| write_point(format!("{rank}Point{}", cluster.number)));
        let rank = Statement::set("rank", rank);
        Statement::Subgraph {
            name: None,
            statements: [rank].into_iter().chain(points).collect(),
        }
    }

    fn nodes_in(&self, cluster: Option<usize>) -> &[usize] {
        self.nodes.get(&cluster).map_or(&[], Vec::as_slice)
    }

    fn children_of(&self, cluster: Option<usize>) -> &[usize] {
        self.children.get(&cluster).map_or(&[], Vec::as_slice)
    }

    /// Nodes that inverted lines start at, the last line's first; a node comes once for every line.
    fn find_starts(&self, cluster: Option<usize>) -> Vec<usize> {
        let inverted = self.plan.lines.iter().filter(|line| line.is_inverted);
        let starts = inverted.filter_map(|line| match line.tail.target {
            Target::Node(node) => Some(node),
            Target::Cluster(_) => None,
        });
        let own = starts.filter(|node| {
            let node = &self.plan.nodes[*node];
            node.place.cluster == cluster && node.position == Position::Inside
        });
        let mut starts: Vec<_> = own.collect();
        starts.reverse();
        starts
    }

    fn write_starts(&self, cluster: Option<usize>) -> Vec<Statement> {
        let starts = self.find_starts(cluster);
        starts.iter().map(|node| self.write_node(*node)).collect()
    }

    fn write_node(&self, node: usize) -> Statement {
        markup::write_node(&self.plan.nodes[node])
    }

    /// Nodes inside a group that are not written at its start.
    fn find_others(&self, cluster: Option<usize>) -> Vec<usize> {
        let starts = self.find_starts(cluster);
        let nodes = self.nodes_in(cluster).iter().copied();
        nodes
            .filter(|node| self.plan.nodes[*node].position == Position::Inside)
            .filter(|node| !starts.contains(node))
            .collect()
    }

    fn write_inside(&self, cluster: Option<usize>) -> Vec<Statement> {
        let others = self.find_others(cluster);
        let is_free = |node: &&usize| self.plan.nodes[**node].place.together.is_none();
        let mut statements: Vec<_> = others
            .iter()
            .filter(is_free)
            .map(|node| self.write_node(*node))
            .collect();
        let mut count = 0;
        for together in self.find_togethers(cluster, &others) {
            if self.plan.togethers[together].parent.is_none() {
                statements.push(self.write_together(together, (cluster, &others), &mut count));
            }
        }
        let children = self.children_of(cluster).iter();
        let free = children.filter(|child| self.plan.clusters[**child].place.together.is_none());
        statements.extend(free.flat_map(|child| self.write_cluster(*child)));
        statements
    }

    /// Those of the group's members, each with the ones around it, in the order they are met.
    fn find_togethers(&self, cluster: Option<usize>, nodes: &[usize]) -> Vec<usize> {
        let of_nodes = nodes
            .iter()
            .map(|node| self.plan.nodes[*node].place.together);
        let children = self.children_of(cluster).iter();
        let of_children = children.map(|child| self.plan.clusters[*child].place.together);
        let mut found = Vec::new();
        for start in of_nodes.chain(of_children) {
            let mut next = start;
            while let Some(together) = next {
                if !found.contains(&together) {
                    found.push(together);
                }
                next = self.plan.togethers[together].parent;
            }
        }
        found
    }

    /// The nesting of `together` blocks is bounded by the depth of the diagram.
    fn write_together(
        &self,
        together: usize,
        (cluster, nodes): (Option<usize>, &[usize]),
        count: &mut usize,
    ) -> Statement {
        let number = cluster.map_or(2, |cluster| self.plan.clusters[cluster].number);
        let name = format!("cluster{number}t{count}");
        let own = |place: super::plan::Place| place.together == Some(together);
        let mut statements: Vec<_> = nodes
            .iter()
            .filter(|node| own(self.plan.nodes[**node].place))
            .map(|node| self.write_node(*node))
            .collect();
        let children = self.children_of(cluster).iter();
        let held = children.filter(|child| own(self.plan.clusters[**child].place));
        statements.extend(held.flat_map(|child| self.write_cluster(*child)));
        for inner in self.find_togethers(cluster, nodes) {
            if self.plan.togethers[inner].parent == Some(together) {
                statements.push(self.write_together(inner, (cluster, nodes), count));
            }
        }
        *count += 1;
        Statement::Subgraph {
            name: Some(name),
            statements,
        }
    }

    fn is_linked(&self, cluster: usize) -> bool {
        let target = Target::Cluster(cluster);
        let mut lines = self.plan.lines.iter();
        lines.any(|line| line.tail.target == target || line.head.target == target)
    }

    fn write_cluster(&self, index: usize) -> Vec<Statement> {
        let cluster = &self.plan.clusters[index];
        if cluster.is_packed {
            return self.write_members(index);
        }
        let name = name_cluster(cluster);
        let is_bordered = self.has_border_nodes(index);
        let has_lanes = self.plan.settings.has_swimlanes;
        let is_linked = self.is_linked(index);
        let around = [
            is_linked.then(|| format!("{name}a")),
            (!is_bordered && !has_lanes).then(|| format!("{name}p0")),
        ];
        let within = [
            is_linked.then(|| format!("{name}i")),
            (!is_bordered && (!has_lanes || cluster.is_node_symbol)).then(|| format!("{name}p1")),
        ];
        let mut core = Vec::new();
        core.extend(is_linked.then(|| write_point(cluster.centre.clone())));
        core.extend(wrap(
            within.into_iter().flatten().collect(),
            self.write_core(index),
        ));
        let frame = Statement::Subgraph {
            name: Some(name),
            statements: self.write_frame(index, core),
        };
        wrap(around.into_iter().flatten().collect(), vec![frame])
    }

    /// The border and title of a group around its core.
    fn write_frame(&self, index: usize, core: Vec<Statement>) -> Vec<Statement> {
        let cluster = &self.plan.clusters[index];
        let mut statements = vec![
            Statement::set("style", "solid"),
            Statement::set("color", markup::name_color(cluster.number)),
        ];
        if markup::has_title(cluster) {
            let side = match self.plan.settings.title_side {
                TitleSide::Left => "l",
                TitleSide::Centre => "c",
                TitleSide::Right => "r",
            };
            statements.push(Statement::set("labeljust", side));
        }
        let title = Statement::Attribute(markup::write_title(cluster));
        if !self.has_border_nodes(index) {
            statements.push(title);
            statements.extend(core);
            return statements;
        }
        statements.extend(self.write_border(index, Position::Input));
        statements.extend(self.write_border(index, Position::Output));
        let label = if self.has_component_ports(index) {
            Statement::set("label", "")
        } else {
            title
        };
        statements.push(Statement::Subgraph {
            name: Some(format!("{}ee", name_cluster(cluster))),
            statements: [label].into_iter().chain(core).collect(),
        });
        statements
    }

    fn write_core(&self, index: usize) -> Vec<Statement> {
        let mut statements = Vec::new();
        if self.plan.settings.has_swimlanes {
            statements.extend(self.write_lane(&self.plan.clusters[index]));
        }
        statements.extend(self.write_members(index));
        statements
    }

    fn write_lane(&self, cluster: &Cluster) -> Vec<Statement> {
        let number = cluster.number;
        let tie = |tail: String, head: String| Statement::Edge {
            tips: vec![Tip::at(tail), Tip::at(head)],
            attributes: vec![Attribute::new("weight", "999")],
        };
        let (source, sink) = (format!("sourceIn{number}"), format!("sinkIn{number}"));
        vec![
            Statement::Subgraph {
                name: None,
                statements: vec![
                    Statement::set("rank", "source"),
                    write_point(source.clone()),
                    tie(format!("minPoint{number}"), source),
                ],
            },
            Statement::Subgraph {
                name: None,
                statements: vec![Statement::set("rank", "sink"), write_point(sink.clone())],
            },
            tie(sink, format!("maxPoint{number}")),
        ]
    }

    fn write_members(&self, index: usize) -> Vec<Statement> {
        let mut statements = self.write_starts(Some(index));
        statements.extend(self.write_inside(Some(index)));
        let cluster = &self.plan.clusters[index];
        if cluster.is_packed || !self.has_border_nodes(index) {
            return statements;
        }
        if self.has_component_ports(index) {
            statements.push(Statement::Node {
                name: cluster.centre.clone(),
                attributes: vec![
                    Attribute::new("shape", "rect"),
                    Attribute::new("width", ".01"),
                    Attribute::new("height", ".01"),
                    markup::write_title(cluster),
                ],
            });
        } else if self.find_others(Some(index)).is_empty() {
            statements.push(write_point(cluster.centre.clone()));
        }
        statements
    }

    fn has_border_nodes(&self, cluster: usize) -> bool {
        let mut nodes = self.nodes_in(Some(cluster)).iter();
        nodes.any(|node| self.plan.nodes[*node].position != Position::Inside)
    }

    fn has_component_ports(&self, cluster: usize) -> bool {
        let mut nodes = self.nodes_in(Some(cluster)).iter();
        nodes.any(|node| self.plan.nodes[*node].is_component_port)
    }

    /// The nodes on one border of a group, all in one rank.
    fn write_border(&self, cluster: usize, position: Position) -> Vec<Statement> {
        let nodes: Vec<_> = self
            .nodes_in(Some(cluster))
            .iter()
            .copied()
            .filter(|node| self.plan.nodes[*node].position == position)
            .collect();
        let names = || nodes.iter().map(|node| name_node(&self.plan.nodes[*node]));
        let Some(last) = names().next_back() else {
            return Vec::new();
        };
        let rank = Statement::set(
            "rank",
            match position {
                Position::Output => "sink",
                _ => "source",
            },
        );
        let row = Statement::Subgraph {
            name: None,
            statements: [rank]
                .into_iter()
                .chain(names().map(Statement::mention))
                .collect(),
        };
        let mut statements = vec![row];
        statements.extend(nodes.iter().map(|node| self.write_node(*node)));
        if self.has_component_ports(cluster) {
            statements.push(write_chain(names().collect()));
            statements.push(Statement::Edge {
                tips: vec![
                    Tip::at(last),
                    Tip::at(self.plan.clusters[cluster].centre.clone()),
                ],
                attributes: Vec::new(),
            });
        }
        statements
    }

    fn write_line(&self, line: &super::plan::Line) -> Statement {
        let tip = |end: &super::plan::End| match end.target {
            Target::Node(node) => markup::write_tip(&self.plan.nodes[node], end.row.as_deref()),
            Target::Cluster(cluster) => Tip::at(self.plan.clusters[cluster].centre.clone()),
        };
        Statement::Edge {
            tips: vec![tip(&line.tail), tip(&line.head)],
            attributes: markup::describe_line(line, self.plan.settings.splines),
        }
    }
}

/// Keeps ports beside each other; a single one is only mentioned again.
fn write_chain(names: Vec<String>) -> Statement {
    let attributes = vec![Attribute::new("arrowhead", "none")];
    match <[String; 1]>::try_from(names) {
        Ok([name]) => Statement::Node { name, attributes },
        Err(names) => Statement::Edge {
            tips: names.into_iter().map(Tip::at).collect(),
            attributes,
        },
    }
}

fn resolve_gap(gap: Gap, needed: f64) -> Option<f64> {
    match gap {
        Gap::AtLeast(least) => Some(needed.max(least)),
        Gap::Exactly(exact) => Some(exact),
        Gap::Unset => None,
    }
}
