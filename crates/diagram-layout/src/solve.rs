//! Runs all steps on every connected part of a graph and puts the parts side by side.

use std::collections::BTreeMap;

use crate::LayoutError;
use crate::attach::is_loop;
use crate::columns::place_columns;
use crate::corridor::Plan;
use crate::curves::{join_lines, reverse};
use crate::drawing::Path;
use crate::end_labels::Obstacles;
use crate::flats::{Tracks, shape_flats};
use crate::geometry::{Cubic, Point, Rect};
use crate::graph::{ClusterRanking, EdgeStyle, RankKind};
use crate::heights::stack_ranks;
use crate::layers::Layers;
use crate::nesting::rank_apart;
use crate::ordering::order_ranks;
use crate::orthogonal::Wiring;
use crate::problem::{End, Group, Link, Problem};
use crate::ranking::assign_ranks;
use crate::routes::{Drawn, Router};
use crate::rows::Rows;
use crate::sets::Sets;
use crate::titles::place_titles;
use crate::watch::Watch;

/// Positions on the layout's axes, by index of the problem.
#[derive(Clone, Debug, Default)]
pub(crate) struct Placement {
    pub(crate) centres: Vec<Point>,
    pub(crate) frames: Vec<Rect>,
    /// The labels of the frames; empty at the origin for those without one.
    pub(crate) titles: Vec<Rect>,
    pub(crate) edges: Vec<PlacedEdge>,
}

#[derive(Clone, Debug)]
pub(crate) struct PlacedEdge {
    pub(crate) path: Path,
    pub(crate) label: Option<Point>,
    pub(crate) tail_label: Option<Point>,
    pub(crate) head_label: Option<Point>,
}

pub(crate) fn place(problem: &Problem, watch: Watch) -> Result<Placement, LayoutError> {
    let parts = split(problem);
    let mut whole = Gathered::new(problem);
    let mut left = 0.0;
    for part in &parts {
        let placement = place_part(&part.problem, watch)?;
        let bounds = placement.bounds(&part.problem);
        whole.add(
            part,
            placement.moved(Point::new(left - bounds.x, -bounds.y)),
        );
        left += bounds.width + problem.spacing.node;
    }
    Ok(whole.finish())
}

fn find_ranks(problem: &Problem, watch: Watch) -> Result<Vec<usize>, LayoutError> {
    let is_apart =
        problem.spacing.cluster_ranking == ClusterRanking::Apart && !problem.frames.is_empty();
    let apart = if is_apart {
        rank_apart(problem, watch)?
    } else {
        None
    };
    apart.map_or_else(|| assign_ranks(problem, watch), Ok)
}

fn place_part(problem: &Problem, watch: Watch) -> Result<Placement, LayoutError> {
    let ranks = find_ranks(problem, watch)?;
    let layers = Layers::new(problem, &ranks)?;
    let order = order_ranks(problem, &layers, watch)?;
    let rows = Rows::new(problem, &layers, &order);
    let flats = shape_flats(problem, &layers, &order);
    let columns = place_columns(problem, (&layers, &rows, &flats), watch)?;
    let tracks = Tracks::new(problem, &layers, (&flats, &columns.xs));
    let is_orthogonal = problem.spacing.style == EdgeStyle::Orthogonal;
    let wiring = is_orthogonal.then(|| Wiring::new(problem, &layers, &columns));
    let tracks_room = wiring
        .as_ref()
        .map_or_else(|| vec![0.0; layers.gaps.len()], Wiring::room);
    let clearances = layers.clearances.iter().zip(&tracks_room);
    let lanes: Vec<f64> = clearances.map(|(a, b)| a.max(*b)).collect();
    let heights = stack_ranks(problem, (&layers, &lanes), (&flats, &tracks));
    let frame = |(&(left, right), &(top, bottom)): (&(f64, f64), &(f64, f64))| {
        Rect::from_corners(Point::new(left, top), Point::new(right, bottom))
    };
    let frames: Vec<Rect> = columns
        .borders
        .iter()
        .zip(&heights.frames)
        .map(frame)
        .collect();
    let titles = place_titles(problem, (&layers, &columns, &heights), &frames);
    let plan = Plan {
        problem,
        layers: &layers,
        rows: &rows,
        columns: &columns,
        heights: &heights,
        titles: &titles,
    };
    let drawn = Router {
        plan: &plan,
        flats: (&flats, &tracks),
        wiring: wiring.as_ref(),
    }
    .draw(watch)?;
    let centre = |body: usize| {
        Point::new(
            columns.xs[body],
            heights.bands[layers.vertices[body].rank].centre,
        )
    };
    let centres: Vec<Point> = (0..problem.bodies.len()).map(centre).collect();
    let edges = label_ends(problem, (&centres, &titles), drawn);
    Ok(Placement {
        centres,
        frames,
        titles,
        edges,
    })
}

