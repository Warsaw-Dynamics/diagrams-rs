//! A history as boxes of commits, placed by dot. Translated from PlantUML MIT gitlog/{GNodeBuilder,GNode,
//! MagicBox,SmetanaForGit,GitCurve} and jsondiagram/{Arrow,Mirror}. Copyright 2009-2024 Arnaud Roques.
use super::{
    creole::MONOSPACED,
    git::{Comment, GitHistory},
    kit::{
        Input,
        clip::{Ending, cut_row},
        draw::{Sketch, Words, area, draw_box, draw_polygon},
    },
    parser,
    sketch::{Element, Frame, Point, Rect, Shape},
    style::{Alignment, Style},
};
use crate::{
    RenderError,
    scene::{self, Path, Segment, Stroke},
};
use graphviz_layout::{Graph, GraphKind, GvResult, Layout, NodeId, PlacedEdge, Pointf};

const PAGE_MARGIN: f64 = 10.;
const POINTS: f64 = 72.;
const NAME_SIZE: u16 = 15;
const COMMENT_SIZE: u16 = 13;
/// How much wider and higher a box is than its text.
const ROOM: (f64, f64) = (8., 2.);
/// The least box of the dot in PlantUML, which has room for a node's name.
const LEAST: (f64, f64) = (0., 24.);
const CORNER: f64 = 4.;
/// The length of an arrow.
const ARROW: f64 = 7.;

pub(super) fn draw(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let history = parser::git::parse(input.body.reborrow(), sketch.context.budget)?;
    draw_history(&history, sketch)?;
    Ok(Vec::new())
}

fn draw_history(history: &GitHistory, sketch: &mut Sketch<'_, '_>) -> Result<(), RenderError> {
    let style = sketch.skin.find(&["gitDiagram"]);
    let runs = list_runs(history);
    let mut boxes = Vec::with_capacity(runs.len());
    for run in &runs {
        boxes.push(CommitBox::measure(sketch, (history, run), &style)?);
    }
    let layout = lay_out(&boxes, &runs, sketch)?;
    let placed = Placed::read(&layout, &boxes);
    for (index, commits) in boxes.iter().enumerate() {
        let shapes = commits.draw(placed.corners[index], &style);
        let names = runs[index]
            .commits
            .iter()
            .map(|id| history.commits[*id].name.as_str());
        sketch.add_element(Element {
            name: names.collect::<Vec<_>>().join(" "),
            shapes,
            ..Element::new(format!("git{index}"), "git-commit")
        })?;
    }
    for (index, edge) in layout.edges.iter().enumerate() {
        sketch.add_element(Element {
            owner: format!("git{}", placed.find(edge.tail)),
            target: format!("git{}", placed.find(edge.head)),
            shapes: placed.draw_link(edge, &style),
            ..Element::new(format!("git-edge{index}"), "git-parent")
        })?;
    }
    sketch.scene.frame = Some(Frame::new(placed.size.x, placed.size.y, PAGE_MARGIN));
    Ok(())
}

/// Commits that follow each other without a branch and share a box.
struct Run {
    commits: Vec<usize>,
    /// The runs of the parents.
    parents: Vec<usize>,
    is_top: bool,
}

fn list_runs(history: &GitHistory) -> Vec<Run> {
    let count = history.commits.len();
    let (mut parents, mut children) = (vec![Vec::new(); count], vec![0; count]);
    for link in &history.parents {
        parents[link.child].push(link.parent);
        children[link.parent] += 1;
    }
    let has_one_of_each = |id: usize| children[id] == 1 && parents[id].len() == 1;
    let mut owners: Vec<Option<usize>> = vec![None; count];
    let mut runs: Vec<Run> = Vec::new();
    for id in 0..count {
        if owners[id].is_some() {
            continue;
        }
        owners[id] = Some(runs.len());
        let mut commits = vec![id];
        let mut last = id;
        while has_one_of_each(last) && has_one_of_each(parents[last][0]) {
            last = parents[last][0];
            owners[last] = Some(runs.len());
            commits.push(last);
        }
        runs.push(Run {
            commits,
            parents: parents[last].clone(),
            is_top: children[id] == 0,
        });
    }
    let find_owner = |id: &usize| owners[*id];
    runs.into_iter()
        .map(|run| Run {
            parents: run.parents.iter().filter_map(find_owner).collect(),
            ..run
        })
        .collect()
}

