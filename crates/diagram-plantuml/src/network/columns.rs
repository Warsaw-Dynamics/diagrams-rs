//! Finds a column for every server. Follows PlantUML MIT nwdiag.next.NPlayField and
//! nwdiag.next.NTetris. Copyright 2009-2024 Arnaud Roques.
use super::build::{Bar, Diagram};
use crate::{RenderError, budget::Budget};

/// Something that covers rows and columns.
#[derive(Clone, Copy, Debug)]
struct Piece {
    rows: (usize, usize),
    width: usize,
}

/// The column of every bar that has a place.
pub(super) fn arrange(
    diagram: &Diagram,
    budget: &mut Budget,
) -> Result<Vec<Option<usize>>, RenderError> {
    let mut boxes: Vec<Vec<usize>> = diagram.order.iter().map(|bar| vec![*bar]).collect();
    for group in &diagram.groups {
        let mut members: Vec<usize> = group.members.clone();
        members.sort_unstable();
        let mut bars: Vec<usize> = Vec::new();
        for server in members {
            let bar = diagram.servers[server].bar;
            if !bars.contains(&bar) {
                bars.push(bar);
            }
        }
        budget.charge(bars.len() * boxes.len())?;
        for held in &mut boxes {
            held.retain(|bar| !bars.contains(bar));
        }
        boxes.retain(|held| !held.is_empty());
        if !bars.is_empty() {
            boxes.push(bars);
        }
    }
    let mut insides = Vec::with_capacity(boxes.len());
    let mut pieces = Vec::with_capacity(boxes.len());
    for bars in &boxes {
        let bars: Vec<Piece> = bars
            .iter()
            .map(|bar| {
                let Bar(rows) = diagram.bars[*bar];
                Piece {
                    rows: rows.unwrap_or_default(),
                    width: 1,
                }
            })
            .collect();
        let places = pack(&bars, budget)?;
        let first = bars.iter().map(|piece| piece.rows.0).min();
        let last = bars.iter().map(|piece| piece.rows.1).max();
        pieces.push(Piece {
            rows: (first.unwrap_or_default(), last.unwrap_or_default()),
            width: places.iter().max().map_or(1, |place| place + 1),
        });
        insides.push(places);
    }
    let mut columns = vec![None; diagram.bars.len()];
    let places = pack(&pieces, budget)?;
    for ((bars, inside), left) in boxes.iter().zip(&insides).zip(places) {
        for (bar, place) in bars.iter().zip(inside) {
            columns[*bar] = Some(left + place);
        }
    }
    Ok(columns)
}

/// Moves every piece as far left as the ones before it let it.
fn pack(pieces: &[Piece], budget: &mut Budget) -> Result<Vec<usize>, RenderError> {
    let mut places: Vec<usize> = Vec::with_capacity(pieces.len());
    for piece in pieces {
        budget.charge(places.len() + 1)?;
        let mut taken: Vec<(usize, usize)> = pieces
            .iter()
            .zip(&places)
            .filter(|(other, _)| other.rows.0 <= piece.rows.1 && piece.rows.0 <= other.rows.1)
            .map(|(other, place)| (*place, place + other.width))
            .collect();
        taken.sort_unstable();
        let place = taken.iter().fold(0, |place, (from, to)| {
            if place + piece.width <= *from {
                place
            } else {
                place.max(*to)
            }
        });
        places.push(place);
    }
    Ok(places)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RenderOptions;

    #[test]
    fn should_fill_the_gaps_that_are_wide_enough() {
        // given
        let piece = |rows, width| Piece { rows, width };
        let pieces = [
            piece((0, 0), 1),
            piece((0, 2), 1),
            piece((2, 2), 2),
            piece((2, 2), 1),
            piece((1, 1), 1),
        ];
        // when
        let places = pack(&pieces, &mut Budget::new(&RenderOptions::default())).unwrap();
        // then
        assert_eq!(places, [0, 1, 2, 0, 0]);
    }
}
