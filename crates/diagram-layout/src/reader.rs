//! Reads the input: checks every value and turns ids into indices.

use std::collections::HashMap;

use crate::LayoutError;
use crate::axes::{Axes, normal};
use crate::curves::{Shape, trim_start};
use crate::geometry::{Cubic, Point, Size};
use crate::graph::{
    Cluster, Edge, EdgeOrder, Graph, LabelSide, Node, Outline, PortPosition, RankGroup, Side,
};
use crate::problem::{
    Anchor, Body, End, Frame, FrameLabel, Group, Insets, LABEL_PADDING, Link, Problem, Spacing,
    lineage,
};

/// No drawing needs a larger number, and sums of numbers up to this one stay exact enough.
const LARGEST: f64 = 1_000_000.0;
const DEEPEST_NESTING: usize = 100;
const LARGEST_LENGTH: u32 = 10_000;
const LARGEST_WEIGHT: u32 = 10_000;

/// Room for an edge beside a title.
const TITLE_PASSAGE: f64 = 12.0;

/// Checks `graph` and gives every cluster without members a hidden node after the graph's own ones.
pub(crate) fn read_graph(graph: &Graph) -> Result<Problem, LayoutError> {
    check_settings(graph)?;
    let reader = Reader::new(graph)?;
    let frames = reader.frames()?;
    let bodies: Vec<Body> = graph
        .nodes
        .iter()
        .map(|node| reader.body(node))
        .collect::<Result<_, _>>()?;
    let links: Vec<Link> = graph
        .edges
        .iter()
        .map(|edge| reader.link(edge))
        .collect::<Result<_, _>>()?;
    let frames = widen_crossed(frames, (&bodies, &links));
    Ok(Problem {
        spacing: reader.spacing(),
        bodies: fill_empty_frames(bodies, &frames),
        links: without_idle_clips(links, &reader, &frames),
        groups: reader.groups()?,
        frames,
    })
}

/// Checks the places given to the nodes; hidden nodes of empty frames go to the origin.
pub(crate) fn read_centres(
    centres: &[Point],
    problem: &Problem,
) -> Result<Vec<Point>, LayoutError> {
    let place = |index: usize| {
        let owner = || format!("node number {index}");
        check_offset(
            "centre",
            centres.get(index).copied().unwrap_or_default(),
            owner,
        )
    };
    (0..problem.bodies.len()).map(place).collect()
}

/// Gives frames that edges enter or leave room for them beside a title at the top or the bottom.
fn widen_crossed(frames: Vec<Frame>, (bodies, links): (&[Body], &[Link])) -> Vec<Frame> {
    let mut is_crossed = vec![false; frames.len()];
    for link in links {
        let around = |body: usize| lineage(&frames, bodies[body].frame).collect::<Vec<usize>>();
        let (tail, head) = (around(link.tail.body), around(link.head.body));
        let apart = tail.iter().filter(|frame| !head.contains(frame));
        let apart = apart.chain(head.iter().filter(|frame| !tail.contains(frame)));
        apart.for_each(|&frame| is_crossed[frame] = true);
    }
    let widen = |(frame, is_crossed): (Frame, bool)| {
        let side = frame.label.map(|label| label.side);
        let passage = match side {
            Some(Side::North | Side::South) if is_crossed => 2.0 * TITLE_PASSAGE,
            _ => 0.0,
        };
        Frame {
            least: frame.least + Point::new(passage, 0.0),
            ..frame
        }
    };
    frames.into_iter().zip(is_crossed).map(widen).collect()
}

fn fill_empty_frames(bodies: Vec<Body>, frames: &[Frame]) -> Vec<Body> {
    let mut is_filled = vec![false; frames.len()];
    for body in &bodies {
        lineage(frames, body.frame).for_each(|frame| is_filled[frame] = true);
    }
    let mut has_child = vec![false; frames.len()];
    frames
        .iter()
        .filter_map(|frame| frame.parent)
        .for_each(|parent| has_child[parent] = true);
    let fillers = (0..frames.len()).filter(|&frame| !is_filled[frame] && !has_child[frame]);
    let hidden = fillers.map(|frame| Body {
        half: Point::default(),
        outline: Outline::Rectangle,
        frame: Some(frame),
        order: EdgeOrder::Free,
    });
    bodies.into_iter().chain(hidden).collect()
}

