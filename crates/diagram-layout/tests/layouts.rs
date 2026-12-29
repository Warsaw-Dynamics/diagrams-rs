//! Behaviour on small hand-written graphs.

mod support;

use diagram_layout::*;
use support::invariants::{find_violation, sample};
use support::notation::read;

fn lay_out(notation: &str) -> Layout {
    let graph = read(notation);
    let drawing = layout(&graph, &|| false).unwrap();
    assert_eq!(find_violation(&graph, &drawing), None);
    drawing
}

fn centre(drawing: &Layout, id: &str) -> Point {
    drawing
        .nodes
        .iter()
        .find(|node| node.id == id)
        .unwrap()
        .centre
}

fn edge<'a>(drawing: &'a Layout, id: &str) -> &'a EdgeLayout {
    drawing.edges.iter().find(|edge| edge.id == id).unwrap()
}

fn frame(drawing: &Layout, id: &str) -> Rect {
    drawing
        .clusters
        .iter()
        .find(|cluster| cluster.id == id)
        .unwrap()
        .frame
}

/// Largest distance of a route from the straight line between its ends.
fn bow(edge: &EdgeLayout) -> f64 {
    let (from, to) = (edge.route.tail.point, edge.route.head.point);
    let length = (to.x - from.x).hypot(to.y - from.y);
    let distance = |at: &Point| {
        ((at.x - from.x) * (to.y - from.y) - (at.y - from.y) * (to.x - from.x)).abs() / length
    };
    sample(&edge.route.path)
        .iter()
        .map(distance)
        .fold(0.0, f64::max)
}

#[test]
fn should_lay_out_an_empty_graph() {
    // given
    let graph = Graph::default();
    // when
    let drawing = layout(&graph, &|| false);
    // then
    assert_eq!(drawing, Ok(Layout::default()));
}

#[test]
fn should_fit_the_bounds_to_a_single_node() {
    // given
    let notation = "node a 60x40";
    // when
    let drawing = lay_out(notation);
    // then
    assert_eq!(
        drawing.bounds,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 60.0,
            height: 40.0
        }
    );
    assert_eq!(centre(&drawing, "a"), Point::new(30.0, 20.0));
}

#[test]
fn should_draw_a_tree_with_centred_parents_and_children_in_order() {
    // given
    let notation = "
        edge root a
        edge root b
        edge a a1
        edge a a2
        edge b b1
        edge b b2";
    // when
    let drawing = lay_out(notation);
    // then
    let x = |id: &str| centre(&drawing, id).x;
    assert!(x("a1") < x("a2") && x("a2") < x("b1") && x("b1") < x("b2"));
    assert!((x("a") - f64::midpoint(x("a1"), x("a2"))).abs() < 1.0);
    assert!((x("root") - f64::midpoint(x("a"), x("b"))).abs() < 1.0);
}

#[test]
fn should_mirror_and_turn_the_drawing_with_the_direction() {
    // given
    let notation = "
        node a 50x50
        node b 50x50
        node c 50x50 ellipse
        node d 50x50
        edge a b
        edge a c
        edge b d
        edge c d
        edge a d
        edge d d";
    let down = lay_out(&format!("set TB\n{notation}"));
    for (direction, map) in [
        (
            "BT",
            (|at, size| Point::new(at.x, size.height - at.y)) as fn(Point, Rect) -> Point,
        ),
        ("LR", |at, _| Point::new(at.y, at.x)),
        ("RL", |at, size| Point::new(size.height - at.y, at.x)),
    ] {
        // when
        let turned = lay_out(&format!("set {direction}\n{notation}"));
        // then
        for (node, original) in turned.nodes.iter().zip(&down.nodes) {
            let expected = map(original.centre, down.bounds);
            let distance = (node.centre.x - expected.x).hypot(node.centre.y - expected.y);
            assert!(
                distance < 0.5,
                "{direction}: {} is at {:?}, not {expected:?}",
                node.id,
                node.centre
            );
        }
        for (edge, original) in turned.edges.iter().zip(&down.edges) {
            let expected = map(original.route.head.point, down.bounds);
            let tip = edge.route.head.point;
            assert!(
                (tip.x - expected.x).hypot(tip.y - expected.y) < 0.5,
                "{direction}: {}",
                edge.id
            );
        }
    }
}

#[test]
fn should_point_all_edges_down_except_the_one_that_closes_a_cycle() {
    // given
    let notation = "
        edge a b
        edge b c
        edge c a";
    // when
    let drawing = lay_out(notation);
    // then
    let y = |id: &str| centre(&drawing, id).y;
    assert!(y("a") < y("b") && y("b") < y("c"));
}

