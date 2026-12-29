//! Icons, placeholders, list marks and tables: the parts of a label that are not text.
//! Based on PlantUML MIT CreoleContext, CreoleHorizontalLine, Parser and others. Copyright 2009-2024 Arnaud Roques.
use super::*;
use crate::{
    creole::{
        Icon, Reference,
        pictures::{ICON_SIZE, find_icon},
    },
    display::resolve_label,
    graphs::sprites,
    images, library,
    scene::{Path, Point, Rect, RectShape, Stroke, Style},
};

/// Above and below a table.
const TABLE_MARGIN: f64 = 2.;
/// Of the words in place of a picture.
const MESSAGE_SIZE: u16 = 14;
/// Of the box for a sprite that cannot be read: most libraries have them in this size.
const SPRITE_SIZE: f64 = 48.;
/// The side of an emoji in PlantUML, and the size of the letters beside which it is not scaled.
const EMOJI_SIZE: f64 = 36.;
const EMOJI_SCALE: f64 = 24.;

pub(crate) struct Art {
    pub shapes: Vec<Shape>,
    pub width: f64,
    pub height: f64,
}

struct Cells {
    labels: Vec<Vec<(Label, CellKind)>>,
    /// Edges of the columns and rows, the first being 0.
    columns: Vec<f64>,
    rows: Vec<f64>,
}

fn count_pixels(shape: &Shape) -> f64 {
    match shape {
        Shape::Image(image) => image.bounds.width * image.bounds.height,
        _ => 0.,
    }
}

