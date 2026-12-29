//! Places boxes that grow from the rows of other boxes: each generation in a column of its own.
//! Based on PlantUML MIT HclParser, HclSource, JsonParser and others. Copyright 2009-2024 Arnaud Roques.
use super::{Link, linked::Linked};
use crate::{
    RenderError,
    budget::Budget,
    sketch::{Point, Rect},
};

/// Between two columns.
const COLUMN_GAP: f64 = 38.;
/// Between two boxes of a column.
const BOX_GAP: f64 = 17.;

/// A box that hangs on a row of an earlier box.
#[derive(Clone, Debug)]
pub(super) struct Hanging {
    pub width: f64,
    pub height: f64,
    /// The box, and the middle of the row in it.
    pub parent: Option<(usize, f64)>,
}

/// Where a box goes, and where its column starts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    x: f64,
    y: f64,
    column: f64,
}

/// Everything that hangs on a box, seen from its top: the reach up and down in every column.
#[derive(Clone, Debug, Default)]
struct Outline {
    reaches: Vec<(f64, f64)>,
}

/// The places of the boxes and the links to them; parents come before their children.
pub(super) fn place(boxes: &[Hanging], budget: &mut Budget) -> Result<Linked, RenderError> {
    let places = find_places(boxes, budget)?;
    let bounds = boxes.iter().zip(&places);
    let bounds: Vec<Rect> = bounds
        .map(|(item, place)| Rect {
            x: place.x,
            y: place.y,
            width: item.width,
            height: item.height,
        })
        .collect();
    let links = boxes.iter().enumerate().filter_map(|(index, item)| {
        let (parent, row) = item.parent?;
        let start = Point::new(bounds[parent].right(), bounds[parent].y + row);
        Some(link(start, (places[index].column, bounds[index])))
    });
    let links = links.collect();
    Ok(Linked { bounds, links })
}

/// To the left edge of `target`, past the other boxes of the column that starts at `column`.
fn link(start: Point, (column, target): (f64, Rect)) -> Link {
    const HEAD: f64 = 8.;
    let middle = target.y + target.height / 2.;
    let turn = Point::new(column - HEAD, middle);
    let reach = (turn.x - start.x) / 2.;
    let end = Point::new(target.x - HEAD, middle);
    let bend = [
        Point::new(start.x + reach, start.y),
        Point::new(turn.x - reach, turn.y),
        turn,
    ];
    Link {
        points: [start]
            .into_iter()
            .chain(bend)
            .chain([turn, end, end])
            .collect(),
        tip: Point::new(target.x, middle),
    }
}

fn find_places(boxes: &[Hanging], budget: &mut Budget) -> Result<Vec<Place>, RenderError> {
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); boxes.len()];
    let mut columns = vec![0; boxes.len()];
    for (index, item) in boxes.iter().enumerate() {
        if let Some((parent, _)) = item.parent {
            children[parent].push(index);
            columns[index] = columns[parent] + 1;
        }
    }
    let mut offsets = vec![0.; boxes.len()];
    let mut outlines: Vec<Outline> = vec![Outline::default(); boxes.len()];
    for index in (0..boxes.len()).rev() {
        let below: Vec<_> = children[index]
            .iter()
            .map(|child| std::mem::take(&mut outlines[*child]))
            .collect();
        let work: usize = below.iter().map(|outline| outline.reaches.len()).sum();
        budget.charge(work + 1)?;
        let (whole, places) = stack(&below);
        let rows = children[index].iter().zip(&places).map(|(child, top)| {
            let row = boxes[*child].parent.map_or(0., |(_, row)| row);
            top + boxes[*child].height / 2. - row
        });
        let top = find_median(rows.collect());
        for (child, place) in children[index].iter().zip(places) {
            offsets[*child] = place - top;
        }
        let behind = whole
            .reaches
            .iter()
            .map(|(from, to)| (from - top, to - top));
        outlines[index].reaches = [(0., boxes[index].height)]
            .into_iter()
            .chain(behind)
            .collect();
    }
    let lefts = place_columns(boxes, &columns);
    let root = outlines.first().map_or(0., |outline| {
        let tops = outline.reaches.iter().map(|(top, _)| *top);
        -tops.fold(0., f64::min)
    });
    let mut places: Vec<Place> = Vec::with_capacity(boxes.len());
    for (index, item) in boxes.iter().enumerate() {
        let (left, width) = lefts[columns[index]];
        let above = item.parent.map_or(root, |(parent, _)| places[parent].y);
        places.push(Place {
            x: left + (width - item.width) / 2.,
            y: above + offsets[index],
            column: left,
        });
    }
    Ok(places)
}

/// Moves each outline just below the ones before it.
fn stack(outlines: &[Outline]) -> (Outline, Vec<f64>) {
    let mut whole: Vec<(f64, f64)> = Vec::new();
    let mut places = Vec::with_capacity(outlines.len());
    for outline in outlines {
        let shared = whole.iter().zip(&outline.reaches);
        let top = shared
            .map(|((_, bottom), (top, _))| bottom + BOX_GAP - top)
            .fold(f64::NEG_INFINITY, f64::max);
        let top = if top.is_finite() { top } else { 0. };
        places.push(top);
        for (column, (from, to)) in outline.reaches.iter().enumerate() {
            match whole.get_mut(column) {
                Some(reach) => reach.1 = to + top,
                None => whole.push((from + top, to + top)),
            }
        }
    }
    (Outline { reaches: whole }, places)
}

fn find_median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    match values.len() {
        0 => 0.,
        count if count % 2 == 1 => values[middle],
        _ => f64::midpoint(values[middle - 1], values[middle]),
    }
}

/// The left edge and the width of every column.
fn place_columns(boxes: &[Hanging], columns: &[usize]) -> Vec<(f64, f64)> {
    let count = columns.iter().max().map_or(0, |last| last + 1);
    let mut widths = vec![0_f64; count];
    for (item, column) in boxes.iter().zip(columns) {
        widths[*column] = widths[*column].max(item.width);
    }
    let lefts = widths.iter().scan(0., |left, width| {
        let start = *left;
        *left += width + COLUMN_GAP;
        Some((start, *width))
    });
    lefts.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RenderOptions;

    fn hang(parent: Option<(usize, f64)>, height: f64) -> Hanging {
        Hanging {
            width: 10.,
            height,
            parent,
        }
    }

    #[test]
    fn should_keep_the_boxes_of_a_column_apart() {
        // given
        let boxes = [
            hang(None, 40.),
            hang(Some((0, 10.)), 100.),
            hang(Some((1, 50.)), 300.),
            hang(Some((0, 30.)), 20.),
            hang(Some((3, 10.)), 20.),
        ];
        // when
        let places = find_places(&boxes, &mut Budget::new(&RenderOptions::default())).unwrap();
        // then
        assert!(places.iter().all(|place| place.y >= 0.), "{places:?}");
        assert!(places[3].y >= places[1].y + 100. + BOX_GAP);
        assert!(places[4].y >= places[2].y + 300. + BOX_GAP);
        assert_eq!(places[2].x, 2. * (10. + COLUMN_GAP));
    }

    #[test]
    fn should_put_an_only_child_beside_its_row() {
        // given
        let boxes = [hang(None, 60.), hang(Some((0, 50.)), 20.)];
        // when
        let places = find_places(&boxes, &mut Budget::new(&RenderOptions::default())).unwrap();
        // then
        assert_eq!(places[0].y, 0.);
        assert_eq!((places[1].x, places[1].y), (10. + COLUMN_GAP, 40.));
    }
}
