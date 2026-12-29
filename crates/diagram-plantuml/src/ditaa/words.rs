//! The characters that are no lines: text, and where it stands in its shape.
use super::{Page, grid::Cell, outline::Closed};
use crate::{
    RenderError,
    kit::draw::{Sketch, contrast},
    scene::Color,
    sketch::Point,
    style::Style,
};

const FONT_SIZE: f64 = 12.;

/// Words in one row with no more than a space between them.
struct Run {
    start: Cell,
    text: String,
}

impl Run {
    fn end(&self) -> usize {
        self.start.column + self.text.chars().count()
    }
}

pub(super) fn draw(
    sketch: &mut Sketch<'_, '_>,
    page: &Page<'_>,
    shapes: &[Closed],
) -> Result<(), RenderError> {
    let base = sketch.skin.find(&["root"]);
    let size = (FONT_SIZE * page.options.scale).round().max(1.) as u16;
    for run in list_runs(page) {
        let middle = Cell {
            column: (run.start.column + run.end()) / 2,
            ..run.start
        };
        let mut around = shapes.iter().rev();
        let shape = around.find(|shape| shape.contains(page.middle(middle)));
        let ink = contrast(shape.map_or(Color::WHITE, |shape| shape.fill));
        let style = Style {
            font: crate::style::Font {
                size,
                color: crate::style::Color(rgb(ink)),
                ..base.font.clone()
            },
            ..base.clone()
        };
        let words = sketch.plain_words(&mark_bullet(&run.text), &style)?;
        let x = find_left(page, &run, words.width);
        let y = page.middle(run.start).y - words.height / 2.;
        sketch.add("ditaa-text", vec![words.at(Point::new(x, y))])?;
    }
    Ok(())
}

fn rgb(color: Color) -> u32 {
    u32::from_be_bytes([0, color.red, color.green, color.blue])
}

/// `o item` is an item of a list.
fn mark_bullet(text: &str) -> String {
    match text.strip_prefix("o ") {
        Some(item) => format!("\u{2022} {item}"),
        None => text.to_owned(),
    }
}

fn list_runs(page: &Page<'_>) -> Vec<Run> {
    let rows = page.grid.rows.iter().enumerate();
    rows.flat_map(|(row, chars)| {
        let cells = (0..chars.len()).map(|column| Cell { row, column });
        let text: Vec<_> = cells
            .map(|cell| (!page.net.holds(cell)).then(|| page.grid.at(cell)))
            .collect();
        split(row, &text)
    })
    .collect()
}

/// Cuts a row at lines and at wider spaces; `None` stands for a line.
fn split(row: usize, text: &[Option<char>]) -> Vec<Run> {
    let is_space = |at: usize| text.get(at).is_none_or(|ch| matches!(ch, Some(' ') | None));
    let mut runs: Vec<Run> = Vec::new();
    for (column, ch) in text.iter().enumerate() {
        let Some(ch) = ch.filter(|ch| *ch != ' ') else {
            continue;
        };
        let goes_on = |run: &Run| {
            let gap = column - run.end();
            gap == 0 || (gap == 1 && is_space(column - 1) && text[column - 1].is_some())
        };
        match runs.last_mut().filter(|run| goes_on(run)) {
            Some(run) => {
                let gap = column - run.end();
                run.text.extend(std::iter::repeat_n(' ', gap).chain([ch]));
            }
            None => runs.push(Run {
                start: Cell { row, column },
                text: ch.into(),
            }),
        }
    }
    runs
}

/// Text keeps the side of the box it is nearer to, or the middle.
fn find_left(page: &Page<'_>, run: &Run, width: f64) -> f64 {
    let cell = |column: usize| Cell {
        column,
        ..run.start
    };
    let is_line = |column: &usize| page.net.holds(cell(*column));
    let start = run.start.column as f64 * page.cell_width();
    let row = page.grid.rows[run.start.row].len();
    let before = (0..run.start.column).rev().find(is_line);
    let after = (run.end()..row).find(is_line);
    let (Some(before), Some(after)) = (before, after) else {
        return start;
    };
    let gaps = (run.start.column - before, after + 1 - run.end());
    if gaps.0.abs_diff(gaps.1) <= 1 {
        let middle = (page.middle(cell(before)).x + page.middle(cell(after)).x) / 2.;
        return middle - width / 2.;
    }
    if gaps.1 < gaps.0 && gaps.1 <= 2 {
        return run.end() as f64 * page.cell_width() - width;
    }
    start
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_cut_rows_at_lines_and_wide_spaces() {
        // given
        let text: Vec<_> = "a bc  d|e"
            .chars()
            .map(|ch| Some(ch).filter(|ch| *ch != '|'))
            .collect();
        // when
        let runs = split(0, &text);
        // then
        let found: Vec<_> = runs
            .iter()
            .map(|run| (run.start.column, run.text.as_str()))
            .collect();
        assert_eq!(found, [(0, "a bc"), (6, "d"), (8, "e")]);
    }
}