/// Drops the frames edges cannot be cut at.
fn without_idle_clips(links: Vec<Link>, reader: &Reader, frames: &[Frame]) -> Vec<Link> {
    let holds = |frame: usize, body: usize| {
        let innermost = reader.graph.nodes[body].cluster.as_deref();
        let start = innermost.and_then(|id| reader.clusters.get(id)).copied();
        lineage(frames, start).any(|outer| outer == frame)
    };
    links
        .into_iter()
        .map(|link| {
            let (tail, head) = (link.tail.body, link.head.body);
            let tail_clip = link
                .tail
                .clip
                .filter(|&frame| holds(frame, tail) && !holds(frame, head));
            let head_clip = link
                .head
                .clip
                .filter(|&frame| holds(frame, head) && !holds(frame, tail));
            Link {
                tail: End {
                    clip: tail_clip,
                    ..link.tail
                },
                head: End {
                    clip: head_clip,
                    ..link.head
                },
                ..link
            }
        })
        .collect()
}

fn check_settings(graph: &Graph) -> Result<(), LayoutError> {
    let settings = &graph.settings;
    let owner = || "the graph".to_owned();
    check_length("node separation", settings.node_separation, owner)?;
    check_length("rank separation", settings.rank_separation, owner)?;
    check_count(
        "nodes",
        graph.nodes.len() + graph.clusters.len(),
        settings.limits.max_nodes,
    )?;
    check_count("edges", graph.edges.len(), settings.limits.max_edges)
}

pub(crate) fn check_count(
    what: &'static str,
    count: usize,
    limit: usize,
) -> Result<(), LayoutError> {
    if count > limit {
        return Err(LayoutError::TooLarge { what, count, limit });
    }
    Ok(())
}

fn check_length(
    what: &'static str,
    value: f64,
    owner: impl Fn() -> String,
) -> Result<f64, LayoutError> {
    if (0.0..=LARGEST).contains(&value) {
        return Ok(value);
    }
    Err(LayoutError::BadNumber {
        what,
        owner: owner(),
        value,
    })
}

fn check_offset(
    what: &'static str,
    value: Point,
    owner: impl Fn() -> String,
) -> Result<Point, LayoutError> {
    let is_bad = |number: &f64| !(-LARGEST..=LARGEST).contains(number);
    match [value.x, value.y].into_iter().find(is_bad) {
        Some(value) => Err(LayoutError::BadNumber {
            what,
            owner: owner(),
            value,
        }),
        None => Ok(value),
    }
}

fn check_size(
    what: &'static str,
    size: Size,
    owner: impl Fn() -> String,
) -> Result<Point, LayoutError> {
    let width = check_length(what, size.width, &owner)?;
    let height = check_length(what, size.height, &owner)?;
    Ok(Point::new(width, height))
}

fn check_factor(
    what: &'static str,
    (value, largest): (u32, u32),
    owner: impl Fn() -> String,
) -> Result<i64, LayoutError> {
    if value > largest {
        return Err(LayoutError::BadNumber {
            what,
            owner: owner(),
            value: f64::from(value),
        });
    }
    Ok(i64::from(value))
}

type Index<'a> = HashMap<&'a str, usize>;

fn index_ids<'a>(
    kind: &'static str,
    ids: impl Iterator<Item = &'a str>,
) -> Result<Index<'a>, LayoutError> {
    let mut index = Index::new();
    for (place, id) in ids.enumerate() {
        if index.insert(id, place).is_some() {
            return Err(LayoutError::DuplicateId {
                kind,
                id: id.to_owned(),
            });
        }
    }
    Ok(index)
}

fn look_up(
    index: &Index,
    (kind, id): (&'static str, &str),
    owner: impl Fn() -> String,
) -> Result<usize, LayoutError> {
    let missing = || LayoutError::UnknownId {
        kind,
        id: id.to_owned(),
        owner: owner(),
    };
    index.get(id).copied().ok_or_else(missing)
}

struct Reader<'a> {
    graph: &'a Graph,
    axes: Axes,
    nodes: Index<'a>,
    clusters: Index<'a>,
}

impl<'a> Reader<'a> {
    fn new(graph: &'a Graph) -> Result<Self, LayoutError> {
        index_ids("edge", graph.edges.iter().map(|edge| edge.id.as_str()))?;
        Ok(Self {
            graph,
            axes: Axes(graph.settings.direction),
            nodes: index_ids("node", graph.nodes.iter().map(|node| node.id.as_str()))?,
            clusters: index_ids(
                "cluster",
                graph.clusters.iter().map(|cluster| cluster.id.as_str()),
            )?,
        })
    }