pub(crate) fn label_ends(
    problem: &Problem,
    (centres, titles): (&[Point], &[Rect]),
    drawn: Vec<Drawn>,
) -> Vec<PlacedEdge> {
    let is_straight = problem.spacing.style == EdgeStyle::Straight;
    let mut obstacles = find_obstacles(problem, (centres, titles), &drawn);
    let mut place = |link: &Link, drawn: Drawn| {
        let curves = curves_of(&drawn.path);
        let backward = reverse(curves.clone());
        let mut label = |end: &End, curves: &[Cubic]| {
            end.label.map(|size| obstacles.place_at_end(curves, size))
        };
        let (tail_label, head_label) = (label(&link.tail, &backward), label(&link.head, &curves));
        // straight lines pass by the places that were kept for their labels
        let middle = link.label.filter(|_| is_straight);
        let middle = middle.map(|size| obstacles.place_at_middle(&curves, size));
        PlacedEdge {
            tail_label,
            head_label,
            path: drawn.path,
            label: drawn
                .label
                .filter(|_| is_loop(link))
                .or(middle)
                .or(drawn.label),
        }
    };
    problem
        .links
        .iter()
        .zip(drawn)
        .map(|(link, drawn)| place(link, drawn))
        .collect()
}

/// What labels at the ends of edges should stay off; empty when there are none.
fn find_obstacles(
    problem: &Problem,
    (centres, titles): (&[Point], &[Rect]),
    drawn: &[Drawn],
) -> Obstacles {
    let is_straight = problem.spacing.style == EdgeStyle::Straight;
    let is_labelled = |link: &Link| {
        let has_middle = is_straight && link.label.is_some();
        has_middle || link.tail.label.is_some() || link.head.label.is_some()
    };
    let bodies = problem.bodies.iter().map(|body| body.half);
    let labels = problem
        .links
        .iter()
        .flat_map(|link| [link.label, link.tail.label, link.head.label]);
    let sizes = bodies
        .chain(labels.flatten())
        .chain(problem.frames.iter().map(|frame| frame.least));
    let mut obstacles = Obstacles::new(
        sizes
            .map(|size| 2.0 * size.x.max(size.y))
            .fold(0.0, f64::max),
    );
    if problem.links.iter().any(is_labelled) {
        let bodies = problem.bodies.iter().zip(centres);
        bodies.for_each(|(body, &centre)| obstacles.add_solid(Rect::around(centre, body.half)));
        let titles = titles.iter().filter(|title| title.width > 0.0);
        titles.for_each(|&title| obstacles.add_solid(title));
        for (link, drawn) in problem.links.iter().zip(drawn) {
            obstacles.add_route(&curves_of(&drawn.path));
            if let (false, Some(at), Some(size)) = (is_straight, drawn.label, link.label) {
                obstacles.add_solid(Rect::around(at, size.scaled(0.5)));
            }
        }
    }
    obstacles
}

pub(crate) fn curves_of(path: &Path) -> Vec<Cubic> {
    match path {
        Path::Curve(curves) => curves.clone(),
        Path::Polyline(corners) => join_lines(corners),
    }
}

impl Placement {
    pub(crate) fn mapped(self, map: impl Fn(Point) -> Point) -> Self {
        let map_rect = |rect: Rect| {
            let far = Point::new(rect.right(), rect.bottom());
            Rect::from_corners(map(Point::new(rect.x, rect.y)), map(far))
        };
        let map_curve = |curve: Cubic| Cubic {
            from: map(curve.from),
            control_1: map(curve.control_1),
            control_2: map(curve.control_2),
            to: map(curve.to),
        };
        let map_edge = |edge: PlacedEdge| PlacedEdge {
            path: match edge.path {
                Path::Curve(curves) => Path::Curve(curves.into_iter().map(map_curve).collect()),
                Path::Polyline(corners) => Path::Polyline(corners.into_iter().map(&map).collect()),
            },
            label: edge.label.map(&map),
            tail_label: edge.tail_label.map(&map),
            head_label: edge.head_label.map(&map),
        };
        Self {
            centres: self.centres.into_iter().map(&map).collect(),
            frames: self.frames.into_iter().map(map_rect).collect(),
            titles: self.titles.into_iter().map(map_rect).collect(),
            edges: self.edges.into_iter().map(map_edge).collect(),
        }
    }

    pub(crate) fn moved(self, offset: Point) -> Self {
        self.mapped(|point| point + offset)
    }

    /// The box around everything; empty at the origin when there is nothing.
    fn bounds(&self, problem: &Problem) -> Rect {
        let bodies = problem
            .bodies
            .iter()
            .zip(&self.centres)
            .map(|(body, &centre)| Rect::around(centre, body.half));
        let boxed =
            |at: Option<Point>, size: Option<Point>| Some(Rect::around(at?, size?.scaled(0.5)));
        let labels = problem
            .links
            .iter()
            .zip(&self.edges)
            .flat_map(move |(link, edge)| {
                [
                    boxed(edge.label, link.label),
                    boxed(edge.tail_label, link.tail.label),
                    boxed(edge.head_label, link.head.label),
                ]
            });
        let routes = self
            .edges
            .iter()
            .flat_map(|edge| curves_of(&edge.path))
            .map(|curve| curve.bounds());
        let all = bodies
            .chain(self.frames.iter().copied())
            .chain(labels.flatten())
            .chain(routes);
        all.reduce(Rect::union).unwrap_or_default()
    }
}

