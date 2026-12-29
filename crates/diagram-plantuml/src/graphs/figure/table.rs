//! Maps and pieces of JSON.
//! Geometry follows PlantUML MIT EntityImageMap, TextBlockMap and TextBlockCucaJSon.
//! Copyright 2009-2024 Arnaud Roques.
use super::{Anchor, Artist, Drawn, Figure};
use crate::scene::{Shape, Style as Painted};
use crate::{
    graphs::{
        block::{Block, line, rounded},
        look::{Dress, paint, trace},
        model::{Entity, Kind},
        typeset::Manner,
    },
    style::{setting::Alignment, sheet::Style},
};
use serde_json::Value;

/// Deeper data is shown as its source text.
const DEEPEST: usize = 24;
const CELL_MARGIN: f64 = 5.;

impl Artist<'_, '_> {
    pub(super) fn draw_map(&mut self, entity: &Entity) -> Drawn<Figure> {
        let rows: Vec<_> = entity
            .body
            .iter()
            .filter_map(|row| split_row(row))
            .collect();
        let style = self.table_style(entity, "map");
        let manner = Manner::of(&style);
        let mut cells = Vec::new();
        for (key, value) in &rows {
            let key = self.typesetter.set(key, &manner)?.padded(CELL_MARGIN, 2.);
            let value = value
                // An empty value is a blank for PlantUML.
                .map(|value| if value.is_empty() { " " } else { value })
                .map(|value| self.typesetter.set(value, &manner))
                .transpose()?;
            cells.push(
                [key]
                    .into_iter()
                    .chain(value.map(|value| value.padded(CELL_MARGIN, 2.)))
                    .collect(),
            );
        }
        let texts = rows.iter().map(|(key, _)| (*key).to_owned()).collect();
        let header = self.draw_table_header(entity, "map")?;
        let is_linked = rows.iter().any(|(_, value)| value.is_none());
        let minimum = header.width.max(if is_linked {
            find_linked_width(&cells)
        } else {
            0.
        });
        let (grid, rows) = draw_grid(center_keys(cells), (minimum, &style));
        Ok(self.frame_table(entity, (header, grid), (texts, rows)))
    }

    pub(super) fn draw_json(&mut self, entity: &Entity) -> Drawn<Figure> {
        let source = entity.body.join("\n");
        let style = self.table_style(entity, "json");
        let value = parse_value(&source);
        let cell = match &value {
            Some(value @ (Value::Object(_) | Value::Array(_))) => {
                self.set_value(value, (&style, 0))?
            }
            _ => self.set_cell(&source, &style)?,
        };
        let texts = match &value {
            Some(Value::Object(entries)) => entries.keys().cloned().collect(),
            _ => Vec::new(),
        };
        let header = self.draw_table_header(entity, "json")?;
        let width = cell.size().0.max(header.width);
        let rows = cell.find_rows();
        let mut grid = Block::space(width, cell.size().1);
        cell.draw((0., 0., width), (&style, &mut grid.shapes));
        Ok(self.frame_table(entity, (header, grid), (texts, rows)))
    }

    fn table_style(&self, entity: &Entity, name: &str) -> Style {
        Dress::read(&entity.colors, &entity.outlines)
            .wear(self.style(&["objectDiagram", name], entity))
    }

    /// The header above the lines of a table.
    fn frame_table(
        &self,
        entity: &Entity,
        (header, grid): (Block, Block),
        (texts, rows): (Vec<String>, Vec<(f64, f64)>),
    ) -> Figure {
        let style = self.table_style(
            entity,
            if entity.kind == Kind::Json {
                "json"
            } else {
                "map"
            },
        );
        let (width, top) = (grid.width, header.height);
        let size = (width, top + grid.height);
        let left = (width - header.width) / 2.;
        let paper = rounded((0., 0.), size, (style.round_corner / 2., paint(&style)));
        let block = Block::space(size.0, size.1)
            .with([paper])
            .with(header.at(left, 0.))
            .with(grid.at(0., top));
        let anchors = texts
            .into_iter()
            .zip(rows)
            .map(|(text, (y, height))| Anchor {
                text,
                reach: (0., width),
                y: y + top,
                height,
            });
        Figure {
            block,
            anchors: anchors.collect(),
            ..Figure::boxed(Block::default())
        }
    }

