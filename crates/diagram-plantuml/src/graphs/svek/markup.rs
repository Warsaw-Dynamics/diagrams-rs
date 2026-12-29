//! The attributes of nodes, groups and lines, with Graphviz's table markup where sizes and ports need it.
//! Follows PlantUML MIT SvekNode, SvekEdge and Ports. Copyright 2009-2024 Arnaud Roques.
use super::{
    graph::{Attribute, Statement, Tip},
    plan::{Cluster, Line, Node, Pull, Shape, Sight, Size, Splines},
    write::name_node,
};

/// Names of ports wider than this need room beside the port.
const FREE_NAME_WIDTH: i64 = 40;
const LEAST_NAME_ROOM: i64 = 10;
/// Off the height of a group's title.
const TITLE_OVERLAP: i64 = 5;

/// Pixels as inches, rounded as Java's `%6.6f` does it: halves of the shortest decimal go up.
pub(super) fn write_inches(pixels: f64) -> String {
    const PLACES: usize = 6;
    let shortest = (pixels / 72.).abs().to_string();
    let (whole, fraction) = shortest.split_once('.').unwrap_or((&shortest, ""));
    let kept: String = fraction
        .chars()
        .chain("000000".chars())
        .take(PLACES)
        .collect();
    let goes_up = fraction
        .as_bytes()
        .get(PLACES)
        .is_some_and(|digit| *digit >= b'5');
    let digits: u128 = format!("{whole}{kept}").parse().unwrap_or(0);
    let digits = format!("{:07}", digits + u128::from(goes_up));
    let (whole, kept) = digits.split_at(digits.len() - PLACES);
    format!("{whole}.{kept}")
}

/// Whole pixels, cut as a cast in Java cuts them.
fn cut(pixels: f64) -> i64 {
    pixels as i64
}

pub(super) fn name_color(number: usize) -> String {
    format!("#{number:06X}")
}

/// The port of a node whose free space is written out.
const SHIELDED: &str = "h";
/// The port of a point on the border of a group.
const BORDER: &str = "P";

fn is_guarded(node: &Node) -> bool {
    node.has_key || !node.shield.is_empty()
}

pub(super) fn write_tip(node: &Node, row: Option<&str>) -> Tip {
    let port = if node.shape == Shape::Port {
        Some(BORDER.to_owned())
    } else {
        let row = row.map(|name| name_row(node, name));
        let parts = is_guarded(node).then(|| SHIELDED.to_owned());
        parts
            .into_iter()
            .chain(row)
            .reduce(|all, part| format!("{all}:{part}"))
    };
    Tip {
        port,
        ..Tip::at(name_node(node))
    }
}

fn name_row(node: &Node, name: &str) -> String {
    match node.rows.iter().position(|row| row.port == name) {
        Some(index) => format!("p{index}"),
        // Graphviz ends the line at the node itself.
        None => "none".to_owned(),
    }
}

pub(super) fn write_node(node: &Node) -> Statement {
    let is_table = |markup: String| {
        vec![
            Attribute::new("shape", "plaintext"),
            Attribute::html("label", markup),
        ]
    };
    let attributes = match node.shape {
        Shape::Rows => is_table(draw_rows(node)),
        Shape::Rectangle if is_guarded(node) => is_table(draw_shield(node)),
        Shape::Port if cut(node.name_width) > FREE_NAME_WIDTH => is_table(draw_port(node)),
        _ => describe_box(node),
    };
    Statement::Node {
        name: name_node(node),
        attributes,
    }
}

fn describe_box(node: &Node) -> Vec<Attribute> {
    let shape = match node.shape {
        Shape::Octagon => "octagon",
        Shape::Hexagon => "hexagon",
        Shape::Diamond => "diamond",
        Shape::Circle => "circle",
        Shape::Ellipse => "ellipse",
        _ => "rect",
    };
    let style = (node.shape == Shape::RoundRectangle).then(|| Attribute::new("style", "rounded"));
    [Attribute::new("shape", shape)]
        .into_iter()
        .chain(style)
        .chain([
            Attribute::new("label", ""),
            Attribute::new("width", write_inches(node.size.width)),
            Attribute::new("height", write_inches(node.size.height)),
            Attribute::new("color", name_color(node.number)),
        ])
        .collect()
}

const BARE: &str = r#"BORDER="0" CELLBORDER="0" CELLSPACING="0" CELLPADDING="0""#;