    fn spacing(&self) -> Spacing {
        let settings = &self.graph.settings;
        Spacing {
            node: settings.node_separation,
            rank: settings.rank_separation,
            style: settings.edge_style,
            label_side: if self.axes.is_horizontal() {
                Side::West
            } else {
                Side::East
            },
            max_bends: settings.limits.max_bends,
            cluster_ranking: settings.cluster_ranking,
        }
    }

    /// A size as extents along the layout's axes.
    fn extents(&self, size: Point) -> Point {
        let turned = self.axes.inward(size);
        Point::new(turned.x.abs(), turned.y.abs())
    }

    fn frames(&self) -> Result<Vec<Frame>, LayoutError> {
        let clusters = &self.graph.clusters;
        let frames = clusters
            .iter()
            .map(|cluster| self.frame(cluster))
            .collect::<Result<Vec<_>, _>>()?;
        for (start, cluster) in clusters.iter().enumerate() {
            let depth = lineage(&frames, Some(start)).take(frames.len() + 1).count();
            if depth > frames.len() {
                return Err(LayoutError::ClusterCycle {
                    id: cluster.id.clone(),
                });
            }
            check_count("levels of nested clusters", depth, DEEPEST_NESTING)?;
        }
        Ok(frames)
    }

    fn frame(&self, cluster: &Cluster) -> Result<Frame, LayoutError> {
        let owner = || format!("the cluster \"{}\"", cluster.id);
        let find = |id: &String| look_up(&self.clusters, ("cluster", id), owner);
        let parent = cluster.parent.as_ref().map(find).transpose()?;
        let margin = check_length("margin", cluster.margin, owner)?;
        let even = Insets {
            left: margin,
            right: margin,
            top: margin,
            bottom: margin,
        };
        let Some(label) = cluster.label else {
            return Ok(Frame {
                parent,
                inset: even,
                least: Point::default(),
                label: None,
            });
        };
        let size = check_size("label size", label.size, owner)?;
        let side = match label.side {
            LabelSide::Top => Side::North,
            LabelSide::Bottom => Side::South,
        };
        let strip = size.y + LABEL_PADDING;
        let side = self.axes.inward_side(side);
        let inset = match side {
            Side::North => Insets {
                top: margin + strip,
                ..even
            },
            Side::South => Insets {
                bottom: margin + strip,
                ..even
            },
            Side::West => Insets {
                left: margin + strip,
                ..even
            },
            Side::East => Insets {
                right: margin + strip,
                ..even
            },
        };
        let least = self.extents(Point::new(size.x + 2.0 * LABEL_PADDING, 0.0));
        Ok(Frame {
            parent,
            inset,
            least,
            label: Some(FrameLabel {
                side,
                lean: self.axes.inward(Point::new(label.align.sign(), 0.0)),
                size: self.extents(size),
            }),
        })
    }

    fn body(&self, node: &Node) -> Result<Body, LayoutError> {
        let owner = || node_owner(&node.id);
        let size = check_size("size", node.size, owner)?;
        let find = |id: &String| look_up(&self.clusters, ("cluster", id), owner);
        index_ids("port", node.ports.iter().map(|port| port.id.as_str()))?;
        Ok(Body {
            half: self.extents(size).scaled(0.5),
            outline: self.outline(node)?,
            frame: node.cluster.as_ref().map(find).transpose()?,
            order: node.edge_order,
        })
    }

    fn outline(&self, node: &Node) -> Result<Outline, LayoutError> {
        let Outline::Polygon(corners) = &node.outline else {
            return Ok(node.outline.clone());
        };
        if corners.len() < 3 {
            return Err(LayoutError::BadOutline {
                node: node.id.clone(),
            });
        }
        let read = |&corner: &Point| {
            check_offset("outline", corner, || node_owner(&node.id)).map(|at| self.axes.inward(at))
        };
        corners
            .iter()
            .map(read)
            .collect::<Result<_, _>>()
            .map(Outline::Polygon)
    }