    fn set_cell(&mut self, text: &str, style: &Style) -> Drawn<Cell> {
        // Characters that end a line in the data have no width.
        let text = text.replace(['\n', '\r'], "");
        Ok(Cell::Text(
            self.typesetter
                .set(&text, &Manner::of(style))?
                .padded(CELL_MARGIN, 2.),
        ))
    }

    /// The depth is bounded, so that data cannot exhaust the stack.
    fn set_value(&mut self, value: &Value, (style, depth): (&Style, usize)) -> Drawn<Cell> {
        self.typesetter.context.budget.item()?;
        let deeper = (style, depth + 1);
        match value {
            Value::Object(entries) if depth < DEEPEST => {
                let mut rows = Vec::new();
                for (key, value) in entries {
                    rows.push((self.set_cell(key, style)?, self.set_value(value, deeper)?));
                }
                Ok(Cell::Object(rows))
            }
            Value::Array(values) if depth < DEEPEST => {
                let values = values.iter().map(|value| self.set_value(value, deeper));
                Ok(Cell::Array(values.collect::<Drawn<_>>()?))
            }
            Value::String(text) => self.set_cell(text, style),
            other => self.set_cell(&other.to_string(), style),
        }
    }
}

/// A piece of JSON, set but without its lines, as they depend on the room that it gets.
enum Cell {
    Text(Block),
    Object(Vec<(Cell, Cell)>),
    Array(Vec<Cell>),
}

impl Cell {
    fn size(&self) -> (f64, f64) {
        match self {
            Self::Text(text) => (text.width, text.height),
            Self::Object(rows) => {
                let heights = rows.iter().map(|(key, value)| find_height(key, value));
                let widest = rows
                    .iter()
                    .map(|(_, value)| value.size().0)
                    .fold(0., f64::max);
                (find_key_width(rows) + widest, heights.sum())
            }
            Self::Array(cells) => cells
                .iter()
                .map(Self::size)
                .fold((0., 0.), |(width, height), size| {
                    (f64::max(width, size.0), height + size.1)
                }),
        }
    }

    /// The middle and the height of each row of an object.
    fn find_rows(&self) -> Vec<(f64, f64)> {
        let Self::Object(rows) = self else {
            return Vec::new();
        };
        let heights = rows.iter().map(|(key, value)| find_height(key, value));
        heights
            .scan(0., |top, height| {
                let middle = *top + height / 2.;
                *top += height;
                Some((middle, height))
            })
            .collect()
    }

    /// Draws the cell at `left` and `top` with lines over the whole `width`.
    fn draw(self, (left, top, width): (f64, f64, f64), (style, shapes): (&Style, &mut Vec<Shape>)) {
        let across = |y: f64| line((left, y), (left + width, y), trace_grid(style));
        match self {
            Self::Text(text) => shapes.extend(text.at(left, top)),
            Self::Object(rows) => {
                let middle = find_key_width(&rows);
                let bottom = top
                    + rows
                        .iter()
                        .map(|(key, value)| find_height(key, value))
                        .sum::<f64>();
                shapes.push(line(
                    (left + middle, top),
                    (left + middle, bottom),
                    trace_grid(style),
                ));
                let mut y = top;
                for (key, value) in rows {
                    let height = find_height(&key, &value);
                    shapes.push(across(y));
                    key.draw((left, y, middle), (style, shapes));
                    value.draw((left + middle, y, width - middle), (style, shapes));
                    y += height;
                }
            }
            Self::Array(cells) => {
                let mut y = top;
                for (at, cell) in cells.into_iter().enumerate() {
                    let height = cell.size().1;
                    shapes.extend((at > 0).then(|| across(y)));
                    cell.draw((left, y, width), (style, shapes));
                    y += height;
                }
            }
        }
    }
}