impl Context<'_> {
    pub(super) fn atom(
        &mut self,
        atom: &Atom,
        style: RunStyle,
    ) -> Result<MeasuredRun, RenderError> {
        self.budget.item()?;
        let art = match atom {
            Atom::Icon(icon) => match draw_icon(icon, &style) {
                Some(art) => {
                    let altitude = -3. * icon_scale(icon, &style);
                    return Ok(measured(art, style).lifted_to(altitude));
                }
                None => return Ok(self.missing_icon(icon, style)),
            },
            Atom::Emoji(icon) => {
                let scale = icon.scale * f64::from(style.font.size) / EMOJI_SCALE;
                let art = self.draw_emoji(icon, (EMOJI_SIZE * scale, &style))?;
                return Ok(measured(art, style).lifted_to(-3. * scale));
            }
            Atom::Sprite(icon) => {
                let art = self.draw_sprite(icon, &style)?;
                return self.standing(art, style);
            }
            Atom::Image(reference) => {
                let Some(art) = self.draw_image(reference, &style)? else {
                    return self.missing_image(&reference.address, style);
                };
                return self.standing(art, style);
            }
            Atom::Placeholder(name) => self.draw_placeholder(name, &style)?,
            Atom::Space(width) => leave_space(f64::from(*width)),
            Atom::Room(text) => leave_space(self.gauge(text, &style)?.advance),
            Atom::Bullet(level) => {
                let altitude = if *level == 0 { -5. } else { -7. };
                return Ok(
                    measured(draw_bullet(*level, style.font.color), style).lifted_to(altitude)
                );
            }
        };
        Ok(measured(art, style))
    }

    /// Pictures stand on the bottom of the line, not on the letters' baseline.
    fn standing(&mut self, art: Art, style: RunStyle) -> Result<MeasuredRun, RenderError> {
        let descent = self.gauge(" ", &style)?.descent.min(art.height);
        let run = measured(art, style);
        let metrics = TextMetrics {
            ascent: run.metrics.ascent - descent,
            descent,
            ..run.metrics
        };
        Ok(MeasuredRun { metrics, ..run })
    }

    /// The letter in the middle of the square that the picture of PlantUML fills.
    fn draw_emoji(
        &mut self,
        icon: &Icon,
        (side, style): (f64, &RunStyle),
    ) -> Result<Art, RenderError> {
        let size = (side * 0.75).round().clamp(1., 400.) as u16;
        let color = icon.color.unwrap_or(style.font.color);
        let font = Font {
            size,
            color,
            ..style.font.clone()
        };
        let label = self.literal(
            &icon.name,
            &Look {
                syntax: None,
                ..Look::tight(font)
            },
        )?;
        let corner = Point::new((side - label.width) / 2., (side - label.height) / 2.);
        Ok(Art {
            shapes: resolve_label(corner, &label),
            width: side,
            height: side,
        })
    }

    fn draw_sprite(&mut self, icon: &Icon, style: &RunStyle) -> Result<Art, RenderError> {
        // Later sprites replace earlier ones of the same name.
        let mut sprites = self.origins.preamble.sprites.iter().rev();
        let sprite = sprites.find(|sprite| sprite.name == icon.name).cloned();
        let sprite = sprite.or_else(|| library::find_sprite(&icon.name));
        let Some(sprite) = sprite else {
            self.remarks.insert(format!(
                "sprite {:?} is left out: it is not defined",
                icon.name
            ));
            return Ok(leave_space(0.));
        };
        let size: usize = sprite.rows.iter().map(String::len).sum();
        self.budget.charge(size + sprite.header.len())?;
        let color = crate::scene::Color::from(icon.color.unwrap_or(style.font.color));
        let scale = icon.scale * f64::from(style.font.size) / 13.;
        let drawn = sprites::draw(&sprite, scale, color).and_then(|block| {
            let pixels = block.shapes.iter().map(count_pixels).sum::<f64>();
            let natural = pixels / (scale * scale);
            self.admit(natural as usize).map(|()| block)
        });
        let refusal = match drawn {
            Ok(block) => {
                return Ok(Art {
                    shapes: block.shapes,
                    width: block.width,
                    height: block.height,
                });
            }
            Err(refusal) => refusal,
        };
        self.remarks.insert(format!(
            "sprite {:?} is shown as a box: {refusal}",
            icon.name
        ));
        let side = SPRITE_SIZE * scale;
        Ok(draw_box(side, side))
    }

    /// Refuses pictures once all together have too many `pixels`.
    fn admit(&mut self, pixels: usize) -> Result<(), images::Refusal> {
        match self.budget.take_pixels(pixels) {
            true => Ok(()),
            false => Err("the pictures of this diagram are too large together"),
        }
    }

    /// `None` for a picture that is not in the document or cannot be read.
    fn draw_image(
        &mut self,
        reference: &Reference,
        style: &RunStyle,
    ) -> Result<Option<Art>, RenderError> {
        let Reference { address, scale } = reference;
        self.budget.charge(address.len())?;
        let picture = self
            .admit(0)
            .and_then(|()| images::read_address(address, style.font.color.into()))
            .and_then(|picture| self.admit(picture.pixels()).map(|()| picture));
        let refusal = match picture {
            Ok(picture) => {
                return Ok(Some(Art {
                    width: picture.width * scale,
                    height: picture.height * scale,
                    shapes: vec![picture.draw(*scale)],
                }));
            }
            Err(refusal) => refusal,
        };
        let shown: String = address.chars().take(100).collect();
        self.remarks
            .insert(format!("image {shown:?} is left out: {refusal}"));
        Ok(None)
    }

    /// What PlantUML writes in place of a picture.
    fn missing_image(
        &mut self,
        address: &str,
        style: RunStyle,
    ) -> Result<MeasuredRun, RenderError> {
        let is_remote = address.starts_with("http:") || address.starts_with("https:");
        let text = match (is_remote, address.ends_with(".svg")) {
            (false, _) => "(Cannot decode)".to_owned(),
            (true, false) => format!("(Cannot decode: {address})"),
            (true, true) => format!("(Cannot decode SVG: {address})"),
        };
        let font = Font {
            family: creole::MONOSPACED.into(),
            size: MESSAGE_SIZE,
            color: Color(0),
            ..Font::default()
        };
        self.piece(Piece::Text(Run {
            text,
            style: RunStyle {
                font,
                ..Look::tight(style.font).base
            },
        }))
    }

    /// Nothing stands where an icon has no picture.
    fn missing_icon(&mut self, icon: &Icon, style: RunStyle) -> MeasuredRun {
        self.remarks
            .insert(format!("there is no icon {:?}", icon.name));
        measured(leave_space(0.), style)
    }

    pub(super) fn draw_placeholder(
        &mut self,
        name: &str,
        style: &RunStyle,
    ) -> Result<Art, RenderError> {
        let font = Font {
            size: style.font.size.saturating_sub(3).max(6),
            color: Color(0x555555),
            ..style.font.clone()
        };
        let look = Look {
            syntax: None,
            ..Look::tight(font)
        };
        let label = self.literal(name, &look)?;
        let mut art = draw_box(label.width + 12., label.height + 8.);
        art.shapes.extend(resolve_label(Point::new(6., 4.), &label));
        Ok(art)
    }

    pub(super) fn table(&mut self, rows: &[Row], look: &Look) -> Result<Placed, RenderError> {
        let cells = self.measure_cells(rows, look)?;
        let color = rows.iter().find_map(|row| row.tint.line);
        let color = color.unwrap_or(look.base.font.color);
        let art = Art {
            width: last(&cells.columns),
            height: last(&cells.rows) + 2. * TABLE_MARGIN,
            shapes: draw_table(rows, &cells, color),
        };
        Ok(Placed {
            line: stack_line(vec![measured(art, look.base.clone())], look),
            side: None,
        })
    }

    fn measure_cells(&mut self, rows: &[Row], look: &Look) -> Result<Cells, RenderError> {
        let mut labels = Vec::new();
        for row in rows {
            let cells = row.cells.iter();
            let cells = cells.map(|cell| Ok((self.cell(cell, look)?, cell.kind)));
            labels.push(cells.collect::<Result<Vec<_>, RenderError>>()?);
        }
        let count = labels.iter().map(Vec::len).max().unwrap_or(0);
        self.budget.charge(count * labels.len())?;
        let widths = (0..count).map(|column| {
            let cells = labels.iter().filter_map(|row| row.get(column));
            cells.map(|(label, _)| label.width).fold(0., f64::max)
        });
        let heights = labels.iter().map(|row| {
            let heights = row.iter().map(|(label, _)| label.height);
            heights.fold(0., f64::max)
        });
        Ok(Cells {
            columns: edges(widths),
            rows: edges(heights),
            labels,
        })
    }

    fn cell(&mut self, cell: &Cell, look: &Look) -> Result<Label, RenderError> {
        let mut look = Look {
            wrap: None,
            ..look.clone()
        };
        if matches!(cell.kind, CellKind::Header(_)) {
            look.base.font.weight = 700;
        }
        let mut lines = Vec::new();
        for line in &cell.lines {
            lines.extend(self.line(line, &look)?);
        }
        Ok(stack(lines, Alignment::Left))
    }
}

