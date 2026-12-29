//! What every layout must satisfy. Each check describes the first violation it finds.

use diagram_layout::*;

const TOLERANCE: f64 = 0.6;

pub fn find_violation(graph: &Graph, layout: &Layout) -> Option<String> {
    let checks = [
        check_ids,
        check_nodes,
        check_clusters,
        check_ends,
        check_routes,
        check_labels,
        check_bounds,
    ];
    checks.iter().find_map(|check| check(graph, layout).err())
}

type Check = Result<(), String>;

fn require(holds: bool, violation: impl Fn() -> String) -> Check {
    if holds { Ok(()) } else { Err(violation()) }
}

pub fn node_box(graph: &Graph, layout: &Layout, index: usize) -> Rect {
    box_around(layout.nodes[index].centre, graph.nodes[index].size)
}

fn box_around(centre: Point, size: Size) -> Rect {
    Rect {
        x: centre.x - size.width / 2.0,
        y: centre.y - size.height / 2.0,
        width: size.width,
        height: size.height,
    }
}

/// Distances between two boxes along x and y; negative where they overlap.
fn gaps(a: &Rect, b: &Rect) -> (f64, f64) {
    let x = (b.x - a.x - a.width).max(a.x - b.x - b.width);
    let y = (b.y - a.y - a.height).max(a.y - b.y - b.height);
    (x, y)
}

fn contains(outer: &Rect, inner: &Rect, margin: f64) -> bool {
    let least = margin - TOLERANCE;
    inner.x - outer.x >= least
        && inner.y - outer.y >= least
        && outer.x + outer.width - inner.x - inner.width >= least
        && outer.y + outer.height - inner.y - inner.height >= least
}

fn check_ids(graph: &Graph, layout: &Layout) -> Check {
    let nodes = graph
        .nodes
        .iter()
        .map(|node| &node.id)
        .eq(layout.nodes.iter().map(|node| &node.id));
    let clusters = graph
        .clusters
        .iter()
        .map(|one| &one.id)
        .eq(layout.clusters.iter().map(|one| &one.id));
    let edges = graph
        .edges
        .iter()
        .map(|edge| &edge.id)
        .eq(layout.edges.iter().map(|edge| &edge.id));
    require(nodes && clusters && edges, || {
        "ids are not in the order of the input".into()
    })
}

fn is_horizontal(graph: &Graph) -> bool {
    matches!(
        graph.settings.direction,
        Direction::LeftToRight | Direction::RightToLeft
    )
}

fn check_nodes(graph: &Graph, layout: &Layout) -> Check {
    for a in 0..graph.nodes.len() {
        for b in 0..a {
            let (x, y) = gaps(&node_box(graph, layout, a), &node_box(graph, layout, b));
            let (across, along) = if is_horizontal(graph) { (y, x) } else { (x, y) };
            let settings = &graph.settings;
            let is_apart = across >= settings.node_separation - TOLERANCE
                || along >= settings.rank_separation - TOLERANCE;
            require(is_apart, || {
                format!(
                    "{} and {} are only {across} and {along} apart",
                    graph.nodes[a].id, graph.nodes[b].id
                )
            })?;
        }
    }
    Ok(())
}

/// Ids of the clusters around a node or cluster, the innermost first.
pub fn lineage<'a>(graph: &'a Graph, cluster: Option<&'a String>) -> Vec<&'a String> {
    let parent = |id: &&'a String| {
        graph
            .clusters
            .iter()
            .find(|cluster| cluster.id == **id)
            .and_then(|cluster| cluster.parent.as_ref())
    };
    std::iter::successors(cluster, parent).collect()
}

fn check_clusters(graph: &Graph, layout: &Layout) -> Check {
    for (cluster, placed) in graph.clusters.iter().zip(&layout.clusters) {
        for (index, node) in graph.nodes.iter().enumerate() {
            let area = node_box(graph, layout, index);
            let is_member = lineage(graph, node.cluster.as_ref()).contains(&&cluster.id);
            let (x, y) = gaps(&placed.frame, &area);
            let holds = if is_member {
                contains(&placed.frame, &area, cluster.margin)
            } else {
                x.max(y) > 0.0
            };
            require(holds, || {
                format!("{} and the frame of {} do not fit", node.id, cluster.id)
            })?;
        }
        for (other, other_placed) in graph.clusters.iter().zip(&layout.clusters) {
            if other.id == cluster.id || lineage(graph, Some(&cluster.id)).contains(&&other.id) {
                continue;
            }
            let is_inside = lineage(graph, Some(&other.id)).contains(&&cluster.id);
            let (x, y) = gaps(&placed.frame, &other_placed.frame);
            let holds = if is_inside {
                contains(&placed.frame, &other_placed.frame, cluster.margin)
            } else {
                x.max(y) > 0.0
            };
            require(holds, || {
                format!("the frames of {} and {} do not fit", cluster.id, other.id)
            })?;
        }
        if let Some(label) = cluster.label {
            let least = label.size.width;
            require(placed.frame.width >= least, || {
                format!("the label of {} does not fit", cluster.id)
            })?;
        }
    }
    Ok(())
}

