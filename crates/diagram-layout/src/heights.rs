//! Vertical positions of the ranks and the frames around them.

use crate::flats::{Flat, Tracks};
use crate::layers::Layers;
use crate::problem::Problem;

/// Least space between a frame and what lies in the next rank.
const FRAME_GAP: f64 = 8.0;

/// Horizontal stripes of one rank, as y coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Band {
    pub(crate) centre: f64,
    /// Top and bottom of the nodes.
    pub(crate) nodes: (f64, f64),
    /// Top and bottom including arcs and the frames that begin or end here.
    pub(crate) all: (f64, f64),
}

pub(crate) struct Heights {
    pub(crate) bands: Vec<Band>,
    /// Top and bottom of every frame.
    pub(crate) frames: Vec<(f64, f64)>,
}

/// Stacks the ranks. `lanes` is the least free height between every two ranks, for the lines that run there.
pub(crate) fn stack_ranks(
    problem: &Problem,
    (layers, lanes): (&Layers, &[f64]),
    (flats, tracks): (&[Flat], &Tracks),
) -> Heights {
    let mut reach = FrameReach::new(problem, layers, (flats, tracks));
    let (up, down) = layers.measure_ranks();
    // growing one frame can only lengthen the others, so a round per nesting depth is enough
    for _ in 0..=problem.frames.len().min(8) {
        let heights = reach.stack((layers, lanes), (&up, &down), tracks);
        if reach.grow(problem, &heights) == 0 {
            return heights;
        }
        reach.settle(problem, layers);
    }
    reach.stack((layers, lanes), (&up, &down), tracks)
}

/// How far frames reach beyond the centres of their first and last rank.
struct FrameReach {
    /// Reach of the members alone.
    members: Vec<(f64, f64)>,
    /// Extra height for a label that is longer than the frame.
    extra: Vec<f64>,
    reach: Vec<(f64, f64)>,
    /// Frames with the inner ones first.
    inner_first: Vec<usize>,
}

impl FrameReach {
    fn new(problem: &Problem, layers: &Layers, (flats, tracks): (&[Flat], &Tracks)) -> Self {
        let mut members = vec![(0.0_f64, 0.0_f64); problem.frames.len()];
        let mut include = |(vertex, frame): (usize, usize), (up, down): (f64, f64)| {
            let rank = layers.vertices[vertex].rank;
            if layers.spans[frame].0 == rank {
                members[frame].0 = members[frame].0.max(up);
            }
            if layers.spans[frame].1 == rank {
                members[frame].1 = members[frame].1.max(down);
            }
        };
        for (index, vertex) in layers.vertices.iter().enumerate() {
            for frame in problem.lineage(vertex.frame) {
                include((index, frame), (vertex.extent.top, vertex.extent.bottom));
            }
        }
        for flat in flats {
            let (left, right) = flat.ends;
            let others: Vec<usize> = problem.lineage(problem.bodies[right].frame).collect();
            for frame in problem
                .lineage(problem.bodies[left].frame)
                .filter(|frame| others.contains(frame))
            {
                include(
                    (left, frame),
                    (tracks.above[flat.rank], tracks.below[flat.rank]),
                );
            }
        }
        let depth = |frame: usize| problem.lineage(Some(frame)).count();
        let mut inner_first: Vec<usize> = (0..problem.frames.len()).collect();
        inner_first.sort_by_key(|&frame| std::cmp::Reverse(depth(frame)));
        let extra = vec![0.0; problem.frames.len()];
        let mut reach = Self {
            members,
            extra,
            reach: Vec::new(),
            inner_first,
        };
        reach.settle(problem, layers);
        reach
    }

    fn settle(&mut self, problem: &Problem, layers: &Layers) {
        let mut reach = self.members.clone();
        for &frame in &self.inner_first {
            let inset = problem.frames[frame].inset;
            let half = self.extra[frame] / 2.0;
            reach[frame] = (
                reach[frame].0 + inset.top + half,
                reach[frame].1 + inset.bottom + half,
            );
            let Some(parent) = problem.frames[frame].parent else {
                continue;
            };
            let (own, outer) = (layers.spans[frame], layers.spans[parent]);
            if own.0 == outer.0 {
                reach[parent].0 = reach[parent].0.max(reach[frame].0);
            }
            if own.1 == outer.1 {
                reach[parent].1 = reach[parent].1.max(reach[frame].1);
            }
        }
        self.reach = reach;
    }

    fn stack(
        &self,
        (layers, lanes): (&Layers, &[f64]),
        (up, down): (&[f64], &[f64]),
        tracks: &Tracks,
    ) -> Heights {
        let mut top = tracks.above.clone();
        let mut bottom = tracks.below.clone();
        for (&(first, last), &(above, below)) in layers.spans.iter().zip(&self.reach) {
            top[first] = top[first].max(above);
            bottom[last] = bottom[last].max(below);
        }
        let mut centre = 0.0;
        let mut bands = Vec::with_capacity(layers.rank_count);
        for rank in 0..layers.rank_count {
            if rank > 0 {
                let plain = down[rank - 1] + layers.gaps[rank - 1] + up[rank];
                centre += plain.max(bottom[rank - 1] + lanes[rank - 1].max(FRAME_GAP) + top[rank]);
            }
            bands.push(Band {
                centre,
                nodes: (centre - up[rank], centre + down[rank]),
                all: (centre - top[rank], centre + bottom[rank]),
            });
        }
        let span = |(&(first, last), &(above, below)): (&(usize, usize), &(f64, f64))| {
            (bands[first].centre - above, bands[last].centre + below)
        };
        let frames = layers.spans.iter().zip(&self.reach).map(span).collect();
        Heights { bands, frames }
    }

    /// Makes room for labels longer than their frames and returns how many frames grew.
    fn grow(&mut self, problem: &Problem, heights: &Heights) -> usize {
        let mut grown = 0;
        for (frame, &(top, bottom)) in heights.frames.iter().enumerate() {
            let missing = problem.frames[frame].least.y - (bottom - top);
            if missing > 1e-6 {
                self.extra[frame] += missing;
                grown += 1;
            }
        }
        grown
    }
}
