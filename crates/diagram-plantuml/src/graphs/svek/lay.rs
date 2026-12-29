//! Has the layout crate place everything of a plan.
//! Follows PlantUML MIT DotStringFactory.solve, SvgResult and SvekUtils. Copyright 2009-2024 Arnaud Roques.
use super::{
    graph::{Attribute, Graph, Statement, Tip, Value},
    markup::name_color,
    plan::{Line, Node, Plan},
    solution::{Route, Solution},
    write::{name_cluster, name_node, write_graph},
};
use crate::{
    RenderError,
    budget::Budget,
    graphs::route::Course,
    scene::{Point, Rect},
};
use graphviz_layout::{
    self as graphviz, Boxf, DrawOp, Drawing, EdgeId, GraphId, GraphKind, GvError, GvResult, Layout,
    NodeId, PlacedLabel, Pointf,
};
use std::collections::HashMap;

/// Work units for each node and line of a graph.
const UNITS: usize = 16;

/// Lays a plan out within the limits of `budget`. The places are those that PlantUML reads from an answer of dot.
pub(crate) fn lay_out(plan: &Plan, budget: &mut Budget) -> Result<Solution, RenderError> {
    let graph = write_graph(plan);
    if budget.records_graphs() {
        budget.record_graph(graph.to_string());
    }
    budget.charge((plan.nodes.len() + plan.lines.len()).saturating_mul(UNITS))?;
    let control = budget.control.clone();
    let layout = place(&graph, move || control.checkpoint().is_err());
    budget.checkpoint()?;
    let (names, layout) = layout.map_err(|error| match error {
        GvError::Cancelled => RenderError::Cancelled(error.to_string()),
        _ => RenderError::Backend(format!("PlantUML graph layout: {error}")),
    })?;
    let sheet = Sheet::new(&names, &layout);
    sheet.read(plan).map_err(RenderError::Backend)
}

fn place(graph: &Graph, is_cancelled: impl Fn() -> bool + 'static) -> GvResult<(Names, Layout)> {
    let mut composer = Composer {
        graph: graphviz::Graph::new("unix", GraphKind::Directed)?,
        names: Names::default(),
    };
    composer.graph.set_cancel(is_cancelled);
    let root = composer.graph.root();
    composer.fill(root, &graph.statements, &[])?;
    Ok((composer.names, composer.graph.lay_out()?))
}

/// What the parts of a graph are called there: nodes by name, lines by their colours.
#[derive(Default)]
struct Names {
    nodes: HashMap<String, NodeId>,
    lines: HashMap<String, EdgeId>,
}

struct Composer {
    graph: graphviz::Graph,
    names: Names,
}

fn borrow(value: &Value) -> graphviz::Value<'_> {
    match value {
        Value::Text(text) => graphviz::Value::Text(text),
        Value::Html(markup) => graphviz::Value::Html(markup),
    }
}

impl Composer {
    /// The nesting is that of the groups, which is bounded. In DOT a group passes its attributes on to the groups inside
    /// it: `outer` has those of the groups around this one.
    fn fill(
        &mut self,
        group: GraphId,
        statements: &[Statement],
        outer: &[&Attribute],
    ) -> GvResult<()> {
        let mut own = outer.to_vec();
        for attribute in outer {
            self.graph
                .set(group, attribute.name, borrow(&attribute.value))?;
        }
        for statement in statements {
            match statement {
                Statement::Attribute(attribute) => {
                    self.graph
                        .set(group, attribute.name, borrow(&attribute.value))?;
                    // The diagram itself passes them on without help.
                    if group != self.graph.root() {
                        own.push(attribute);
                    }
                }
                Statement::Node { name, attributes } => self.add_node(group, name, attributes)?,
                Statement::Edge { tips, attributes } => self.add_lines(group, tips, attributes)?,
                Statement::Subgraph { name, statements } => {
                    let inner = self.graph.add_subgraph(group, name.as_deref())?;
                    self.fill(inner, statements, &own)?;
                }
            }
        }
        Ok(())
    }

    fn add_node(&mut self, group: GraphId, name: &str, attributes: &[Attribute]) -> GvResult<()> {
        let node = self.find_node(group, name)?;
        let mut attributes = attributes.iter();
        attributes.try_for_each(|attribute| {
            self.graph
                .set(node, attribute.name, borrow(&attribute.value))
        })
    }

    fn find_node(&mut self, group: GraphId, name: &str) -> GvResult<NodeId> {
        let node = self.graph.add_node(group, name)?;
        self.names.nodes.insert(name.to_owned(), node);
        Ok(node)
    }

