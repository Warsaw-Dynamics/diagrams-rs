//! Horizontal positions by network simplex on an auxiliary graph (Gansner et al. 1993, section 4). Before that, the
//! inner parts of long edges are merged into vertical lines wherever they do not cross each other, as Brandes and
//! Köpf (2001) do, which keeps them straight and the graph small.

use std::collections::BTreeMap;
use std::ops::{Bound, RangeInclusive};

use crate::LayoutError;
use crate::centring::{Grid, SNAP_DISTANCE, centre_nodes};
use crate::flats::{Flat, direct_room};
use crate::layers::{Layers, VertexKind};
use crate::problem::Problem;
use crate::rows::{Rows, Slot};
use crate::sets::Sets;
use crate::simplex::{Arc, Network, Slack, longest_paths, solve};
use crate::watch::Watch;

/// Steps per point; network simplex works on integers.
const STEPS: f64 = 8.0;
/// Shorter ranges are not worth centring in: that would turn vertical edges into slightly tilted ones.
const LEAST_CENTRED: i64 = (SNAP_DISTANCE * STEPS) as i64;
/// Pull of the two sides of a frame on each other.
const FRAME_WEIGHT: i64 = 2;

pub(crate) struct Columns {
    /// Position of every vertex.
    pub(crate) xs: Vec<f64>,
    /// Left and right border of every frame.
    pub(crate) borders: Vec<(f64, f64)>,
}

pub(crate) fn place_columns(
    problem: &Problem,
    (layers, rows, flats): (&Layers, &Rows, &[Flat]),
    watch: Watch,
) -> Result<Columns, LayoutError> {
    let lines = Lines::new(problem, layers, rows);
    let placer = Placer {
        problem,
        layers,
        rows,
        lines,
    };
    let network = placer.network(flats);
    let solved = solve(
        &network,
        (longest_paths(&network), Slack::Centre(LEAST_CENTRED)),
        watch,
    )?;
    let mut has_flat = vec![false; layers.vertices.len()];
    for flat in flats {
        (has_flat[flat.ends.0], has_flat[flat.ends.1]) = (true, true);
    }
    let mut board = Board {
        placer: &placer,
        positions: solved,
    };
    centre_nodes(layers, &|vertex| !has_flat[vertex], &mut board);
    let position = |slot: Slot| board.positions[placer.lines.of(slot)] as f64 / STEPS;
    Ok(Columns {
        xs: (0..layers.vertices.len())
            .map(|vertex| position(Slot::Vertex(vertex)))
            .collect(),
        borders: (0..problem.frames.len())
            .map(|frame| (position(Slot::Open(frame)), position(Slot::Close(frame))))
            .collect(),
    })
}

/// Vertical lines, each shared by the slots with one position: a border, a straight part of an edge or a vertex.
struct Lines {
    /// Line of every vertex, then of the two borders of every frame.
    line: Vec<usize>,
    first_border: usize,
    count: usize,
}

impl Lines {
    fn new(problem: &Problem, layers: &Layers, rows: &Rows) -> Self {
        let first_border = layers.vertices.len();
        let mut sets = Sets::new(first_border + 2 * problem.frames.len());
        let mut uprights: Vec<BTreeMap<usize, usize>> = rows
            .slots
            .windows(2)
            .map(|pair| border_uprights(&pair[0], &pair[1]))
            .collect();
        let mut chains: Vec<&[usize]> = layers
            .chains
            .iter()
            .map(|chain| chain.vertices.as_slice())
            .collect();
        chains.sort_by_key(|chain| std::cmp::Reverse(chain.len()));
        let inner = chains.into_iter().map(|chain| &chain[1..chain.len() - 1]);
        for pair in inner.flat_map(|bends| bends.windows(2)) {
            let upright = (rows.at[pair[0]], rows.at[pair[1]]);
            let accepted = &mut uprights[layers.vertices[pair[0]].rank];
            if fits_between(accepted, upright) {
                accepted.insert(upright.0, upright.1);
                sets.join(pair[0], pair[1]);
            }
        }
        let mut line = Vec::new();
        let mut count = 0;
        for slot in 0..first_border + 2 * problem.frames.len() {
            // a set's leader is its smallest member, so it has its number already
            let leader = sets.find(slot);
            line.push(if leader == slot { count } else { line[leader] });
            count += usize::from(leader == slot);
        }
        Self {
            line,
            first_border,
            count,
        }
    }

