//! Turns a placement into the drawing's axes and gives everything its id back.

use crate::axes::Axes;
use crate::curves::{find_end, reverse};
use crate::drawing::{ClusterLayout, EdgeLayout, Layout, NodeLayout, Route};
use crate::geometry::{Point, Rect, Size};
use crate::graph::{Cluster, Edge, Graph};
use crate::solve::{PlacedEdge, Placement, curves_of};

pub(crate) fn present(graph: &Graph, placement: Placement) -> Layout {
    let axes = Axes(graph.settings.direction);
    let turned = placement.mapped(|point| axes.outward(point));
    let bounds = enclose(graph, &turned);
    let placement = turned.moved(Point::new(-bounds.x, -bounds.y));
    let nodes = graph.nodes.iter().zip(&placement.centres);
    let clusters = placement
        .frames
        .iter()
        .copied()
        .zip(placement.titles.iter().copied());
    let clusters = graph.clusters.iter().zip(clusters);
    Layout {
        bounds: Rect {
            x: 0.0,
            y: 0.0,
            ..bounds
        },
        nodes: nodes
            .map(|(node, &centre)| NodeLayout {
                id: node.id.clone(),
                centre,
            })
            .collect(),
        clusters: clusters
            .map(|(cluster, boxes)| present_cluster(cluster, boxes))
            .collect(),
        edges: graph
            .edges
            .iter()
            .zip(placement.edges)
            .map(|(edge, placed)| present_edge(edge, placed))
            .collect(),
    }
}

fn present_cluster(cluster: &Cluster, (frame, title): (Rect, Rect)) -> ClusterLayout {
    ClusterLayout {
        id: cluster.id.clone(),
        frame,
        label: cluster.label.map(|_| title.centre()),
    }
}

fn present_edge(edge: &Edge, placed: PlacedEdge) -> EdgeLayout {
    let curves = curves_of(&placed.path);
    EdgeLayout {
        id: edge.id.clone(),
        route: Route {
            head: find_end(&curves),
            tail: find_end(&reverse(curves)),
            path: placed.path,
        },
        label: placed.label,
        tail_label: placed.tail_label,
        head_label: placed.head_label,
    }
}

fn enclose(graph: &Graph, placement: &Placement) -> Rect {
    let boxed = |at: Option<Point>, size: Option<Size>| {
        let half = size.map(|size| Point::new(size.width / 2.0, size.height / 2.0))?;
        Some(Rect::around(at?, half))
    };
    let nodes = graph.nodes.iter().zip(&placement.centres);
    let nodes = nodes.filter_map(|(node, &centre)| boxed(Some(centre), Some(node.size)));
    let labels = graph
        .edges
        .iter()
        .zip(&placement.edges)
        .flat_map(move |(edge, placed)| {
            [
                boxed(placed.label, edge.label),
                boxed(placed.tail_label, edge.tail_label),
                boxed(placed.head_label, edge.head_label),
            ]
        });
    let routes = placement
        .edges
        .iter()
        .flat_map(|edge| curves_of(&edge.path))
        .map(|curve| curve.bounds());
    let all = nodes
        .chain(placement.frames.iter().copied())
        .chain(labels.flatten())
        .chain(routes);
    all.reduce(Rect::union).unwrap_or_default()
}