/// Distance of a point from the outline of a node.
fn distance_to_outline(node: &Node, offset: Point) -> f64 {
    let (x, y) = (node.size.width / 2.0, node.size.height / 2.0);
    let corners = match &node.outline {
        Outline::Ellipse => return ((offset.x / x).hypot(offset.y / y) - 1.0).abs() * x.min(y),
        Outline::Rectangle => vec![
            Point::new(-x, -y),
            Point::new(x, -y),
            Point::new(x, y),
            Point::new(-x, y),
        ],
        Outline::Polygon(corners) => corners.clone(),
    };
    let next = corners.iter().cycle().skip(1);
    corners
        .iter()
        .zip(next)
        .map(|(a, b)| distance_to_side(offset, (*a, *b)))
        .fold(f64::INFINITY, f64::min)
}

fn distance_to_side(point: Point, (a, b): (Point, Point)) -> f64 {
    let (x, y) = (b.x - a.x, b.y - a.y);
    let share = ((point.x - a.x) * x + (point.y - a.y) * y) / (x * x + y * y).max(1e-9);
    let share = share.clamp(0.0, 1.0);
    (point.x - a.x - share * x).hypot(point.y - a.y - share * y)
}

fn check_ends(graph: &Graph, layout: &Layout) -> Check {
    for (edge, placed) in graph.edges.iter().zip(&layout.edges) {
        let points = sample(&placed.route.path);
        let ends = [
            (
                &edge.tail,
                &edge.tail_port,
                &edge.tail_cluster,
                placed.route.tail,
                points[0],
            ),
            (
                &edge.head,
                &edge.head_port,
                &edge.head_cluster,
                placed.route.head,
                points[points.len() - 1],
            ),
        ];
        for (id, port, cluster, end, drawn) in ends {
            require(
                (end.direction.x.hypot(end.direction.y) - 1.0).abs() < 1e-6,
                || format!("{} has no direction", edge.id),
            )?;
            require(
                (end.point.x - drawn.x).hypot(end.point.y - drawn.y) < 1e-6,
                || format!("{} ends elsewhere", edge.id),
            )?;
            if cluster.is_some() {
                continue;
            }
            let index = graph.nodes.iter().position(|node| node.id == *id).unwrap();
            let (node, centre) = (&graph.nodes[index], layout.nodes[index].centre);
            let offset = Point::new(end.point.x - centre.x, end.point.y - centre.y);
            let position = port
                .as_ref()
                .and_then(|port| node.ports.iter().find(|one| one.id == *port));
            let distance = match position.map(|port| port.position) {
                Some(PortPosition::Exact { at, .. }) => (offset.x - at.x).hypot(offset.y - at.y),
                _ => distance_to_outline(node, offset),
            };
            require(distance < TOLERANCE, || {
                format!(
                    "{edge:?} ends {distance} off the outline of {node:?}: {:?}",
                    placed.route
                )
            })?;
        }
    }
    Ok(())
}

pub fn sample(path: &Path) -> Vec<Point> {
    match path {
        Path::Curve(curves) => curves
            .iter()
            .flat_map(|curve| (0..=24).map(|step| curve.at(f64::from(step) / 24.0)))
            .collect(),
        Path::Polyline(corners) => corners
            .windows(2)
            .flat_map(|pair| {
                let line = Cubic::line(pair[0], pair[1]);
                (0..=24).map(move |step| line.at(f64::from(step) / 24.0))
            })
            .collect(),
    }
}

fn check_routes(graph: &Graph, layout: &Layout) -> Check {
    if graph.settings.edge_style == EdgeStyle::Straight {
        return Ok(());
    }
    for (edge, placed) in graph.edges.iter().zip(&layout.edges) {
        let points = sample(&placed.route.path);
        for (index, node) in graph.nodes.iter().enumerate() {
            if node.id == edge.tail || node.id == edge.head {
                continue;
            }
            let area = node_box(graph, layout, index);
            let is_hit = |at: &Point| {
                let depth = (at.x - area.x).min(area.x + area.width - at.x);
                depth.min(at.y - area.y).min(area.y + area.height - at.y) > TOLERANCE
            };
            require(!points.iter().any(is_hit), || {
                format!("{edge:?} runs through {}: {:?}", node.id, placed.route.path)
            })?;
        }
    }
    Ok(())
}

fn check_labels(graph: &Graph, layout: &Layout) -> Check {
    if graph.settings.edge_style == EdgeStyle::Straight {
        return Ok(());
    }
    for (edge, placed) in graph.edges.iter().zip(&layout.edges) {
        let Some(size) = edge.label else { continue };
        let centre = placed
            .label
            .ok_or_else(|| format!("{} lost its label", edge.id))?;
        let label = box_around(centre, size);
        for (index, node) in graph.nodes.iter().enumerate() {
            let (x, y) = gaps(&label, &node_box(graph, layout, index));
            require(x.max(y) > -TOLERANCE, || {
                format!("the label of {} covers {}", edge.id, node.id)
            })?;
        }
    }
    Ok(())
}

fn check_bounds(graph: &Graph, layout: &Layout) -> Check {
    let nodes = (0..graph.nodes.len()).map(|index| node_box(graph, layout, index));
    let frames = layout.clusters.iter().map(|cluster| cluster.frame);
    let points = layout
        .edges
        .iter()
        .flat_map(|edge| sample(&edge.route.path));
    let points = points.map(|at| Rect {
        x: at.x,
        y: at.y,
        width: 0.0,
        height: 0.0,
    });
    let mut all = nodes.chain(frames).chain(points);
    require(all.all(|item| contains(&layout.bounds, &item, 0.0)), || {
        "something lies outside the bounds".into()
    })
}