    fn of(&self, slot: Slot) -> usize {
        match slot {
            Slot::Vertex(vertex) => self.line[vertex],
            Slot::Open(frame) => self.line[self.first_border + 2 * frame],
            Slot::Close(frame) => self.line[self.first_border + 2 * frame + 1],
        }
    }
}

/// Positions in two neighbouring rows of the borders that both have.
fn border_uprights(above: &[Slot], below: &[Slot]) -> BTreeMap<usize, usize> {
    let borders = |row: &[Slot]| -> BTreeMap<(usize, bool), usize> {
        let key = |(index, slot): (usize, &Slot)| match *slot {
            Slot::Vertex(_) => None,
            Slot::Open(frame) => Some(((frame, false), index)),
            Slot::Close(frame) => Some(((frame, true), index)),
        };
        row.iter().enumerate().filter_map(key).collect()
    };
    let below = borders(below);
    borders(above)
        .iter()
        .filter_map(|(key, &upper)| below.get(key).map(|&lower| (upper, lower)))
        .collect()
}

fn fits_between(accepted: &BTreeMap<usize, usize>, (upper, lower): (usize, usize)) -> bool {
    let left = accepted.range(..upper).next_back();
    let right = accepted
        .range((Bound::Excluded(upper), Bound::Unbounded))
        .next();
    left.is_none_or(|(_, &other)| other < lower) && right.is_none_or(|(_, &other)| lower < other)
}

/// Solved positions of all lines.
struct Board<'a> {
    placer: &'a Placer<'a>,
    positions: Vec<i64>,
}

impl Grid for Board<'_> {
    fn position(&self, vertex: usize) -> i64 {
        self.positions[self.placer.lines.of(Slot::Vertex(vertex))]
    }

    fn range(&self, vertex: usize) -> RangeInclusive<i64> {
        let row = &self.placer.rows.slots[self.placer.layers.vertices[vertex].rank];
        let (at, own) = (self.placer.rows.at[vertex], Slot::Vertex(vertex));
        let place = |slot: Slot| self.positions[self.placer.lines.of(slot)];
        let left = at.checked_sub(1).map(|at| row[at]);
        let least = left.map(|left| place(left) + to_steps(self.placer.distance(left, own)));
        let most = row
            .get(at + 1)
            .map(|&right| place(right) - to_steps(self.placer.distance(own, right)));
        least.unwrap_or(i64::MIN)..=most.unwrap_or(i64::MAX)
    }

    fn place(&mut self, vertex: usize, position: i64) {
        let line = self.placer.lines.of(Slot::Vertex(vertex));
        self.positions[line] = position;
    }

    fn steps(&self, distance: f64) -> i64 {
        (distance * STEPS).round() as i64
    }
}

struct Placer<'a> {
    problem: &'a Problem,
    layers: &'a Layers,
    rows: &'a Rows,
    lines: Lines,
}