#[test]
fn should_keep_rank_groups() {
    // given
    let notation = "
        edge a b
        edge b c
        edge x y
        edge c z
        rank same a y
        rank sink b2
        rank source s
        edge a b2";
    // when
    let drawing = lay_out(notation);
    // then
    let y = |id: &str| centre(&drawing, id).y;
    assert_eq!(y("a"), y("y"));
    let others = ["a", "b", "c", "x", "y", "z"];
    assert!(others.iter().all(|id| y("s") < y(id) && y(id) < y("b2")));
}

#[test]
fn should_keep_minimum_lengths_and_ignore_free_edges() {
    // given
    let notation = "
        edge a b min=3
        edge a c
        edge c d free";
    // when
    let drawing = lay_out(notation);
    // then
    let y = |id: &str| centre(&drawing, id).y;
    assert!(y("b") - y("c") >= 2.0 * 36.0);
    assert!(y("d") <= y("c"));
}

#[test]
fn should_keep_the_order_of_outgoing_edges() {
    // given: without the order the crossings would be removed
    let notation = "
        node a out
        edge a x
        edge a y
        edge a z
        edge b z
        edge b x
        edge c x";
    // when
    let drawing = lay_out(notation);
    // then
    let x = |id: &str| centre(&drawing, id).x;
    assert!(x("x") < x("y") && x("y") < x("z"));
}

#[test]
fn should_draw_long_edges_straight_where_nothing_is_in_the_way() {
    // given
    let notation = "
        edge a b
        edge b c
        edge c d
        edge d e
        edge x e min=4
        edge a x";
    // when
    let drawing = lay_out(notation);
    // then
    assert!(bow(edge(&drawing, "4:x-e")) < 2.0);
}

#[test]
fn should_draw_neighbours_in_a_rank_with_a_level_line() {
    // given
    let notation = "
        rank same a b
        edge a b label=text";
    // when
    let drawing = lay_out(notation);
    // then
    let route = &edge(&drawing, "0:a-b").route;
    assert_eq!(route.head.direction, Point::new(1.0, 0.0));
    assert!((route.tail.point.y - route.head.point.y).abs() < 1e-6);
}

#[test]
fn should_keep_parallel_edges_apart() {
    // given
    let notation = "
        edge a b
        edge a b
        edge b a";
    // when
    let drawing = lay_out(notation);
    // then
    let mut middles: Vec<f64> = drawing
        .edges
        .iter()
        .map(|edge| {
            let points = sample(&edge.route.path);
            points[points.len() / 2].x
        })
        .collect();
    middles.sort_by(f64::total_cmp);
    assert!(
        middles.windows(2).all(|pair| pair[1] - pair[0] > 5.0),
        "{middles:?}"
    );
}

#[test]
fn should_lead_self_loops_around_outside_the_node() {
    // given
    let notation = "
        node a 60x40 ellipse
        edge a a label=again
        edge a a";
    // when
    let drawing = lay_out(notation);
    // then
    let node = centre(&drawing, "a");
    let reach = |id: &str| {
        sample(&edge(&drawing, id).route.path)
            .iter()
            .map(|at| at.x - node.x)
            .fold(0.0, f64::max)
    };
    assert!(reach("0:a-a") > 40.0);
    assert!(reach("1:a-a") > reach("0:a-a"));
}

#[test]
fn should_keep_loop_labels_off_edges_to_the_neighbour() {
    // given
    let notation = "
        rank same a b
        edge a a label=again
        edge a b label=on";
    // when
    let drawing = lay_out(notation);
    // then
    let (looped, level) = (edge(&drawing, "0:a-a"), edge(&drawing, "1:a-b"));
    let (looped, line) = (looped.label.unwrap(), level.route.tail.point.y);
    assert!(looped.y + 6.0 < line, "{looped:?} above {line}");
    assert!(level.label.unwrap().x > looped.x, "{level:?}");
}

#[test]
fn should_end_edges_at_the_frames_they_name() {
    // given
    let notation = "
        cluster one : a b
        cluster two : c d
        edge a b
        edge c d
        edge a d ltail=one lhead=two";
    // when
    let drawing = lay_out(notation);
    // then
    let route = &edge(&drawing, "2:a-d").route;
    let is_on = |frame: Rect, at: Point| {
        let x = (at.x - frame.x).min(frame.x + frame.width - at.x);
        let y = (at.y - frame.y).min(frame.y + frame.height - at.y);
        x.min(y).abs() < 0.5
    };
    assert!(is_on(frame(&drawing, "one"), route.tail.point));
    assert!(is_on(frame(&drawing, "two"), route.head.point));
}

