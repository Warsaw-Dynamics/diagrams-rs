//! Puts elements without links into squares by links that nobody sees.
//! Follows PlantUML MIT CucaDiagram.applySingleStrategy, Magma and SquareMaker. Copyright 2009-2024 Arnaud Roques.
use crate::graphs::{
    model::{Diagram, End, Entity, Family, Kind, Link, LinkKind, Presence},
    names::naming_group,
};
use std::collections::{BTreeMap, HashSet};

/// Fewer than this need no square.
const FEWEST: usize = 3;

/// Elements without links in the same group.
struct Loose {
    group: Option<usize>,
    members: Vec<usize>,
}

/// Which way two neighbours of a square lie.
#[derive(Clone, Copy)]
enum Step {
    Right,
    Down,
}

/// Only classes, objects and the elements of descriptions are put into squares.
pub(super) fn tie_loose(diagram: Diagram) -> Diagram {
    if matches!(diagram.family, Family::State | Family::Activity) {
        return diagram;
    }
    let squares = find_loose(&diagram);
    let inside = squares.iter().flat_map(|square| {
        let members = &square.members;
        list_steps(members.len())
            .into_iter()
            .map(|(from, to, step)| tie(members[from], members[to], step))
    });
    let between = tie_squares(&diagram.entities, &squares);
    let links = inside.chain(between).collect::<Vec<_>>();
    Diagram {
        links: diagram.links.into_iter().chain(links).collect(),
        ..diagram
    }
}

/// By group, the whole diagram first.
fn find_loose(diagram: &Diagram) -> Vec<Loose> {
    let ends = diagram.links.iter();
    let linked: HashSet<_> = ends
        .flat_map(|link| [link.tail.entity, link.head.entity])
        .collect();
    let mut order: Vec<_> = (0..diagram.entities.len()).collect();
    order.sort_by_key(|index| diagram.entities[*index].serial);
    let mut members: BTreeMap<Option<usize>, Vec<usize>> = BTreeMap::new();
    for index in order {
        let entity = &diagram.entities[index];
        let is_leaf = entity.kind != Kind::Together && !entity.is_group();
        if is_leaf && !linked.contains(&index) {
            let group = naming_group(&diagram.entities, entity.parent);
            members.entry(group).or_default().push(index);
        }
    }
    let mut squares: Vec<_> = members
        .into_iter()
        .filter(|(_, members)| members.len() >= FEWEST)
        .map(|(group, members)| Loose { group, members })
        .collect();
    squares.sort_by_key(|square| square.group.map(|group| diagram.entities[group].serial));
    squares
}

/// Links the squares of groups that lie in the same group.
fn tie_squares(entities: &[Entity], squares: &[Loose]) -> Vec<Link> {
    let mut neighbours: BTreeMap<Option<(usize, usize)>, Vec<&Loose>> = BTreeMap::new();
    for square in squares {
        if let Some(group) = square.group {
            let around = naming_group(entities, entities[group].parent);
            let place = around.map(|around| (entities[around].serial, around));
            neighbours.entry(place).or_default().push(square);
        }
    }
    let rows = neighbours
        .values()
        .filter(|squares| squares.len() >= FEWEST);
    rows.flat_map(|squares| {
        let steps = list_steps(squares.len()).into_iter();
        steps.map(|(from, to, step)| {
            let (from, to) = (&squares[from].members, &squares[to].members);
            let width = measure_side(from.len());
            let corner = match step {
                Step::Right => width - 1,
                Step::Down => (from.len() - 1) / width * width,
            };
            tie(from[corner], to[0], step)
        })
    })
    .collect()
}

fn measure_side(count: usize) -> usize {
    (1..=count).find(|side| side * side >= count).unwrap_or(1)
}

/// The neighbours in a square of so many: rows from the left, joined at their starts.
fn list_steps(count: usize) -> Vec<(usize, usize, Step)> {
    let side = measure_side(count);
    (1..count)
        .map(|to| match to % side {
            0 => (to - side, to, Step::Down),
            _ => (to - 1, to, Step::Right),
        })
        .collect()
}

fn tie(from: usize, to: usize, step: Step) -> Link {
    let end = |entity| End {
        entity,
        ..End::default()
    };
    Link {
        kind: LinkKind::Unseen,
        presence: Presence::Invisible,
        length: match step {
            Step::Right => 1,
            Step::Down => 2,
        },
        ..Link::new(end(from), end(to), 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_fill_a_square_row_by_row() {
        // given
        let count = 7;
        // when
        let steps = list_steps(count);
        // then
        let down: Vec<_> = steps
            .iter()
            .filter(|(.., step)| matches!(step, Step::Down))
            .map(|(from, to, _)| (*from, *to))
            .collect();
        assert_eq!(steps.len(), 6);
        assert_eq!(down, [(0, 3), (3, 6)]);
    }
}