    fn add_lines(
        &mut self,
        group: GraphId,
        tips: &[Tip],
        attributes: &[Attribute],
    ) -> GvResult<()> {
        let nodes = tips
            .iter()
            .map(|tip| self.find_node(group, &tip.node))
            .collect::<GvResult<Vec<_>>>()?;
        for (nodes, tips) in nodes.windows(2).zip(tips.windows(2)) {
            let line = self.graph.add_edge(group, nodes[0], nodes[1], None)?;
            for (name, tip) in [("tailport", &tips[0]), ("headport", &tips[1])] {
                if let Some(port) = &tip.port {
                    self.graph.set(line, name, port.as_str())?;
                }
            }
            for attribute in attributes {
                self.graph
                    .set(line, attribute.name, borrow(&attribute.value))?;
                if let ("color", Value::Text(color)) = (attribute.name, &attribute.value) {
                    self.names.lines.insert(color.clone(), line);
                }
            }
        }
        Ok(())
    }
}

/// A finished layout, read with the precision of the SVG that dot writes for PlantUML.
struct Sheet<'l> {
    names: &'l Names,
    nodes: HashMap<NodeId, &'l graphviz::PlacedNode>,
    lines: HashMap<EdgeId, &'l graphviz::PlacedEdge>,
    clusters: HashMap<&'l str, Boxf>,
    /// Dot counts upwards from the lower edge.
    height: f64,
}

/// Dot's margin above and below a drawing.
const MARGIN: f64 = 4.;

/// A number as SVG has it, with two decimals.
fn cut(number: f64) -> f64 {
    format!("{number:.2}").parse().unwrap_or(number)
}

impl<'l> Sheet<'l> {
    fn new(names: &'l Names, layout: &'l Layout) -> Self {
        Self {
            names,
            nodes: layout.nodes.iter().map(|node| (node.id, node)).collect(),
            lines: layout.edges.iter().map(|line| (line.id, line)).collect(),
            clusters: layout
                .clusters
                .iter()
                .map(|cluster| (cluster.name.as_str(), cluster.bounds))
                .collect(),
            height: (layout.bounds.ur.y - layout.bounds.ll.y + 2. * MARGIN).round(),
        }
    }

    fn read(&self, plan: &Plan) -> Result<Solution, String> {
        let clusters = plan.clusters.iter().map(|cluster| {
            let name = name_cluster(cluster);
            let bounds = self
                .clusters
                .get(name.as_str())
                .ok_or_else(|| format!("the layout has no group {name}"))?;
            Ok(self.frame(&[bounds.ll, bounds.ur]))
        });
        Ok(Solution {
            nodes: plan
                .nodes
                .iter()
                .map(|node| self.read_node(node))
                .collect::<Result<_, _>>()?,
            clusters: clusters.collect::<Result<_, String>>()?,
            lines: plan.lines.iter().map(|line| self.read_line(line)).collect(),
        })
    }

    fn read_point(&self, point: Pointf) -> Point {
        Point::new(cut(point.x), cut(-point.y) + self.height)
    }

    fn frame(&self, points: &[Pointf]) -> Rect {
        let spots = points
            .iter()
            .map(|point| Rect::new(self.read_point(*point), 0., 0.));
        spots.reduce(Rect::union).unwrap_or_default()
    }

    fn read_node(&self, node: &Node) -> Result<Point, String> {
        let name = name_node(node);
        let placed = self
            .names
            .nodes
            .get(&name)
            .and_then(|id| self.nodes.get(id));
        let corner = placed.and_then(|placed| self.find_corner(&placed.drawing));
        corner.ok_or_else(|| format!("the layout has no outline of the node {name}"))
    }

    /// The upper left corner of the first figure in a drawing.
    fn find_corner(&self, drawing: &Drawing) -> Option<Point> {
        drawing.ops.iter().find_map(|op| match op {
            DrawOp::Polygon(points, _) | DrawOp::Bezier(points, _) => {
                let frame = self.frame(points);
                Some(Point::new(frame.x, frame.y))
            }
            DrawOp::Ellipse { center, corner, .. } => {
                let middle = self.read_point(*center);
                Some(Point::new(
                    middle.x - cut(corner.x - center.x),
                    middle.y - cut(corner.y - center.y),
                ))
            }
            _ => None,
        })
    }

    /// Lines that are not seen have no route.
    fn read_line(&self, line: &Line) -> Option<Route> {
        if line.sight == super::plan::Sight::Hidden {
            return None;
        }
        let placed = self
            .lines
            .get(self.names.lines.get(&name_color(line.number))?)?;
        let points: Vec<_> = placed
            .pieces
            .first()?
            .points
            .iter()
            .map(|point| self.read_point(*point))
            .collect();
        let corner = |label: &Option<PlacedLabel>| {
            let label = label.as_ref().filter(|label| label.is_placed)?;
            self.find_corner(&label.drawing)
        };
        Some(Route {
            course: Course::through(&points)?,
            label: corner(&placed.label).or_else(|| corner(&placed.xlabel)),
            tail: corner(&placed.tail_label),
            head: corner(&placed.head_label),
        })
    }
}
