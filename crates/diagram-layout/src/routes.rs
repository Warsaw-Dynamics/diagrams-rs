//! Draws every edge once everything else has its place.

use std::collections::BTreeMap;

use crate::LayoutError;
use crate::attach::{Gate, Heading, SelfLoop, find_gate};
use crate::corridor::Plan;
use crate::curves::{
    Shape, find_shortest_path, is_curve_free, join_lines, reverse, round_corners, smooth_path,
    to_polyline, trim_start,
};
use crate::drawing::Path;
use crate::flats::{Flat, FlatShape, Tracks};
use crate::geometry::{Cubic, Point};
use crate::graph::{EdgeStyle, Outline, Side};
use crate::layers::{Chain, LABEL_GAP, VertexKind};
use crate::orthogonal::{Wiring, chain_gates};
use crate::problem::{Anchor, Body, End, Link};
use crate::watch::Watch;

/// Distance between the middles of parallel edges.
const PARALLEL_STEP: f64 = 14.0;
const CORNER_RADIUS: f64 = 10.0;

/// A drawn edge, from tail to head.
#[derive(Clone, Debug)]
pub(crate) struct Drawn {
    pub(crate) path: Path,
    pub(crate) label: Option<Point>,
}

pub(crate) struct Router<'a> {
    pub(crate) plan: &'a Plan<'a>,
    pub(crate) flats: (&'a [Flat], &'a Tracks),
    /// Present for the orthogonal style.
    pub(crate) wiring: Option<&'a Wiring>,
}

