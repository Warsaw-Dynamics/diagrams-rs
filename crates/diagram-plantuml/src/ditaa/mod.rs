//! Diagrams drawn with characters: boxes, lines and arrows of `-`, `|`, `+` and their like.
//! Written from ditaa's public documentation; the options follow PlantUML MIT ditaa.*.
//! Copyright 2009-2024 Arnaud Roques.
mod grid;
mod net;
mod outline;
mod strokes;
mod words;

use super::kit::{Input, draw::Sketch};
use crate::{
    RenderError,
    scene::{Color, Point, Stroke},
};
use grid::{Cell, Grid};
use net::Net;

const LINE_WIDTH: f64 = 1.;
const DASHES: [f64; 2] = [5., 3.];

pub(super) fn draw(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let options = Options::read(&input.body.document.options);
    let text = &input.body.document.text[input.body.range.clone()];
    sketch.context.budget.charge(text.len())?;
    let grid = Grid::read(text);
    let net = Net::connect(&grid);
    sketch.context.budget.charge(net.cells.len())?;
    let page = Page {
        grid: &grid,
        net: &net,
        options,
    };
    let bridges = net.find_bridges();
    let shapes = outline::find(&page, &bridges);
    outline::draw(sketch, &page, &shapes)?;
    strokes::draw(sketch, &page, &bridges)?;
    words::draw(sketch, &page, &shapes)?;
    sketch.scene.background = super::style::Color(0xffffff);
    Ok(Vec::new())
}

/// What may follow `@startditaa`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Options {
    /// Whether shapes with a common side are drawn a little apart.
    is_separated: bool,
    has_shadows: bool,
    is_round: bool,
    scale: f64,
}

impl Options {
    fn read(text: &str) -> Self {
        let has = |names: [&str; 2]| names.iter().any(|name| text.contains(name));
        let scale = text.split_once("scale=").map(|(_, rest)| {
            let end = rest.find(|ch: char| !ch.is_ascii_digit() && ch != '.');
            rest[..end.unwrap_or(rest.len())].parse().unwrap_or(1.)
        });
        Self {
            is_separated: !has(["-E", "--no-separation"]),
            has_shadows: !has(["-S", "--no-shadows"]),
            is_round: has(["-r", "--round-corners"]),
            scale: scale.unwrap_or(1_f64).clamp(0.1, 10.),
        }
    }
}

/// What the parts of the drawing read.
struct Page<'g> {
    grid: &'g Grid,
    net: &'g Net,
    options: Options,
}

impl Page<'_> {
    fn cell_width(&self) -> f64 {
        10. * self.options.scale
    }

    fn cell_height(&self) -> f64 {
        14. * self.options.scale
    }

    /// The middle of a cell.
    fn middle(&self, cell: Cell) -> Point {
        Point::new(
            (cell.column as f64 + 0.5) * self.cell_width(),
            (cell.row as f64 + 0.5) * self.cell_height(),
        )
    }

    /// The line through `cells`, dashed when one of them is a `:` or a `=`.
    fn stroke(&self, cells: &[usize]) -> Stroke {
        let scale = self.options.scale;
        let chars = cells.iter().map(|&at| self.grid.at(self.net.cells[at]));
        let dash = match chars.into_iter().any(|ch| matches!(ch, ':' | '=')) {
            true => DASHES.map(|length| length * scale).to_vec(),
            false => Vec::new(),
        };
        Stroke::solid(Color::BLACK, LINE_WIDTH * scale).with_dash(dash)
    }

    /// Whether the line turns at `cell` in an arc.
    fn is_round(&self, cell: usize) -> bool {
        self.options.is_round || matches!(self.grid.at(self.net.cells[cell]), '/' | '\\')
    }

    fn radius(&self) -> f64 {
        self.cell_width() * 0.7
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_the_options_of_the_start_line() {
        // given
        let text = "< --no-shadows, -r, scale=0.7";
        // when
        let options = Options::read(text);
        // then
        let expected = Options {
            is_separated: true,
            has_shadows: false,
            is_round: true,
            scale: 0.7,
        };
        assert_eq!(options, expected);
        assert_eq!(Options::read("scale=9.9.9").scale, 1.);
    }
}