impl MeasuredRun {
    fn lifted_to(self, altitude: f64) -> Self {
        Self { altitude, ..self }
    }
}

pub(super) fn measured(art: Art, style: RunStyle) -> MeasuredRun {
    MeasuredRun {
        run: Run {
            text: String::new(),
            style,
        },
        metrics: TextMetrics {
            advance: art.width,
            ascent: art.height,
            descent: 0.,
        },
        art: Some(art.shapes.into()),
        altitude: 0.,
        shift: 0.,
    }
}

fn icon_scale(icon: &Icon, style: &RunStyle) -> f64 {
    icon.scale * f64::from(style.font.size) / 12.
}

fn leave_space(width: f64) -> Art {
    Art {
        shapes: Vec::new(),
        width,
        height: 1.,
    }
}

fn draw_icon(icon: &Icon, style: &RunStyle) -> Option<Art> {
    let scale = icon_scale(icon, style);
    let color = icon.color.unwrap_or(style.font.color);
    let fill = Style::filled(crate::scene::Color::from(color));
    let path = Shape::Path(find_icon(&icon.name, scale, fill)?);
    Some(Art {
        shapes: vec![path.translated(Point::new(1., 0.))],
        width: ICON_SIZE * scale + 2.,
        height: ICON_SIZE * scale,
    })
}