impl Router<'_> {
    /// All edges, in the order of the links.
    pub(crate) fn draw(&self, watch: Watch) -> Result<Vec<Drawn>, LayoutError> {
        let mut drawn: Vec<(usize, Drawn)> = Vec::with_capacity(self.plan.problem.links.len());
        for (index, bulge) in self.bulges().into_iter().enumerate() {
            let chain = &self.plan.layers.chains[index];
            drawn.push((chain.link, self.draw_chain(index, bulge)));
            if index.is_multiple_of(16) {
                watch.check()?;
            }
        }
        drawn.extend(
            (0..self.flats.0.len()).map(|index| (self.flats.0[index].link, self.draw_flat(index))),
        );
        drawn.extend(
            self.plan
                .layers
                .loops
                .iter()
                .map(|wrapped| (wrapped.link, self.draw_loop(wrapped))),
        );
        drawn.sort_by_key(|&(link, _)| link);
        Ok(drawn.into_iter().map(|(_, drawn)| drawn).collect())
    }

    fn style(&self) -> EdgeStyle {
        self.plan.problem.spacing.style
    }

    fn centre(&self, vertex: usize) -> Point {
        let rank = self.plan.layers.vertices[vertex].rank;
        Point::new(
            self.plan.columns.xs[vertex],
            self.plan.heights.bands[rank].centre,
        )
    }

    /// Sideways offsets that keep edges between the same places apart.
    fn bulges(&self) -> Vec<f64> {
        let chains = &self.plan.layers.chains;
        let is_alike =
            |chain: &Chain| chain.vertices.len() == 2 || self.style() == EdgeStyle::Straight;
        let key = |chain: &Chain| {
            let (upper, lower) = chain_gates(self.plan.problem, chain);
            let (first, last) = (chain.vertices[0], chain.vertices[chain.vertices.len() - 1]);
            (first, last, upper.at.x.to_bits(), lower.at.x.to_bits())
        };
        let mut groups: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for (index, chain) in chains
            .iter()
            .enumerate()
            .filter(|(_, chain)| is_alike(chain))
        {
            groups.entry(key(chain)).or_default().push(index);
        }
        let mut bulges = vec![0.0; chains.len()];
        for group in groups.values() {
            let middle = (group.len() - 1) as f64 / 2.0;
            group.iter().enumerate().for_each(|(place, &index)| {
                bulges[index] = (place as f64 - middle) * PARALLEL_STEP
            });
        }
        bulges
    }

    fn draw_chain(&self, index: usize, bulge: f64) -> Drawn {
        let chain = &self.plan.layers.chains[index];
        let gates = chain_gates(self.plan.problem, chain);
        let ends = (
            self.centre(chain.vertices[0]),
            self.centre(chain.vertices[chain.vertices.len() - 1]),
        );
        let down = match (self.style(), self.wiring) {
            (EdgeStyle::Straight, _) => self.draw_straight(chain, bulge),
            (EdgeStyle::Orthogonal, Some(wiring)) => self.draw_wire(
                (chain, ends),
                (&wiring.lanes[index], &wiring.tracks[index]),
                &gates,
            ),
            (style, _) => self.draw_free((chain, ends), (style, bulge), &gates),
        };
        let forward = match chain.heading {
            Heading::Down => down,
            Heading::Up => reverse(down),
        };
        let curves = self.trim(forward, chain.link);
        let label = self.chain_label(chain, &curves);
        let path = if self.style() == EdgeStyle::Splines {
            Path::Curve(curves)
        } else {
            to_polyline(&curves)
        };
        Drawn { path, label }
    }

    fn chain_label(&self, chain: &Chain, curves: &[Cubic]) -> Option<Point> {
        let size = self.plan.problem.links[chain.link].label?;
        let is_label =
            |vertex: &&usize| self.plan.layers.vertices[**vertex].kind == VertexKind::Label;
        let own = self.centre(*chain.vertices.iter().find(is_label)?);
        let at = if self.style() == EdgeStyle::Straight {
            cross_height(curves, own.y).unwrap_or(own)
        } else {
            own
        };
        let shift = LABEL_GAP + size.x / 2.0;
        Some(match self.plan.problem.spacing.label_side {
            Side::West => Point::new(at.x - shift, at.y),
            _ => Point::new(at.x + shift, at.y),
        })
    }

    fn draw_straight(&self, chain: &Chain, bulge: f64) -> Vec<Cubic> {
        let link = &self.plan.problem.links[chain.link];
        let at = |end: &End| {
            // a port that is hit exactly stays in place
            let shift = if end.anchor.side().is_some() {
                0.0
            } else {
                bulge
            };
            self.slide(end, shift)
        };
        let line = Cubic::line(at(&link.tail), at(&link.head));
        vec![if chain.heading == Heading::Down {
            line
        } else {
            line.reversed()
        }]
    }

    /// The anchor of an end moved sideways, less far where that would leave the outline.
    fn slide(&self, end: &End, shift: f64) -> Point {
        let shape = self.shape(end.body);
        let at = shape.centre + end.anchor.offset();
        let moved = [1.0, 0.75, 0.5, 0.25].map(|share| at + Point::new(shift * share, 0.0));
        moved
            .into_iter()
            .find(|&moved| shape.contains(moved))
            .unwrap_or(at)
    }

    /// A route through the free space, as a curve or as straight pieces.
    fn draw_free(
        &self,
        (chain, ends): (&Chain, (Point, Point)),
        (style, bulge): (EdgeStyle, f64),
        gates: &(Gate, Gate),
    ) -> Vec<Cubic> {
        let cells = self.plan.corridor(&chain.vertices, (&gates.0, &gates.1));
        let run = (ends.0 + gates.0.at, ends.1 + gates.1.at);
        let path = find_shortest_path(run, &cells);
        if style == EdgeStyle::Polyline {
            let middle = run.0.towards(run.1, 0.5) + Point::new(bulge, 0.0);
            let bent = vec![run.0, middle, run.1];
            let is_free = join_lines(&bent)
                .iter()
                .all(|line| is_curve_free(&cells, line));
            let path = if bulge != 0.0 && is_free { bent } else { path };
            return join_lines(&with_leads(&path, (ends, gates)));
        }
        let backward = gates.1.direction.map(|out| out.scaled(-1.0));
        let main =
            match bend(run, bulge).filter(|curve| bulge != 0.0 && is_curve_free(&cells, curve)) {
                Some(curve) => vec![curve],
                None => smooth_path(&path, (gates.0.direction, backward), &cells),
            };
        let lead = |(centre, gate): (Point, &Gate)| {
            let points: Vec<Point> = gate
                .lead
                .iter()
                .chain([&gate.at])
                .map(|&at| centre + at)
                .collect();
            if points.len() < 2 {
                Vec::new()
            } else {
                round_corners(&points, CORNER_RADIUS)
            }
        };
        [
            lead((ends.0, &gates.0)),
            main,
            reverse(lead((ends.1, &gates.1))),
        ]
        .concat()
    }

    fn draw_wire(
        &self,
        (chain, ends): (&Chain, (Point, Point)),
        (lanes, tracks): (&[f64], &[Option<usize>]),
        gates: &(Gate, Gate),
    ) -> Vec<Cubic> {
        let counts = self.wiring.map_or(&[][..], |wiring| &wiring.track_counts);
        let mut path = vec![Point::new(lanes[0], ends.0.y + gates.0.at.y)];
        for (step, track) in tracks.iter().enumerate() {
            let Some(track) = track else { continue };
            let rank = self.plan.layers.vertices[chain.vertices[step]].rank;
            let (top, bottom) = (
                self.plan.heights.bands[rank].all.1,
                self.plan.heights.bands[rank + 1].all.0,
            );
            let y = top + (bottom - top) * (track + 1) as f64 / (counts[rank] + 1) as f64;
            path.extend([Point::new(lanes[step], y), Point::new(lanes[step + 1], y)]);
        }
        path.push(Point::new(lanes[lanes.len() - 1], ends.1.y + gates.1.at.y));
        join_lines(&with_leads(&path, (ends, gates)))
    }

    fn draw_flat(&self, index: usize) -> Drawn {
        let flat = &self.flats.0[index];
        let link = &self.plan.problem.links[flat.link];
        let line = self.flats.1.lines[index];
        let curves = match flat.shape {
            FlatShape::Direct { .. } => self.draw_direct((&link.tail, &link.head), line),
            FlatShape::Above => self.draw_arc((&link.tail, &link.head), (Heading::Up, line), index),
            FlatShape::Below => {
                self.draw_arc((&link.tail, &link.head), (Heading::Down, line), index)
            }
        };
        let centre = Point::new(0.0, self.centre(link.tail.body).y);
        let label = self.flats.1.labels[index].map(|label| label + centre);
        let curves = self.trim(curves, flat.link);
        let path = if self.is_angular() {
            to_polyline(&curves)
        } else {
            Path::Curve(curves)
        };
        Drawn { path, label }
    }

    fn is_angular(&self) -> bool {
        matches!(self.style(), EdgeStyle::Orthogonal | EdgeStyle::Polyline)
    }

    fn draw_direct(&self, (tail, head): (&End, &End), bend: f64) -> Vec<Cubic> {
        let (from, to) = (
            self.centre(tail.body) + tail.anchor.offset(),
            self.centre(head.body) + head.anchor.offset(),
        );
        if self.is_angular() {
            return join_lines(&self.step_aside((tail, from), (head, to), bend));
        }
        let (half, lift) = (
            Point::new((to.x - from.x) / 2.0, 0.0),
            Point::new(0.0, bend * 4.0 / 3.0),
        );
        vec![Cubic {
            from,
            control_1: from + half + lift,
            control_2: to - half + lift,
            to,
        }]
    }

    /// Corners of a line between neighbours that runs `bend` beside the straight way.
    fn step_aside(
        &self,
        (tail, from): (&End, Point),
        (head, to): (&End, Point),
        bend: f64,
    ) -> Vec<Point> {
        const STEP: f64 = 6.0;
        if bend == 0.0 && from.y == to.y {
            return vec![from, to];
        }
        let way = (to.x - from.x).signum();
        let border = |end: &End| self.plan.problem.bodies[end.body].half.x + STEP;
        let out = self.centre(tail.body).x + way * border(tail);
        let back = self.centre(head.body).x - way * border(head);
        let y = f64::midpoint(from.y, to.y) + bend;
        vec![
            from,
            Point::new(out, from.y),
            Point::new(out, y),
            Point::new(back, y),
            Point::new(back, to.y),
            to,
        ]
    }

    fn draw_arc(
        &self,
        (tail, head): (&End, &End),
        (heading, line): (Heading, f64),
        index: usize,
    ) -> Vec<Cubic> {
        let y = self.centre(tail.body).y + line;
        let rise = |end: &End, other: &End| {
            let centre = self.centre(end.body);
            let gate = find_gate(&self.plan.problem.bodies[end.body], (end.anchor, heading));
            let mut points: Vec<Point> = gate.lead.iter().map(|&at| centre + at).collect();
            let start = match end.anchor {
                Anchor::Aim(_) | Anchor::Level(_) => {
                    let way = (self.centre(other.body).x - centre.x).signum();
                    let reach = self.plan.problem.bodies[end.body].half.x
                        * self.flats.1.lean(self.flats.0, (index, end.body));
                    self.slide(end, way * reach)
                }
                Anchor::Exact { .. } => centre + gate.at,
            };
            points.extend([start, Point::new(start.x, y)]);
            points
        };
        let mut points = rise(tail, head);
        points.extend(rise(head, tail).into_iter().rev());
        if self.is_angular() {
            join_lines(&points)
        } else {
            round_corners(&points, CORNER_RADIUS)
        }
    }

    fn draw_loop(&self, wrapped: &SelfLoop) -> Drawn {
        let centre = self.centre(self.plan.problem.links[wrapped.link].tail.body);
        let corners: Vec<Point> = wrapped
            .corners
            .iter()
            .map(|&corner| centre + corner)
            .collect();
        let label = wrapped.label.map(|label| centre + label);
        if self.style() == EdgeStyle::Orthogonal {
            return Drawn {
                path: to_polyline(&self.fit_loop(join_lines(&corners), wrapped.link)),
                label,
            };
        }
        Drawn {
            path: Path::Curve(self.fit_loop(round_corners(&corners, f64::INFINITY), wrapped.link)),
            label,
        }
    }

    fn fit_loop(&self, curves: Vec<Cubic>, link: usize) -> Vec<Cubic> {
        let link = &self.plan.problem.links[link];
        fit_loop(curves, (&self.shape(link.tail.body), link))
    }

    /// Cuts a route at the outlines of its nodes, or at the frames it stops at.
    fn trim(&self, curves: Vec<Cubic>, link: usize) -> Vec<Cubic> {
        let link = &self.plan.problem.links[link];
        reverse(self.trim_end(reverse(self.trim_end(curves, &link.tail)), &link.head))
    }

    fn trim_end(&self, curves: Vec<Cubic>, end: &End) -> Vec<Cubic> {
        if let Some(frame) = end.clip {
            let (left, right) = self.plan.columns.borders[frame];
            let (top, bottom) = self.plan.heights.frames[frame];
            let half = Point::new((right - left) / 2.0, (bottom - top) / 2.0);
            let centre = Point::new(left + half.x, top + half.y);
            return trim_start(
                curves,
                &Shape {
                    centre,
                    half,
                    outline: &Outline::Rectangle,
                },
            );
        }
        if end.anchor.side().is_some() {
            return curves;
        }
        trim_start(curves, &self.shape(end.body))
    }

    fn shape(&self, body: usize) -> Shape<'_> {
        let Body { half, outline, .. } = &self.plan.problem.bodies[body];
        Shape {
            centre: self.centre(body),
            half: *half,
            outline,
        }
    }
}

