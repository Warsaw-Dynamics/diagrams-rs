//! Where the rows and columns of a table are.
//! Translated from PlantUML MIT salt.*. Copyright 2009-2024 Arnaud Roques.
use super::{
    measure::Size,
    syntax::{Border, Table},
};
use std::collections::BTreeSet;

/// What a cell adds to its widget in both directions.
const CELL_MARGIN: f64 = 2.;

/// The place of a cell in rows and columns.
#[derive(Clone, Copy, Debug)]
pub(super) struct Span {
    pub row: usize,
    pub first: usize,
    pub last: usize,
}

pub(super) struct Grid {
    pub rows: Vec<f64>,
    pub columns: Vec<f64>,
    pub spans: Vec<Span>,
}

/// A line of the border: from one point to another, both in rows and columns.
pub(super) type Edge = [(usize, usize); 2];

impl Grid {
    /// Makes room for widgets of `sizes`, those over fewer columns first.
    pub fn fit(table: &Table, sizes: &[Size], title_height: f64) -> Self {
        let spans: Vec<Span> = table
            .cells
            .iter()
            .map(|cell| Span {
                row: cell.row,
                first: cell.first_column,
                last: cell.last_column,
            })
            .collect();
        let mut cells: Vec<(Span, Size)> =
            spans.iter().copied().zip(sizes.iter().copied()).collect();
        cells.sort_by_key(|(span, _)| (span.last - span.first, span.first));
        let columns = cells
            .iter()
            .map(|(span, size)| (span.first..span.last + 1, size.width));
        let columns = stretch(0., table.columns(), columns);
        cells.sort_by_key(|(span, _)| span.row);
        let rows = cells.iter().map(|(span, size)| {
            let title = if span.row == 0 { title_height / 2. } else { 0. };
            (span.row..span.row + 1, size.height + title)
        });
        Self {
            rows: stretch(title_height / 2., table.rows(), rows),
            columns,
            spans,
        }
    }

    pub fn size(&self) -> Size {
        let end = |edges: &[f64]| edges.last().copied().unwrap_or(0.);
        Size::new(end(&self.columns), end(&self.rows))
    }

    /// The lines `border` draws, one for each side of a cell.
    pub fn edges(&self, border: Border) -> Vec<Edge> {
        let (rows, columns) = (self.rows.len() - 1, self.columns.len() - 1);
        let outline = |across: usize, along: usize| {
            [0, across]
                .into_iter()
                .flat_map(move |line| (0..along).map(move |step| (line, step)))
        };
        let is_closed = matches!(border, Border::Outside | Border::Titled | Border::All);
        let mut across: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut down: BTreeSet<(usize, usize)> = BTreeSet::new();
        if is_closed {
            across.extend(outline(rows, columns));
            down.extend(outline(columns, rows));
        }
        for span in &self.spans {
            if matches!(border, Border::Horizontal | Border::All) {
                let steps = (span.first..=span.last)
                    .flat_map(|column| [(span.row, column), (span.row + 1, column)]);
                across.extend(steps);
            }
            if matches!(border, Border::Vertical | Border::All) {
                down.extend([(span.first, span.row), (span.last + 1, span.row)]);
            }
        }
        let across = across
            .into_iter()
            .map(|(row, step)| [(row, step), (row, step + 1)]);
        let down = down
            .into_iter()
            .map(|(column, step)| [(step, column), (step + 1, column)]);
        across.chain(down).collect()
    }
}

/// Places `count` strips from `start` on, each group of strips at least as wide as asked.
fn stretch(
    start: f64,
    count: usize,
    wanted: impl Iterator<Item = (std::ops::Range<usize>, f64)>,
) -> Vec<f64> {
    let mut edges = vec![start; count + 1];
    for (strips, size) in wanted {
        let missing = size + CELL_MARGIN - (edges[strips.end] - edges[strips.start]);
        if missing > 0. {
            edges[strips.end..]
                .iter_mut()
                .for_each(|edge| *edge += missing);
        }
    }
    edges
}