struct CommitBox {
    names: Words,
    comment: Option<Words>,
    /// As dot sees it, in whole points.
    size: Point,
}

impl CommitBox {
    fn measure(
        sketch: &mut Sketch<'_, '_>,
        (history, run): (&GitHistory, &Run),
        style: &Style,
    ) -> Result<Self, RenderError> {
        let names: Vec<_> = run
            .commits
            .iter()
            .map(|id| history.commits[*id].name.as_str())
            .collect();
        let names = sketch.wrapped_words(&names.join("\n"), &name_style(style))?;
        let comment = match &history.commits[run.commits[0]].comment {
            Comment::Text(text) if run.is_top => Some(sketch.words(text, &comment_style(style))?),
            _ => None,
        };
        let above = comment
            .as_ref()
            .map_or((0., 0.), |words| (words.width, words.height));
        let size = Point::new(
            (names.width.max(above.0) + ROOM.0).round().max(LEAST.0),
            (names.height + above.1 + ROOM.1).round().max(LEAST.1),
        );
        Ok(Self {
            names,
            comment,
            size,
        })
    }

    fn draw(&self, at: Point, style: &Style) -> Vec<Shape> {
        let above = self.comment.as_ref().map_or(0., |words| words.height);
        let bounds = area(at.x, at.y + above, self.size.x, self.size.y - above);
        let border = scene::Style::stroked(Stroke::solid(style.line_color, 1.5));
        let border = draw_box(bounds, CORNER, border);
        let comment = self.comment.as_ref().map(|words| words.at(at));
        [border]
            .into_iter()
            .chain(comment)
            .chain([self.names.centered(bounds)])
            .collect()
    }
}

fn name_style(style: &Style) -> Style {
    let font = super::style::Font {
        family: MONOSPACED.into(),
        size: NAME_SIZE,
        weight: 700,
        ..style.font.clone()
    };
    Style {
        font,
        align: Alignment::Center,
        ..style.clone()
    }
}

fn comment_style(style: &Style) -> Style {
    let font = super::style::Font {
        size: COMMENT_SIZE,
        ..style.font.clone()
    };
    Style {
        font,
        ..style.clone()
    }
}

fn lay_out(
    boxes: &[CommitBox],
    runs: &[Run],
    sketch: &mut Sketch<'_, '_>,
) -> Result<Layout, RenderError> {
    let budget = &mut *sketch.context.budget;
    budget.charge(boxes.len())?;
    let control = budget.control.clone();
    let layout = build(boxes, runs).and_then(|mut graph| {
        graph.set_cancel(move || control.checkpoint().is_err());
        graph.lay_out()
    });
    budget.checkpoint()?;
    layout.map_err(|error| RenderError::Backend(format!("cannot lay out the Git history: {error}")))
}

fn build(boxes: &[CommitBox], runs: &[Run]) -> GvResult<Graph> {
    let mut graph = Graph::new("g", GraphKind::Directed)?;
    let root = graph.root();
    graph.set(root, "ranksep", "0.35")?;
    graph.set_node_default(root, "shape", "box")?;
    graph.set_node_default(root, "label", "")?;
    // Links end at boxes and arrows as in the older dot of PlantUML, see `Placed::clip`.
    for (name, value) in [
        ("headclip", "false"),
        ("tailclip", "false"),
        ("arrowhead", "none"),
    ] {
        graph.set_edge_default(root, name, value)?;
    }
    let mut nodes: Vec<NodeId> = Vec::with_capacity(boxes.len());
    for (index, commits) in boxes.iter().enumerate() {
        let node = graph.add_node(root, &format!("N{index}"))?;
        graph.set(
            node,
            "height",
            (commits.size.y / POINTS).to_string().as_str(),
        )?;
        graph.set(
            node,
            "width",
            (commits.size.x / POINTS).to_string().as_str(),
        )?;
        nodes.push(node);
    }
    for (index, run) in runs.iter().enumerate() {
        for parent in &run.parents {
            graph.add_edge(root, nodes[index], nodes[*parent], None)?;
        }
    }
    Ok(graph)
}

/// Dot's answer with y growing downwards.
struct Placed {
    nodes: Vec<NodeId>,
    corners: Vec<Point>,
    boxes: Vec<Rect>,
    size: Point,
    top: f64,
}