/// Extends the ends of a loop to an outline that is narrower than its box, then cuts them there.
pub(crate) fn fit_loop(curves: Vec<Cubic>, (shape, link): (&Shape, &Link)) -> Vec<Cubic> {
    let fit = |curves: Vec<Cubic>, anchor: Anchor| {
        if *shape.outline == Outline::Rectangle || anchor.side().is_some() {
            return curves;
        }
        let start = curves[0].from;
        let inner = Cubic::line(Point::new(shape.centre.x, start.y), start);
        trim_start(std::iter::once(inner).chain(curves).collect(), shape)
    };
    reverse(fit(
        reverse(fit(curves, link.tail.anchor)),
        link.head.anchor,
    ))
}

/// A curve between two points whose middle lies `bulge` to the side.
fn bend((from, to): (Point, Point), bulge: f64) -> Option<Cubic> {
    let line = Cubic::line(from, to);
    let shift = Point::new(bulge * 4.0 / 3.0, 0.0);
    Some(Cubic {
        control_1: line.control_1 + shift,
        control_2: line.control_2 + shift,
        ..line
    })
}

fn with_leads(path: &[Point], (ends, gates): ((Point, Point), &(Gate, Gate))) -> Vec<Point> {
    let lead = gates.0.lead.iter().map(|&at| ends.0 + at);
    let trail = gates.1.lead.iter().rev().map(|&at| ends.1 + at);
    lead.chain(path.iter().copied()).chain(trail).collect()
}

/// Where a straight route passes a height.
fn cross_height(curves: &[Cubic], y: f64) -> Option<Point> {
    let (from, to) = (curves[0].from, curves[curves.len() - 1].to);
    let share = (y - from.y) / (to.y - from.y);
    share
        .is_finite()
        .then(|| from.towards(to, share.clamp(0.0, 1.0)))
}