impl Placer<'_> {
    fn network(&self, flats: &[Flat]) -> Network {
        let mut arcs = self.separations(flats);
        arcs.extend(self.frame_arcs());
        arcs.extend(flats.iter().map(|flat| Arc {
            from: self.lines.of(Slot::Vertex(flat.ends.0)),
            to: self.lines.of(Slot::Vertex(flat.ends.1)),
            length: 0,
            weight: self.problem.links[flat.link].weight,
        }));
        let pulls = self.pulls();
        let count = self.lines.count + pulls.len();
        let numbered = (self.lines.count..count).zip(pulls);
        arcs.extend(numbered.flat_map(|(own, (pull, weight))| pull.arcs(own, weight)));
        Network { count, arcs }
    }

    /// Neighbours in a row keep their distance.
    fn separations(&self, flats: &[Flat]) -> Vec<Arc> {
        let mut lengths: BTreeMap<(usize, usize), i64> = BTreeMap::new();
        for pair in self.rows.slots.iter().flat_map(|row| row.windows(2)) {
            let ends = (self.lines.of(pair[0]), self.lines.of(pair[1]));
            let length = to_steps(self.distance(pair[0], pair[1]));
            let known = lengths.entry(ends).or_insert(length);
            *known = length.max(*known);
        }
        for flat in flats {
            if let Some(room) = direct_room(self.problem, flat) {
                let (left, right) = flat.ends;
                let extents = self.layers.vertices[left].extent.right
                    + self.layers.vertices[right].extent.left;
                let ends = (
                    self.lines.of(Slot::Vertex(left)),
                    self.lines.of(Slot::Vertex(right)),
                );
                let length = to_steps(extents + room);
                let known = lengths.entry(ends).or_insert(length);
                *known = length.max(*known);
            }
        }
        lengths
            .into_iter()
            .map(|((from, to), length)| Arc {
                from,
                to,
                length,
                weight: 0,
            })
            .collect()
    }

    fn distance(&self, left: Slot, right: Slot) -> f64 {
        let extent = |vertex: usize| self.layers.vertices[vertex].extent;
        let inset = |frame: usize| self.problem.frames[frame].inset;
        let apart = self.problem.spacing.node;
        match (left, right) {
            (Slot::Vertex(a), Slot::Vertex(b)) => {
                let is_body = |vertex: usize| self.layers.vertices[vertex].kind == VertexKind::Body;
                let apart = if is_body(a) && is_body(b) {
                    apart
                } else {
                    apart / 2.0
                };
                extent(a).right + apart + extent(b).left
            }
            (Slot::Open(frame), Slot::Vertex(vertex)) => inset(frame).left + extent(vertex).left,
            (Slot::Vertex(vertex), Slot::Close(frame)) => extent(vertex).right + inset(frame).right,
            (Slot::Vertex(vertex), Slot::Open(_)) => extent(vertex).right + apart,
            (Slot::Close(_), Slot::Vertex(vertex)) => apart + extent(vertex).left,
            (Slot::Open(outer), Slot::Open(_) | Slot::Close(_)) => inset(outer).left,
            (Slot::Close(_), Slot::Close(outer)) => inset(outer).right,
            (Slot::Close(_), Slot::Open(_)) => apart,
        }
    }

    fn frame_arcs(&self) -> Vec<Arc> {
        let arc = |frame: usize| Arc {
            from: self.lines.of(Slot::Open(frame)),
            to: self.lines.of(Slot::Close(frame)),
            length: to_steps(self.problem.frames[frame].least.x),
            weight: FRAME_WEIGHT,
        };
        (0..self.problem.frames.len()).map(arc).collect()
    }

    /// The segments that are not vertical yet, with parallel ones added up.
    fn pulls(&self) -> BTreeMap<Pull, i64> {
        let mut pulls = BTreeMap::new();
        for segment in self
            .layers
            .segments
            .iter()
            .filter(|segment| segment.weight > 0)
        {
            let (upper, lower) = (
                self.lines.of(Slot::Vertex(segment.upper)),
                self.lines.of(Slot::Vertex(segment.lower)),
            );
            if upper != lower {
                let shift = ((segment.upper_offset - segment.lower_offset) * STEPS).round() as i64;
                *pulls
                    .entry(Pull {
                        upper,
                        lower,
                        shift,
                    })
                    .or_insert(0) += segment.weight;
            }
        }
        pulls
    }
}

/// Asks for `upper + shift` close to `lower`.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Pull {
    upper: usize,
    lower: usize,
    shift: i64,
}

impl Pull {
    /// Two arcs from a vertex of its own, whose lengths add up to the distance.
    fn arcs(self, own: usize, weight: i64) -> [Arc; 2] {
        [
            Arc {
                from: own,
                to: self.upper,
                length: (-self.shift).max(0),
                weight,
            },
            Arc {
                from: own,
                to: self.lower,
                length: self.shift.max(0),
                weight,
            },
        ]
    }
}

fn to_steps(length: f64) -> i64 {
    (length * STEPS).ceil() as i64
}