#[test]
fn should_make_room_for_an_empty_cluster_with_a_label() {
    // given
    let notation = "
        cluster outer label=Outer
        cluster inner in=outer label=A_rather_long_label";
    // when
    let drawing = lay_out(notation);
    // then
    let (outer, inner) = (frame(&drawing, "outer"), frame(&drawing, "inner"));
    assert!(inner.width >= 7.2 * 19.0);
    assert!(outer.width >= inner.width + 16.0);
}

#[test]
fn should_attach_edges_to_ports() {
    // given
    let notation = "
        node a 80x40 port:left=south(-30,20) port:right=aim(30,0) port:up=north
        edge a:left b
        edge a:right c
        edge a:up d";
    // when
    let drawing = lay_out(notation);
    // then
    let node = centre(&drawing, "a");
    let start = |id: &str| {
        let tail = edge(&drawing, id).route.tail;
        (
            Point::new(tail.point.x - node.x, tail.point.y - node.y),
            tail.direction,
        )
    };
    assert_eq!(start("0:a-b").0, Point::new(-30.0, 20.0));
    assert!(start("1:a-c").0.x > 20.0);
    let (up, direction) = start("2:a-d");
    assert_eq!(up, Point::new(0.0, -20.0));
    assert!(direction.y > 0.99);
}

#[test]
fn should_use_only_level_and_upright_lines_in_the_orthogonal_style() {
    // given
    let notation = "
        set ortho
        cluster c label=Core : b c
        edge a b
        edge a c
        edge a d label=text
        edge b d
        edge c a
        edge d d";
    // when
    let drawing = lay_out(notation);
    // then
    for edge in &drawing.edges {
        let Path::Polyline(corners) = &edge.route.path else {
            panic!("{} is curved", edge.id)
        };
        let is_square = |pair: &[Point]| {
            (pair[0].x - pair[1].x).abs() < 0.51 || (pair[0].y - pair[1].y).abs() < 1e-6
        };
        assert!(
            corners.windows(2).all(is_square),
            "{}: {corners:?}",
            edge.id
        );
    }
}

#[test]
fn should_give_the_same_drawing_every_time() {
    for seed in 0..50 {
        // given
        let graph = support::random::make_graph(seed, EdgeStyle::Splines);
        // when
        let (one, other) = (layout(&graph, &|| false), layout(&graph, &|| false));
        // then
        assert_eq!(one, other);
    }
}

fn error_of(graph: &Graph) -> String {
    layout(graph, &|| false).unwrap_err().to_string()
}

#[test]
fn should_name_the_offending_id_in_errors() {
    // given
    let size = Size::new(10.0, 10.0);
    let nodes = vec![Node::new("a", size), Node::new("b", size)];
    let base = Graph {
        nodes: nodes.clone(),
        edges: vec![Edge::new("e", "a", "b")],
        ..Graph::default()
    };
    let with_edge = |edge: Edge| Graph {
        edges: vec![edge],
        ..base.clone()
    };
    let with_node = |node: Node| Graph {
        nodes: vec![nodes[0].clone(), node],
        ..base.clone()
    };
    let looped = |parent: &str| Cluster {
        parent: Some(parent.into()),
        ..Cluster::new("c")
    };
    let cases = [
        (
            Graph {
                nodes: vec![nodes[0].clone(); 2],
                ..base.clone()
            },
            "there are two nodes with the id \"a\"",
        ),
        (
            with_edge(Edge::new("e", "a", "x")),
            "the edge \"e\" refers to the unknown node \"x\"",
        ),
        (
            with_edge(Edge {
                tail_port: Some("p".into()),
                ..Edge::new("e", "a", "b")
            }),
            "the edge \"e\" refers to the unknown port \"p\"",
        ),
        (
            with_edge(Edge {
                min_length: 1_000_000,
                ..Edge::new("e", "a", "b")
            }),
            "the minimum length of the edge \"e\" is out of range: 1000000",
        ),
        (
            with_node(Node::new("b", Size::new(f64::NAN, 1.0))),
            "the size of the node \"b\" is out of range: NaN",
        ),
        (
            with_node(Node::new("b", Size::new(-1.0, 1.0))),
            "the size of the node \"b\" is out of range: -1",
        ),
        (
            with_node(Node {
                cluster: Some("z".into()),
                ..Node::new("b", size)
            }),
            "the node \"b\" refers to the unknown cluster \"z\"",
        ),
        (
            with_node(Node {
                outline: Outline::Polygon(vec![Point::default(); 2]),
                ..Node::new("b", size)
            }),
            "the polygon outline of the node \"b\" has fewer than three corners",
        ),
        (
            Graph {
                clusters: vec![looped("c")],
                ..base.clone()
            },
            "the cluster \"c\" lies inside itself",
        ),
        (
            Graph {
                rank_groups: vec![RankGroup {
                    kind: RankKind::Same,
                    nodes: vec!["y".into()],
                }],
                ..base.clone()
            },
            "a rank group refers to the unknown node \"y\"",
        ),
    ];
    for (graph, expected) in cases {
        // when
        let message = error_of(&graph);
        // then
        assert_eq!(message, expected);
    }
}

