//! Trees of `|_` lines.
//! Follows PlantUML MIT klimt.creole.atom.AtomTree, klimt.creole.legacy.StripeTree and salt.element.Skeleton2.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    Context, Look, MeasuredRun, Placed, RunStyle,
    pictures::{Art, measured},
};
use crate::{
    RenderError,
    creole::{self, Line},
    scene::{Path, Point, Rect, RectShape, Shape, Stroke, Style},
};

/// How far a level is to the right of the one above it.
const STEP: f64 = 8.;
/// Between a branch and its text, and above and below the tree.
const MARGIN: f64 = 2.;
const KNOT: f64 = 2.;

/// An item set before, at the height its branch leaves.
struct Knot {
    level: usize,
    y: f64,
}

impl Context<'_> {
    /// Items of a tree by their levels, which count from one, as lines of one width.
    pub(super) fn set_tree(
        &mut self,
        items: &[(usize, &Line)],
        look: &Look,
    ) -> Result<Vec<Placed>, RenderError> {
        let mut knots: Vec<Knot> = Vec::new();
        let mut lines: Vec<Placed> = Vec::new();
        let mut top = 0.;
        for (level, item) in items {
            self.budget.item()?;
            let mut cell = self.set_line(creole::pieces(item, &look.base), look)?;
            let height: f64 = cell.iter().map(|placed| placed.line.height).sum();
            let knot = Knot {
                level: *level,
                y: top + height / 2.,
            };
            let start = find_parent(&knots, *level).map_or(0., |parent| parent.y);
            let mut art = draw_branch(&knot, (start, top), &look.base);
            for placed in &mut cell {
                let shapes = std::mem::take(&mut art.shapes);
                let branch = Art { shapes, ..art };
                lead_with(placed, measured(branch, look.base.clone()));
            }
            lines.append(&mut cell);
            knots.push(knot);
            top += height;
        }
        Ok(join(lines))
    }
}

fn find_parent(knots: &[Knot], level: usize) -> Option<&Knot> {
    knots
        .iter()
        .rev()
        .find(|knot| knot.level == level || knot.level + 1 == level)
}

/// The branch to `knot` from the height `start`, in a line that begins at `top`.
fn draw_branch(knot: &Knot, (start, top): (f64, f64), style: &RunStyle) -> Art {
    let line = Stroke::solid(crate::scene::Color::from(style.font.color), 1.);
    let x = STEP * knot.level as f64;
    let y = knot.y - top;
    let bounds = Rect {
        x: x + STEP - 1.,
        y: y - 1.,
        width: KNOT,
        height: KNOT,
    };
    let draw_line =
        |points: [Point; 2]| Shape::Path(Path::polyline(&points, Style::stroked(line.clone())));
    Art {
        shapes: vec![
            Shape::Rect(RectShape {
                bounds,
                radius: 0.,
                style: Style::stroked(line.clone()),
            }),
            draw_line([Point::new(x, y), Point::new(x + STEP, y)]),
            draw_line([Point::new(x, start - top), Point::new(x, y)]),
        ],
        width: x + STEP + MARGIN,
        height: 0.,
    }
}

/// Puts a run whose shapes count from the top of the line before the others.
fn lead_with(placed: &mut Placed, mut run: MeasuredRun) {
    run.metrics.ascent = placed.line.baseline;
    placed.line.width += run.metrics.advance;
    placed.line.runs.insert(0, run);
}

fn join(mut lines: Vec<Placed>) -> Vec<Placed> {
    let width = lines
        .iter()
        .map(|placed| placed.line.width)
        .fold(0., f64::max);
    for placed in &mut lines {
        placed.line.width = width;
    }
    if let Some(first) = lines.first_mut() {
        first.line.height += MARGIN;
        first.line.baseline += MARGIN;
    }
    if let Some(last) = lines.last_mut() {
        last.line.height += MARGIN;
    }
    lines
}