fn draw_box(width: f64, height: f64) -> Art {
    let line = Stroke::solid(crate::scene::Color::from_rgb(0x888888), 1.);
    let fill = Style::filled(crate::scene::Color::from_rgb(0xeeeeee));
    let frame = Shape::Rect(RectShape {
        bounds: Rect::new(Point::new(1.5, 0.5), width - 1., height - 1.),
        radius: 0.,
        style: fill.with_stroke(line),
    });
    Art {
        shapes: vec![frame],
        width: width + 2.,
        height,
    }
}

fn draw_bullet(level: usize, color: Color) -> Art {
    let style = Style::filled(crate::scene::Color::from(color));
    if level == 0 {
        let bounds = Rect::new(Point::new(3., 0.), 5., 5.);
        return Art {
            shapes: vec![Shape::Ellipse { bounds, style }],
            width: 12.,
            height: 5.,
        };
    }
    let indent = 8. * level as f64;
    let bounds = Rect::new(Point::new(1. + indent, 0.), 3.5, 3.5);
    Art {
        shapes: vec![Shape::Rect(RectShape {
            bounds,
            radius: 0.,
            style,
        })],
        width: 8. + indent,
        height: 3.,
    }
}

fn edges(sizes: impl Iterator<Item = f64>) -> Vec<f64> {
    let ends = sizes.scan(0., |end, size| {
        *end += size;
        Some(*end)
    });
    [0.].into_iter().chain(ends).collect()
}

fn last(edges: &[f64]) -> f64 {
    edges[edges.len() - 1]
}

fn draw_table(rows: &[Row], cells: &Cells, color: Color) -> Vec<Shape> {
    let mut shapes = Vec::new();
    let columns = cells.columns.len() - 1;
    for (index, row) in rows.iter().enumerate() {
        shapes.extend(fill_cells(row.tint.background, cells, (index, 0..columns)));
        for (column, (label, kind)) in cells.labels[index].iter().enumerate() {
            let (CellKind::Header(tint) | CellKind::Body(tint)) = kind;
            let place = (index, column..column + 1);
            shapes.extend(fill_cells(tint.background, cells, place));
            let left = cells.columns[column];
            let spare = cells.columns[column + 1] - cells.columns[column] - label.width;
            let origin = Point::new(left, cells.rows[index] + TABLE_MARGIN);
            shapes.extend(resolve_label(
                origin,
                &label.shifted_to(spare, rows[index].cells[column].lines[0].kind.side),
            ));
        }
    }
    shapes.push(draw_grid(cells, color));
    shapes
}

fn fill_cells(
    color: Option<Color>,
    cells: &Cells,
    place: (usize, std::ops::Range<usize>),
) -> Option<Shape> {
    let (row, columns) = place;
    let corner = Point::new(cells.columns[columns.start], cells.rows[row]);
    let bounds = Rect::new(
        corner.translated(Point::new(0., TABLE_MARGIN)),
        cells.columns[columns.end] - corner.x,
        cells.rows[row + 1] - corner.y,
    );
    Some(Shape::Rect(RectShape {
        bounds,
        radius: 0.,
        style: Style::filled(crate::scene::Color::from(color?)),
    }))
}

fn draw_grid(cells: &Cells, color: Color) -> Shape {
    use crate::scene::Segment::{LineTo, MoveTo};
    let point = |x: f64, y: f64| Point::new(x, y + TABLE_MARGIN);
    let (right, bottom) = (last(&cells.columns), last(&cells.rows));
    let across = cells
        .rows
        .iter()
        .flat_map(|y| [MoveTo(point(0., *y)), LineTo(point(right, *y))]);
    let down = cells
        .columns
        .iter()
        .flat_map(|x| [MoveTo(point(*x, 0.)), LineTo(point(*x, bottom))]);
    Shape::Path(Path {
        segments: across.chain(down).collect(),
        style: Style::stroked(Stroke::solid(crate::scene::Color::from(color), 1.)),
    })
}