/// PlantUML draws the lines between cells without looking at their style's thickness.
fn trace_grid(style: &Style) -> Painted {
    trace(&Style {
        line_thickness: 1.,
        line_style: [].into(),
        ..style.clone()
    })
}

fn find_height(key: &Cell, value: &Cell) -> f64 {
    key.size().1.max(value.size().1)
}

fn find_key_width(rows: &[(Cell, Cell)]) -> f64 {
    rows.iter().map(|(key, _)| key.size().0).fold(0., f64::max)
}

/// The width of a map with links, whose values PlantUML takes for dots.
fn find_linked_width(rows: &[Vec<Block>]) -> f64 {
    const DOT: f64 = 7.;
    let widest = |column: usize| {
        rows.iter()
            .filter_map(|row| row.get(column))
            .map(|cell| cell.width)
            .fold(0., f64::max)
    };
    widest(0) + widest(1).max(DOT)
}

/// Keys stand in the middle of their column.
fn center_keys(rows: Vec<Vec<Block>>) -> Vec<Vec<Block>> {
    let widest = rows.iter().map(|row| row[0].width).fold(0., f64::max);
    let center = |mut row: Vec<Block>| {
        let key = row.remove(0).aligned(widest, Alignment::Center);
        [key].into_iter().chain(row).collect()
    };
    rows.into_iter().map(center).collect()
}

/// The braces of the outermost object belong to the statement.
fn parse_value(source: &str) -> Option<Value> {
    let inside = source.trim();
    let tries = [format!("{{{inside}}}"), inside.to_owned()];
    tries
        .iter()
        .find_map(|text| serde_json::from_str(text).ok())
}

/// `key => value`, also `key *--> element`, whose value is drawn as a link.
fn split_row(row: &str) -> Option<(&str, Option<&str>)> {
    let row = row.trim();
    if let Some((key, value)) = row.split_once("=>") {
        return Some((key.trim(), Some(value.trim())));
    }
    let (key, _) = row.split_once("*-")?;
    Some((key.trim(), None))
}

/// Cells with lines between them, at least `minimum` wide, and the middle of each row. A cell on its own
/// stands in the middle of the grid.
fn draw_grid(rows: Vec<Vec<Block>>, (minimum, style): (f64, &Style)) -> (Block, Vec<(f64, f64)>) {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let width_of = |column: usize| {
        rows.iter()
            .filter_map(|row| row.get(column))
            .map(|cell| cell.width)
            .fold(0., f64::max)
    };
    let mut widths: Vec<_> = (0..columns).map(width_of).collect();
    let spare = (minimum - widths.iter().sum::<f64>()).max(0.);
    if let Some(last) = widths.last_mut() {
        *last += spare;
    }
    let width = widths.iter().sum::<f64>().max(minimum);
    let mut grid = Block::space(width, 0.);
    let mut middles = Vec::new();
    for row in rows {
        let (top, height) = (
            grid.height,
            row.iter().map(|cell| cell.height).fold(0., f64::max),
        );
        grid.shapes
            .push(line((0., top), (width, top), trace_grid(style)));
        if row.len() == 1 {
            let row = Block::row(row).aligned(width, Alignment::Center);
            grid.shapes.extend(row.at(0., top));
            middles.push((top + height / 2., height));
            grid.height += height;
            continue;
        }
        let mut left = 0.;
        let mut borders = Vec::new();
        for (cell, column) in row.into_iter().zip(&widths) {
            if left > 0. {
                borders.push(line((left, top), (left, top + height), trace_grid(style)));
            }
            grid.shapes
                .extend(cell.aligned(*column, Alignment::Left).at(left, top));
            left += column;
        }
        grid.shapes.extend(borders);
        middles.push((top + height / 2., height));
        grid.height += height;
    }
    (grid, middles)
}