impl Placed {
    fn read(layout: &Layout, boxes: &[CommitBox]) -> Self {
        let placed = layout.nodes.iter().zip(boxes);
        // PlantUML takes whole heights above the middles, so there is room above the first box.
        let top = placed
            .clone()
            .map(|(node, commits)| node.center.y + commits.size.y)
            .fold(0., f64::max);
        let corners: Vec<_> = placed
            .map(|(node, commits)| {
                let Point { x, y } = commits.size;
                Point::new(node.center.x - x / 2., top - node.center.y - y / 2.)
            })
            .collect();
        let reach = |size: Point, (corner, commits): (&Point, &CommitBox)| {
            let Point { x, y } = commits.size;
            Point::new(size.x.max(corner.x + x), size.y.max(corner.y + y))
        };
        let size = corners.iter().zip(boxes).fold(Point::new(0., 0.), reach);
        let nodes = layout.nodes.iter().map(|node| node.id).collect();
        let bounds = |(corner, commits): (&Point, &CommitBox)| {
            area(corner.x, corner.y, commits.size.x, commits.size.y)
        };
        let boxes = corners.iter().zip(boxes).map(bounds).collect();
        Self {
            nodes,
            corners,
            boxes,
            size,
            top,
        }
    }

    fn find(&self, node: NodeId) -> usize {
        self.nodes
            .iter()
            .position(|id| *id == node)
            .unwrap_or_default()
    }

    fn turn(&self, point: Pointf) -> Point {
        Point::new(point.x, self.top - point.y)
    }

    /// The curves between the boxes of `edge` and the tip of the arrow after them.
    fn clip(&self, edge: &PlacedEdge) -> Option<(Vec<Point>, Point)> {
        let points = &edge.pieces.first()?.points;
        let back: Vec<_> = points.iter().rev().map(|point| self.turn(*point)).collect();
        let leaves = |node: NodeId| {
            let bounds = self.boxes[self.find(node)];
            move |point: Point| is_outside(bounds, point)
        };
        let back = cut_row(back, leaves(edge.tail), Ending::Before)?;
        let points = cut_row(
            back.into_iter().rev().collect(),
            leaves(edge.head),
            Ending::Before,
        )?;
        let tip = *points.last()?;
        let is_far = |point: Point| f64::hypot(point.x - tip.x, point.y - tip.y) > ARROW;
        Some((cut_row(points, is_far, Ending::Before)?, tip))
    }

    fn draw_link(&self, edge: &PlacedEdge, style: &Style) -> Vec<Shape> {
        let Some((points, tip)) = self.clip(edge) else {
            return Vec::new();
        };
        let line = Stroke::solid(style.line_color, 1.).with_dash(vec![2., 2.]);
        let curves = points[1..]
            .as_chunks::<3>()
            .0
            .iter()
            .map(|curve| Segment::CubicTo {
                control1: curve[0],
                control2: curve[1],
                to: curve[2],
            });
        let segments = [Segment::MoveTo(points[0])]
            .into_iter()
            .chain(curves)
            .collect();
        let line = Shape::Drawn(scene::Shape::Path(Path {
            segments,
            style: scene::Style::stroked(line),
        }));
        let head = points.last().map(|end| draw_head((*end, tip), style));
        [line].into_iter().chain(head).collect()
    }
}

fn is_outside(bounds: Rect, point: Point) -> bool {
    let is_beside = point.x < bounds.x || point.x > bounds.right();
    is_beside || point.y < bounds.y || point.y > bounds.bottom()
}

/// An arrow whose sides reach back a little less than its middle.
fn draw_head((from, to): (Point, Point), style: &Style) -> Shape {
    const HALF_WIDTH: f64 = 0.4;
    const DENT: f64 = 0.3;
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let along = |share: f64, aside: f64| {
        Point::new(
            from.x + share * dx - aside * dy,
            from.y + share * dy + aside * dx,
        )
    };
    let corners = [
        along(0., HALF_WIDTH),
        along(DENT, 0.),
        along(0., -HALF_WIDTH),
        to,
    ];
    let look =
        scene::Style::filled(style.line_color).with_stroke(Stroke::solid(style.line_color, 1.));
    draw_polygon(&corners, look)
}
