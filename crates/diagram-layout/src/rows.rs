//! The ordered ranks with the borders of frames between the vertices.

use crate::layers::Layers;
use crate::ordering::Order;
use crate::problem::Problem;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Slot {
    Vertex(usize),
    /// Left border of a frame.
    Open(usize),
    /// Right border of a frame.
    Close(usize),
}

pub(crate) struct Rows {
    pub(crate) slots: Vec<Vec<Slot>>,
    /// Position of each vertex in its row.
    pub(crate) at: Vec<usize>,
}

impl Rows {
    pub(crate) fn new(problem: &Problem, layers: &Layers, order: &Order) -> Self {
        let path = |vertex: usize| {
            let mut frames: Vec<usize> = problem.lineage(layers.vertices[vertex].frame).collect();
            frames.reverse();
            frames
        };
        let slots: Vec<Vec<Slot>> = order
            .ranks
            .iter()
            .map(|rank| add_borders(rank, path))
            .collect();
        let mut at = vec![0; layers.vertices.len()];
        for row in &slots {
            for (index, slot) in row.iter().enumerate() {
                if let Slot::Vertex(vertex) = slot {
                    at[*vertex] = index;
                }
            }
        }
        Self { slots, at }
    }
}

fn add_borders(rank: &[usize], path: impl Fn(usize) -> Vec<usize>) -> Vec<Slot> {
    let mut row = Vec::with_capacity(rank.len());
    let mut open: Vec<usize> = Vec::new();
    for &vertex in rank {
        let path = path(vertex);
        let shared = open.iter().zip(&path).take_while(|(a, b)| a == b).count();
        row.extend(open.drain(shared..).rev().map(Slot::Close));
        row.extend(path[shared..].iter().copied().map(Slot::Open));
        row.push(Slot::Vertex(vertex));
        open = path;
    }
    row.extend(open.into_iter().rev().map(Slot::Close));
    row
}
