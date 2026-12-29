//! A plain SVG picture of a layout.

use std::fmt::Write;

use diagram_layout::{Edge, Graph, Layout, Outline, Path, Point, RouteEnd};

const MARGIN: f64 = 10.0;

/// The label texts of a graph, which the layout only knows by size.
pub struct Texts {
    clusters: Vec<String>,
    /// Middle, tail and head label of every edge.
    edges: Vec<[String; 3]>,
}

impl Texts {
    /// Ids as labels, for graphs without texts.
    pub fn of_ids(graph: &Graph) -> Self {
        let edge = |edge: &Edge| [edge.id.clone(), "t".to_owned(), "h".to_owned()];
        Self {
            clusters: graph
                .clusters
                .iter()
                .map(|cluster| cluster.id.clone())
                .collect(),
            edges: graph.edges.iter().map(edge).collect(),
        }
    }

    pub fn read(notation: &str) -> Self {
        let lines = |kind: &'static str| {
            notation
                .lines()
                .map(str::trim)
                .filter(move |line| line.split(' ').next() == Some(kind))
        };
        let value = |line: &str, key: &str| {
            line.split(' ')
                .find_map(|word| word.strip_prefix(key))
                .unwrap_or_default()
                .to_owned()
        };
        Self {
            clusters: lines("cluster")
                .map(|line| value(line, "label=") + &value(line, "bottom="))
                .collect(),
            edges: lines("edge")
                .map(|line| ["label=", "tail=", "head="].map(|key| value(line, key)))
                .collect(),
        }
    }
}

pub fn write(graph: &Graph, layout: &Layout, texts: &Texts) -> String {
    let (width, height) = (
        layout.bounds.width + 2.0 * MARGIN,
        layout.bounds.height + 2.0 * MARGIN,
    );
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.1}\" height=\"{height:.1}\" \
         viewBox=\"{} {} {width:.1} {height:.1}\" font-family=\"sans-serif\" font-size=\"12\">\n\
         <rect x=\"-10\" y=\"-10\" width=\"100%\" height=\"100%\" fill=\"white\"/>\n",
        -MARGIN, -MARGIN
    );
    write_clusters(&mut svg, layout, texts);
    write_nodes(&mut svg, graph, layout);
    write_edges(&mut svg, layout, texts);
    svg + "</svg>\n"
}

fn write_clusters(svg: &mut String, layout: &Layout, texts: &Texts) {
    for (cluster, text) in layout.clusters.iter().zip(&texts.clusters) {
        let frame = cluster.frame;
        let _ = writeln!(
            svg,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#3b6ea5\" fill-opacity=\"0.08\" stroke=\"#3b6ea5\"/>",
            frame.x, frame.y, frame.width, frame.height
        );
        write_text(svg, cluster.label, (text, "#3b6ea5"));
    }
}

fn write_nodes(svg: &mut String, graph: &Graph, layout: &Layout) {
    const STYLE: &str = "fill=\"#fdf6e3\" stroke=\"#444\"";
    for (node, placed) in graph.nodes.iter().zip(&layout.nodes) {
        let (at, x, y) = (placed.centre, node.size.width / 2.0, node.size.height / 2.0);
        let _ = match &node.outline {
            Outline::Rectangle => writeln!(
                svg,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" {STYLE}/>",
                at.x - x,
                at.y - y,
                2.0 * x,
                2.0 * y
            ),
            Outline::Ellipse => {
                writeln!(
                    svg,
                    "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{x}\" ry=\"{y}\" {STYLE}/>",
                    at.x, at.y
                )
            }
            Outline::Polygon(corners) => {
                let corner = |corner: &Point| format!("{},{}", at.x + corner.x, at.y + corner.y);
                let points: Vec<String> = corners.iter().map(corner).collect();
                writeln!(svg, "<polygon points=\"{}\" {STYLE}/>", points.join(" "))
            }
        };
        write_text(svg, Some(at), (&node.id, "#222"));
    }
}

fn write_edges(svg: &mut String, layout: &Layout, texts: &Texts) {
    for (edge, [middle, tail, head]) in layout.edges.iter().zip(&texts.edges) {
        let _ = writeln!(
            svg,
            "<path id=\"{}\" d=\"{}\" fill=\"none\" stroke=\"#a33\"/>",
            edge.id,
            path_data(&edge.route.path)
        );
        write_arrow(svg, edge.route.head);
        write_text(svg, edge.label, (middle, "#a33"));
        write_text(svg, edge.tail_label, (tail, "#282"));
        write_text(svg, edge.head_label, (head, "#282"));
    }
}

fn path_data(path: &Path) -> String {
    match path {
        Path::Curve(curves) => {
            let start = curves[0].from;
            let step = |curve: &diagram_layout::Cubic| {
                let (a, b, to) = (curve.control_1, curve.control_2, curve.to);
                format!(
                    " C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}",
                    a.x, a.y, b.x, b.y, to.x, to.y
                )
            };
            format!("M{:.2} {:.2}", start.x, start.y) + &curves.iter().map(step).collect::<String>()
        }
        Path::Polyline(corners) => {
            let corners: Vec<String> = corners
                .iter()
                .map(|at| format!("{:.2} {:.2}", at.x, at.y))
                .collect();
            format!("M{}", corners.join(" L"))
        }
    }
}

fn write_arrow(svg: &mut String, end: RouteEnd) {
    let (tip, way) = (end.point, end.direction);
    let corner = |side: f64| {
        (
            tip.x - 9.0 * way.x - side * way.y,
            tip.y - 9.0 * way.y + side * way.x,
        )
    };
    let (left, right) = (corner(3.5), corner(-3.5));
    let _ = writeln!(
        svg,
        "<polygon points=\"{},{} {},{} {},{}\" fill=\"#a33\"/>",
        tip.x, tip.y, left.0, left.1, right.0, right.1
    );
}

fn write_text(svg: &mut String, at: Option<Point>, (text, colour): (&str, &str)) {
    if let Some(at) = at {
        let _ = writeln!(
            svg,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" fill=\"{colour}\">{text}</text>",
            at.x,
            at.y + 4.0
        );
    }
}
