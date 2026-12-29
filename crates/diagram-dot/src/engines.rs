//! Lays graphs out: with dot, or for the engines that are missing here as well as this project's own layout can.

use super::context::Context;
use crate::RenderError;
use diagram_layout::{
    Cluster, ClusterLabel, Edge, LabelAlign, LabelSide, LayoutError, Node, Path, Size,
};
use graphviz_layout::{Boxf, Graph, Picture, PlacedLine, Placement, Pointf, Sketch, SketchNode};

const INCH: f64 = 72.;

pub(super) fn draw(graph: Graph, context: &Context) -> Result<Picture, RenderError> {
    let Some(engine) = graph.other_engine().map(str::to_owned) else {
        return graph.draw().map_err(|error| context.convert(error));
    };
    let reader = PlaceReader::new(&graph, &engine);
    let arrange = |sketch: &Sketch| {
        if let Some(centers) = reader.read(sketch) {
            context.notes.add(format!(
                "the layout {engine:?} is missing here: the edges between the given places are straight lines"
            ));
            return Ok(pin(sketch, centers));
        }
        context.notes.add(format!(
            "the layout {engine:?} is missing here: the graph is drawn in layers"
        ));
        arrange_in_layers(sketch, context).map_err(Failure::Own)
    };
    graph.draw_placed(arrange).map_err(|failure| match failure {
        Failure::Own(error) => error,
        Failure::Crate(error) => context.convert(error),
    })
}

enum Failure {
    Own(RenderError),
    Crate(graphviz_layout::GvError),
}

impl From<graphviz_layout::GvError> for Failure {
    fn from(error: graphviz_layout::GvError) -> Self {
        Self::Crate(error)
    }
}

/// Reads the places that the source gives to nodes.
struct PlaceReader {
    /// Whether places stay without a mark.
    keeps_all: bool,
    is_laid_out: bool,
    scale: Option<f64>,
}

impl PlaceReader {
    fn new(graph: &Graph, engine: &str) -> Self {
        let read = |name| graph.attribute(graph.root(), name);
        let scale = read("inputscale").and_then(|text| text.trim().parse().ok());
        Self {
            keeps_all: matches!(engine, "neato" | "fdp" | "nop" | "nop1" | "nop2"),
            is_laid_out: read("bb").is_some_and(|bb| !bb.is_empty()),
            scale: scale.filter(|&scale| scale > 0.),
        }
    }

    /// The places of all nodes, when each has one that is meant to stay.
    fn read(&self, sketch: &Sketch) -> Option<Vec<Pointf>> {
        /// In inches; larger numbers are points.
        const LARGEST: f64 = 100.;
        let places = sketch.nodes.iter().map(|node| self.read_place(node));
        let places: Vec<(f64, f64)> = places.collect::<Option<_>>()?;
        let is_far = places.iter().any(|(x, y)| x.abs().max(y.abs()) > LARGEST);
        let unit = match self.scale {
            Some(scale) => INCH / scale,
            None if self.is_laid_out || is_far => 1.,
            None => INCH,
        };
        let places = places
            .into_iter()
            .map(|(x, y)| Pointf::new(x * unit, y * unit));
        Some(places.collect()).filter(|places: &Vec<_>| !places.is_empty())
    }

    fn read_place(&self, node: &SketchNode) -> Option<(f64, f64)> {
        let text = node.place.as_deref()?;
        let is_kept = self.keeps_all || text.ends_with('!') || node.is_pinned;
        let mut numbers = text
            .trim_end_matches('!')
            .split(',')
            .map(|part| part.trim().parse());
        let (Some(Ok(x)), Some(Ok(y))) = (numbers.next(), numbers.next()) else {
            return None;
        };
        let is_near = |place: f64| place.abs() <= 1e6;
        (is_kept && is_near(x) && is_near(y)).then_some((x, y))
    }
}