/// A connected part of the problem and where its items come from.
struct Part {
    problem: Problem,
    bodies: Vec<usize>,
    frames: Vec<usize>,
    links: Vec<usize>,
}

/// Splits a problem into parts that share no edge, frame or rank group.
fn split(problem: &Problem) -> Vec<Part> {
    let mut sets = Sets::new(problem.bodies.len());
    problem.links.iter().for_each(|link| {
        sets.join(link.tail.body, link.head.body);
    });
    problem
        .groups
        .iter()
        .for_each(|group| sets.join_all(group.bodies.iter().copied()));
    if problem
        .groups
        .iter()
        .any(|group| matches!(group.kind, RankKind::Max | RankKind::Sink))
    {
        // the last rank of the whole drawing
        sets.join_all(0..problem.bodies.len());
    }
    let outermost = |frame: Option<usize>| problem.lineage(frame).last();
    let mut in_frame: BTreeMap<usize, usize> = BTreeMap::new();
    for (index, body) in problem.bodies.iter().enumerate() {
        if let Some(frame) = outermost(body.frame) {
            sets.join(*in_frame.entry(frame).or_insert(index), index);
        }
    }
    let mut bodies: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    (0..problem.bodies.len())
        .for_each(|body| bodies.entry(sets.find(body)).or_default().push(body));
    let mut frames: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for frame in 0..problem.frames.len() {
        if let Some(&body) = outermost(Some(frame)).and_then(|outer| in_frame.get(&outer)) {
            frames.entry(sets.find(body)).or_default().push(frame);
        }
    }
    let mut links: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, link) in problem.links.iter().enumerate() {
        links
            .entry(sets.find(link.tail.body))
            .or_default()
            .push(index);
    }
    let part = |(root, bodies): (usize, Vec<usize>)| {
        let frames = frames.remove(&root).unwrap_or_default();
        let links = links.remove(&root).unwrap_or_default();
        Part {
            problem: extract(problem, (&bodies, &frames, &links)),
            bodies,
            frames,
            links,
        }
    };
    bodies.into_iter().map(part).collect()
}

fn extract(problem: &Problem, (bodies, frames, links): (&[usize], &[usize], &[usize])) -> Problem {
    let number = |items: &[usize]| -> BTreeMap<usize, usize> {
        items
            .iter()
            .enumerate()
            .map(|(new, &old)| (old, new))
            .collect()
    };
    let (body_number, frame_number) = (number(bodies), number(frames));
    let frame_of = |frame: Option<usize>| frame.and_then(|frame| frame_number.get(&frame).copied());
    let end = |end: &End| End {
        body: body_number[&end.body],
        clip: frame_of(end.clip),
        ..end.clone()
    };
    let group = |group: &Group| {
        let bodies: Vec<usize> = group
            .bodies
            .iter()
            .filter_map(|body| body_number.get(body).copied())
            .collect();
        (!bodies.is_empty()).then_some(Group {
            kind: group.kind,
            bodies,
        })
    };
    Problem {
        spacing: problem.spacing,
        bodies: bodies
            .iter()
            .map(|&body| crate::problem::Body {
                frame: frame_of(problem.bodies[body].frame),
                ..problem.bodies[body].clone()
            })
            .collect(),
        frames: frames
            .iter()
            .map(|&frame| crate::problem::Frame {
                parent: frame_of(problem.frames[frame].parent),
                ..problem.frames[frame].clone()
            })
            .collect(),
        links: links
            .iter()
            .map(|&link| {
                let link = &problem.links[link];
                Link {
                    tail: end(&link.tail),
                    head: end(&link.head),
                    ..link.clone()
                }
            })
            .collect(),
        groups: problem.groups.iter().filter_map(group).collect(),
    }
}

/// Collects the placements of the parts under the numbers of the whole.
struct Gathered {
    centres: Vec<Point>,
    frames: Vec<Rect>,
    titles: Vec<Rect>,
    edges: Vec<Option<PlacedEdge>>,
}

impl Gathered {
    fn new(problem: &Problem) -> Self {
        Self {
            centres: vec![Point::default(); problem.bodies.len()],
            frames: vec![Rect::default(); problem.frames.len()],
            titles: vec![Rect::default(); problem.frames.len()],
            edges: vec![None; problem.links.len()],
        }
    }

    fn add(&mut self, part: &Part, placement: Placement) {
        part.bodies
            .iter()
            .zip(placement.centres)
            .for_each(|(&body, centre)| self.centres[body] = centre);
        part.frames
            .iter()
            .zip(placement.frames)
            .for_each(|(&frame, rect)| self.frames[frame] = rect);
        part.frames
            .iter()
            .zip(placement.titles)
            .for_each(|(&frame, title)| self.titles[frame] = title);
        part.links
            .iter()
            .zip(placement.edges)
            .for_each(|(&link, edge)| self.edges[link] = Some(edge));
    }

    fn finish(self) -> Placement {
        Placement {
            centres: self.centres,
            frames: self.frames,
            titles: self.titles,
            edges: self.edges.into_iter().flatten().collect(),
        }
    }
}
