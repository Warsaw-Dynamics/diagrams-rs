//! Ranks clusters one by one, the inner ones first: a finished cluster moves as one piece in what lies around it.
//!
//! This makes clusters compact, at the price that an edge between two of them may point upwards.

use crate::LayoutError;
use crate::graph::Ranking;
use crate::problem::{Group, Problem};
use crate::ranking::{PieceLink, rank_pieces};
use crate::simplex::Arc;
use crate::watch::Watch;

/// The rank of every node, from 0; `None` where a rank group reaches across the border of a cluster, so that the
/// clusters cannot be ranked apart.
pub(crate) fn rank_apart(
    problem: &Problem,
    watch: Watch,
) -> Result<Option<Vec<usize>>, LayoutError> {
    let homes: Vec<Option<usize>> = problem
        .groups
        .iter()
        .map(|group| find_home(problem, group))
        .collect();
    let is_split = |(group, home): (&Group, &Option<usize>)| {
        group
            .bodies
            .iter()
            .any(|&body| problem.bodies[body].frame != *home)
    };
    if problem.groups.iter().zip(&homes).any(is_split) {
        return Ok(None);
    }
    let mut pieces = Pieces::new(problem.bodies.len());
    let depth = |frame: usize| problem.lineage(Some(frame)).count();
    let mut inner_first: Vec<usize> = (0..problem.frames.len()).collect();
    inner_first.sort_by_key(|&frame| std::cmp::Reverse(depth(frame)));
    for home in inner_first.into_iter().map(Some).chain([None]) {
        let groups = problem
            .groups
            .iter()
            .zip(&homes)
            .filter(|(_, own)| **own == home);
        let part = Part {
            home,
            groups: groups.map(|(group, _)| group).collect(),
        };
        pieces = pieces.join(problem, &part, watch)?;
    }
    let first = pieces.offsets.iter().min().copied().unwrap_or(0);
    let ranks = pieces
        .offsets
        .iter()
        .map(|&offset| usize::try_from(offset - first).unwrap_or(0));
    Ok(Some(ranks.collect()))
}

/// The innermost frame around all nodes of a group.
fn find_home(problem: &Problem, group: &Group) -> Option<usize> {
    let first = problem.bodies[*group.bodies.first()?].frame;
    let holds_all = |frame: &usize| {
        let mut bodies = group.bodies.iter();
        bodies.all(|&body| {
            problem
                .lineage(problem.bodies[body].frame)
                .any(|around| around == *frame)
        })
    };
    problem.lineage(first).find(holds_all)
}

/// A frame, or the whole graph, with the rank groups directly in it.
struct Part<'a> {
    home: Option<usize>,
    groups: Vec<&'a Group>,
}

/// Nodes whose ranks are fixed relative to each other.
struct Pieces {
    /// The piece of every node, named after one of its nodes.
    of: Vec<usize>,
    /// The rank of every node within its piece.
    offsets: Vec<i64>,
}

impl Pieces {
    fn new(count: usize) -> Self {
        Self {
            of: (0..count).collect(),
            offsets: vec![0; count],
        }
    }

    /// Ranks the pieces of a part and makes them one.
    fn join(self, problem: &Problem, part: &Part, watch: Watch) -> Result<Self, LayoutError> {
        let is_inside: Vec<bool> = (0..self.of.len())
            .map(|body| part.holds(problem, body))
            .collect();
        let Some(leader) = is_inside.iter().position(|&is_inside| is_inside) else {
            return Ok(self);
        };
        let mut numbers = vec![None; self.of.len()];
        let mut count = 0;
        for body in (0..self.of.len()).filter(|&body| is_inside[body]) {
            if numbers[self.of[body]].is_none() {
                numbers[self.of[body]] = Some(count);
                count += 1;
            }
        }
        let number = |body: usize| numbers[self.of[body]].filter(|_| is_inside[body]);
        let groups = part.groups.iter().map(|group| Group {
            kind: group.kind,
            bodies: group
                .bodies
                .iter()
                .filter_map(|&body| number(body))
                .collect(),
        });
        let groups: Vec<Group> = groups.collect();
        let ranks = rank_pieces(count, (&groups, &self.links(problem, &number)), watch)?;
        let moved = |body: usize| match number(body) {
            Some(piece) => (leader, self.offsets[body] + ranks[piece] as i64),
            None => (self.of[body], self.offsets[body]),
        };
        let (of, offsets) = (0..self.of.len()).map(moved).unzip();
        Ok(Self { of, offsets })
    }

    /// The links between the numbered pieces.
    fn links(&self, problem: &Problem, number: &dyn Fn(usize) -> Option<usize>) -> Vec<PieceLink> {
        let constrained = problem
            .links
            .iter()
            .filter(|link| link.ranking == Ranking::Constrained);
        let between = constrained.filter_map(|link| {
            let (from, to) = (number(link.tail.body)?, number(link.head.body)?);
            let drop = self.offsets[link.tail.body] - self.offsets[link.head.body];
            (from != to).then_some(PieceLink {
                arc: Arc {
                    from,
                    to,
                    length: link.min_length + drop,
                    weight: link.weight,
                },
                turned_length: link.min_length - drop,
            })
        });
        between.collect()
    }
}

impl Part<'_> {
    fn holds(&self, problem: &Problem, body: usize) -> bool {
        self.home.is_none_or(|home| {
            problem
                .lineage(problem.bodies[body].frame)
                .any(|frame| frame == home)
        })
    }
}