/// Straight edges between given places, and frames around the nodes of each cluster.
fn pin(sketch: &Sketch, centers: Vec<Pointf>) -> Placement {
    const MARGIN: f64 = 8.;
    let mut frames: Vec<Option<Boxf>> = vec![None; sketch.clusters.len()];
    for (node, center) in sketch.nodes.iter().zip(&centers) {
        let (x, y) = (node.size.x / 2., node.size.y / 2.);
        let area = Boxf {
            ll: Pointf::new(center.x - x, center.y - y),
            ur: Pointf::new(center.x + x, center.y + y),
        };
        if let Some(cluster) = node.cluster {
            frames[cluster] = Some(join(frames[cluster], area));
        }
    }
    for index in (0..frames.len()).rev() {
        let label = sketch.clusters[index].label.unwrap_or_default();
        let Some(inner) = frames[index] else { continue };
        let frame = Boxf {
            ll: Pointf::new(inner.ll.x - MARGIN, inner.ll.y - MARGIN),
            ur: Pointf::new(inner.ur.x + MARGIN, inner.ur.y + MARGIN + label.y),
        };
        frames[index] = Some(frame);
        if let Some(parent) = sketch.clusters[index].parent {
            frames[parent] = Some(join(frames[parent], frame));
        }
    }
    Placement {
        centers,
        clusters: frames.into_iter().map(Option::unwrap_or_default).collect(),
        edges: vec![PlacedLine::default(); sketch.edges.len()],
    }
}

fn join(known: Option<Boxf>, area: Boxf) -> Boxf {
    let known = known.unwrap_or(area);
    Boxf {
        ll: Pointf::new(known.ll.x.min(area.ll.x), known.ll.y.min(area.ll.y)),
        ur: Pointf::new(known.ur.x.max(area.ur.x), known.ur.y.max(area.ur.y)),
    }
}

fn arrange_in_layers(sketch: &Sketch, context: &Context) -> Result<Placement, RenderError> {
    let is_cancelled = || context.control.is_cancelled();
    let layout = diagram_layout::layout(&describe(sketch), &is_cancelled);
    let layout = layout.map_err(|error| match error {
        LayoutError::Cancelled => context.convert(graphviz_layout::GvError::Cancelled),
        LayoutError::TooLarge { .. } => RenderError::InvalidSource(error.to_string()),
        error => RenderError::Backend(error.to_string()),
    })?;
    let clusters = layout.clusters.iter().map(|cluster| {
        let frame = cluster.frame;
        Boxf {
            ll: Pointf::new(frame.x, -frame.y - frame.height),
            ur: Pointf::new(frame.x + frame.width, -frame.y),
        }
    });
    let edges = layout.edges.iter().map(|edge| PlacedLine {
        points: control_points(&edge.route.path),
        label: edge.label.map(turn),
    });
    Ok(Placement {
        centers: layout.nodes.iter().map(|node| turn(node.centre)).collect(),
        clusters: clusters.collect(),
        edges: edges.collect(),
    })
}

/// From y downwards to y upwards.
fn turn(point: diagram_layout::Point) -> Pointf {
    Pointf::new(point.x, -point.y)
}

fn control_points(path: &Path) -> Vec<Pointf> {
    match path {
        Path::Curve(curves) => {
            let rest = |curve: &diagram_layout::Cubic| [curve.control_1, curve.control_2, curve.to];
            let start = curves.first().map(|curve| curve.from);
            let points = start.into_iter().chain(curves.iter().flat_map(rest));
            points.map(turn).collect()
        }
        Path::Polyline(corners) => {
            let start = corners.first().copied();
            let sides = corners
                .windows(2)
                .flat_map(|side| [side[0], side[1], side[1]]);
            start.into_iter().chain(sides).map(turn).collect()
        }
    }
}

fn describe(sketch: &Sketch) -> diagram_layout::Graph {
    let size = |size: Pointf| Size {
        width: size.x,
        height: size.y,
    };
    let nodes = sketch.nodes.iter().enumerate().map(|(index, node)| Node {
        cluster: node.cluster.map(|cluster| cluster.to_string()),
        ..Node::new(index.to_string(), size(node.size))
    });
    let edges = sketch.edges.iter().enumerate().map(|(index, edge)| Edge {
        label: edge.label.map(size),
        ..Edge::new(
            index.to_string(),
            edge.tail.to_string(),
            edge.head.to_string(),
        )
    });
    let clusters = sketch
        .clusters
        .iter()
        .enumerate()
        .map(|(index, cluster)| Cluster {
            parent: cluster.parent.map(|parent| parent.to_string()),
            label: cluster.label.map(|label| ClusterLabel {
                size: size(label),
                side: LabelSide::Top,
                align: LabelAlign::Centre,
            }),
            ..Cluster::new(index.to_string())
        });
    diagram_layout::Graph {
        nodes: nodes.collect(),
        edges: edges.collect(),
        clusters: clusters.collect(),
        ..diagram_layout::Graph::default()
    }
}