#[test]
fn should_refuse_graphs_beyond_the_limits() {
    // given
    let mut graph = read("edge a b min=9000\nedge a b");
    graph.settings.limits.max_bends = 1000;
    // when
    let message = error_of(&graph);
    // then
    assert_eq!(
        message,
        "the graph has 18000 bends, more than the limit of 1000"
    );
}

#[test]
fn should_stop_when_cancelled() {
    // given
    let graph = support::random::make_large_graph(300, 600);
    let polls = std::cell::Cell::new(0);
    let is_cancelled = || {
        polls.set(polls.get() + 1);
        polls.get() > 20
    };
    // when
    let result = layout(&graph, &is_cancelled);
    // then
    assert_eq!(result, Err(LayoutError::Cancelled));
    assert_eq!(polls.get(), 21);
}

#[test]
fn should_survive_degenerate_sizes_and_settings() {
    // given
    let notation = "
        set nodesep=0 ranksep=0
        node a 0x0
        node b 0x0 ellipse
        node c 0x0 diamond
        cluster k margin=0 : a b
        edge a b
        edge a a
        edge b c
        edge c a
        edge b a weight=0
        edge a c min=0";
    // when
    let result = layout(&read(notation), &|| false).unwrap();
    // then
    let points = result
        .edges
        .iter()
        .flat_map(|edge| sample(&edge.route.path));
    assert!(
        points
            .into_iter()
            .all(|at| at.x.is_finite() && at.y.is_finite())
    );
}

#[test]
fn should_rank_clusters_on_their_own_when_asked() {
    // given
    let edges = "cluster c label=Title : a b\nedge top x\nedge x y\nedge y b\nedge top a\nedge a b";
    // when
    let shared = lay_out(edges);
    let apart = lay_out(&format!("set apart\n{edges}"));
    // then
    let height = |drawing: &Layout| centre(drawing, "b").y - centre(drawing, "a").y;
    assert!(height(&apart) <= height(&shared));
    assert!(centre(&apart, "a").y > centre(&apart, "top").y);
}

#[test]
fn should_keep_clusters_that_point_at_each_other_side_by_side() {
    // given
    let notation =
        "set apart\ncluster c : a b d\ncluster e : f g h\nedge a b\nedge b d\nedge f g\nedge g h
        edge a g\nedge f b";
    // when
    let drawing = lay_out(notation);
    // then
    assert_eq!(centre(&drawing, "a").y, centre(&drawing, "f").y);
}

#[test]
fn should_lead_an_edge_beside_the_title_of_a_cluster() {
    // given
    let notation = "node a 60x40\nnode b 160x40\ncluster c label=Title : b\nedge a b";
    // when
    let drawing = lay_out(notation);
    // then
    let title = drawing.clusters[0].label.unwrap();
    let size = notation_size("Title");
    let is_on_title = |at: &Point| {
        (at.x - title.x).abs() < size.width / 2.0 && (at.y - title.y).abs() < size.height / 2.0
    };
    assert!(!sample(&drawing.edges[0].route.path).iter().any(is_on_title));
}

#[test]
fn should_connect_nodes_where_the_caller_put_them() {
    // given
    let graph = read("node a 40x40\nnode b 40x40\ncluster c : b\nedge a b");
    let centres = [Point::new(0.0, 0.0), Point::new(200.0, 100.0)];
    // when
    let drawing = connect(&graph, &centres, &|| false).unwrap();
    // then
    let (a, b) = (centre(&drawing, "a"), centre(&drawing, "b"));
    assert_eq!((b.x - a.x, b.y - a.y), (200.0, 100.0));
    let frame = frame(&drawing, "c");
    assert!(frame.x < b.x - 20.0 && frame.x + frame.width > b.x + 20.0);
    assert!(bow(&drawing.edges[0]) < 0.01);
}

#[test]
fn should_open_a_loop_that_starts_and_ends_in_one_port() {
    // given
    let notation = "node a 60x40 port:e=east\nedge a:e a:e";
    // when
    let drawing = lay_out(notation);
    // then
    let heights = sample(&drawing.edges[0].route.path)
        .into_iter()
        .map(|at| at.y);
    let (least, most) = heights.fold((f64::MAX, f64::MIN), |(a, b), y| (a.min(y), b.max(y)));
    assert!(most - least > 5.0, "{least} to {most}");
}

fn notation_size(text: &str) -> Size {
    support::notation::text_size(text)
}