    fn link(&self, edge: &Edge) -> Result<Link, LayoutError> {
        let owner = || edge_owner(edge);
        let label = |size: Option<Size>| self.label(edge, size);
        let clip = |id: &Option<String>| {
            id.as_ref()
                .map(|id| look_up(&self.clusters, ("cluster", id), owner))
                .transpose()
        };
        let (tail, tail_anchor) = self.end(edge, (&edge.tail, edge.tail_port.as_deref()))?;
        let (head, head_anchor) = self.end(edge, (&edge.head, edge.head_port.as_deref()))?;
        Ok(Link {
            tail: End {
                body: tail,
                anchor: tail_anchor,
                label: label(edge.tail_label)?,
                clip: clip(&edge.tail_cluster)?,
            },
            head: End {
                body: head,
                anchor: head_anchor,
                label: label(edge.head_label)?,
                clip: clip(&edge.head_cluster)?,
            },
            min_length: check_factor("minimum length", (edge.min_length, LARGEST_LENGTH), owner)?,
            weight: check_factor("weight", (edge.weight, LARGEST_WEIGHT), owner)?,
            ranking: edge.ranking,
            label: label(edge.label)?,
        })
    }

    fn label(&self, edge: &Edge, size: Option<Size>) -> Result<Option<Point>, LayoutError> {
        size.map(|size| {
            check_size("label size", size, || edge_owner(edge)).map(|size| self.extents(size))
        })
        .transpose()
    }

    fn end(
        &self,
        edge: &Edge,
        (id, port): (&str, Option<&str>),
    ) -> Result<(usize, Anchor), LayoutError> {
        let owner = || edge_owner(edge);
        let body = look_up(&self.nodes, ("node", id), owner)?;
        let Some(port) = port else {
            return Ok((body, Anchor::Aim(Point::default())));
        };
        let node = &self.graph.nodes[body];
        let missing = || LayoutError::UnknownId {
            kind: "port",
            id: port.to_owned(),
            owner: owner(),
        };
        let found = node
            .ports
            .iter()
            .find(|candidate| candidate.id == port)
            .ok_or_else(missing)?;
        Ok((body, self.anchor(node, found.position)?))
    }

    fn anchor(&self, node: &Node, position: PortPosition) -> Result<Anchor, LayoutError> {
        let check = |at: Point| {
            check_offset("port", at, || node_owner(&node.id)).map(|at| self.axes.inward(at))
        };
        let outline = self.outline(node)?;
        let half = self
            .extents(Point::new(node.size.width, node.size.height))
            .scaled(0.5);
        let shape = Shape {
            centre: Point::default(),
            half,
            outline: &outline,
        };
        Ok(match position {
            PortPosition::Aim(at) => Anchor::Aim(pull_inside(check(at)?, &shape)),
            PortPosition::Level(at) => Anchor::Level(pull_inside(check(at)?, &shape)),
            PortPosition::Exact { at, side } => Anchor::Exact {
                at: check(at)?,
                side: self.axes.inward_side(side),
            },
            PortPosition::Side(side) => {
                let side = self.axes.inward_side(side);
                Anchor::Exact {
                    at: cross_outline(&shape, side),
                    side,
                }
            }
        })
    }

    fn groups(&self) -> Result<Vec<Group>, LayoutError> {
        let find = |id: &String| look_up(&self.nodes, ("node", id), || "a rank group".to_owned());
        let read = |group: &RankGroup| {
            let bodies = group.nodes.iter().map(find).collect::<Result<_, _>>()?;
            Ok(Group {
                kind: group.kind,
                bodies,
            })
        };
        self.graph.rank_groups.iter().map(read).collect()
    }
}

fn node_owner(id: &str) -> String {
    format!("the node \"{id}\"")
}

fn edge_owner(edge: &Edge) -> String {
    format!("the edge \"{}\"", edge.id)
}

/// `at`, or the nearest point on the way to the centre that lies inside the outline.
fn pull_inside(at: Point, shape: &Shape) -> Point {
    let steps = (0..=20).rev().map(|step| at.scaled(f64::from(step) / 20.0));
    steps
        .into_iter()
        .find(|&at| shape.contains(at))
        .unwrap_or(at)
}

/// Where the line from the centre through a side crosses the outline.
fn cross_outline(shape: &Shape, side: Side) -> Point {
    let out = normal(side);
    let far = Point::new(out.x * shape.half.x, out.y * shape.half.y).scaled(2.0);
    if far == Point::default() {
        return far;
    }
    trim_start(vec![Cubic::line(shape.centre, far)], shape)[0].from
}