/// The node in the middle of its free space.
fn draw_shield(node: &Node) -> String {
    let (shield, Size { width, height }) = (node.shield, node.size);
    let spacer = |width: f64, height: f64| {
        format!(r#"<TD FIXEDSIZE="TRUE" WIDTH="{width:?}" HEIGHT="{height:?}"></TD>"#)
    };
    let corner = "<TD></TD>";
    let core = format!(
        r#"<TD BGCOLOR="{}" FIXEDSIZE="TRUE" WIDTH="{width:?}" HEIGHT="{height:?}" PORT="{SHIELDED}"></TD>"#,
        name_color(node.number)
    );
    let row = |left: &str, middle: &str, right: &str| format!("<TR>{left}{middle}{right}</TR>");
    [
        format!("<TABLE {BARE}>"),
        row(corner, &spacer(1., shield.top), corner),
        row(&spacer(shield.left, 1.), &core, &spacer(shield.right, 1.)),
        row(corner, &spacer(1., shield.bottom), corner),
        "</TABLE>".to_owned(),
    ]
    .concat()
}

/// A point with room for its long name at both sides.
fn draw_port(node: &Node) -> String {
    let room = (cut(node.name_width) - FREE_NAME_WIDTH).max(LEAST_NAME_ROOM);
    let beside = format!(r#"<TR><TD WIDTH="{room}" HEIGHT="1" COLSPAN="3"></TD></TR>"#);
    let core = format!(
        r#"<TR><TD></TD><TD FIXEDSIZE="TRUE" PORT="{BORDER}"  BORDER="1" COLOR="{}" WIDTH="{}" HEIGHT="{}"></TD><TD></TD></TR>"#,
        name_color(node.number),
        cut(node.size.width),
        cut(node.size.height)
    );
    format!("<TABLE {BARE}>{beside}{core}{beside}</TABLE>")
}

/// The node cut into rows of whole pixels.
fn draw_rows(node: &Node) -> String {
    let draw_row = |port: Option<usize>, height: i64| {
        if height <= 0 {
            return String::new();
        }
        let port = port.map_or(String::new(), |index| format!(r#" PORT="p{index}""#));
        let width = node.size.width;
        format!(r#"<TR><TD  FIXEDSIZE="TRUE" WIDTH="{width:?}" HEIGHT="{height}"{port}></TD></TR>"#)
    };
    let mut order: Vec<_> = (0..node.rows.len()).collect();
    order.sort_by(|a, b| node.rows[*a].top.total_cmp(&node.rows[*b].top));
    let mut markup = format!(r#"<TABLE BGCOLOR="{}" {BARE}>"#, name_color(node.number));
    let mut used = 0;
    for index in order {
        let row = &node.rows[index];
        let above = cut(row.top - used as f64);
        let height = cut(row.height);
        markup += &draw_row(None, above);
        markup += &draw_row(Some(index), height);
        used += above + height;
    }
    markup += &draw_row(None, cut(node.size.height - used as f64));
    markup + "</TABLE>"
}

pub(super) fn has_title(cluster: &Cluster) -> bool {
    cluster.title.0 > 0 || cluster.title.1 > 0
}

pub(super) fn write_title(cluster: &Cluster) -> Attribute {
    if has_title(cluster) {
        let (width, height) = cluster.title;
        let size = (width, height - TITLE_OVERLAP);
        return Attribute::html("label", draw_table(size, cluster.number + 1));
    }
    Attribute::new("label", "")
}

/// A coloured box of a text's size, by which PlantUML finds the text's place.
fn draw_table((width, height): (i64, i64), number: usize) -> String {
    let color = name_color(number);
    format!(
        r#"<TABLE BGCOLOR="{color}" FIXEDSIZE="TRUE" WIDTH="{width}" HEIGHT="{height}"><TR><TD></TD></TR></TABLE>"#
    )
}

pub(super) fn describe_line(line: &Line, splines: Splines) -> Vec<Attribute> {
    let table = |name, size: Size, number| {
        Attribute::html(
            name,
            draw_table((cut(size.width), cut(size.height)), number),
        )
    };
    let label = line.label.map(|size| {
        let size = size.grown(line.label_margin);
        let width = if line.shares_label {
            size.width / 2.
        } else {
            size.width
        };
        let name = match splines {
            Splines::Orthogonal => "xlabel",
            _ => "label",
        };
        table(name, Size { width, ..size }, line.number + 1)
    });
    let tail = line.tail.text.or(line.tail.role);
    let head = line.head.text.or(line.head.role);
    let hidden = (line.sight == Sight::Hidden).then(|| Attribute::new("style", "invis"));
    let free = (line.pull == Pull::Free).then(|| Attribute::new("constraint", "false"));
    let same = line.same_tail.as_deref();
    [
        Attribute::new("arrowtail", "none"),
        Attribute::new("arrowhead", "none"),
        Attribute::new("minlen", line.length.saturating_sub(1).to_string()),
        Attribute::new("color", name_color(line.number)),
    ]
    .into_iter()
    .chain(label)
    .chain(tail.map(|size| table("taillabel", size, line.number + 2)))
    .chain(head.map(|size| table("headlabel", size, line.number + 3)))
    .chain(hidden)
    .chain(free)
    .chain(same.map(|mark| Attribute::new("sametail", mark)))
    .collect()
}
