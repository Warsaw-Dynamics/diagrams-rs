//! Pictures given as grey levels in the document: `sprite $name [48x48/16] { … }`.
//! The encodings follow PlantUML MIT klimt.sprite.SpriteGrayLevel and code.AsciiEncoder.
//! Copyright 2009-2024 Arnaud Roques.
use super::block::{Block, circle, curve, go, path, to};
use crate::{
    images::{self, Picture, Refusal},
    library,
    scene::{Color, Point, Segment, Shape, Style},
    style::Sprite,
};
use std::collections::BTreeMap;

const LARGEST_SIDE: usize = 1024;
/// Larger pictures are drawn with fewer, larger squares.
const MOST_SQUARES: usize = 96;

/// Levels from 0, where the paper shows, to 1.
#[derive(Clone, Debug, PartialEq)]
struct Raster {
    width: usize,
    height: usize,
    levels: Vec<f64>,
}

/// `[48x48/16z]`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Format {
    width: usize,
    height: usize,
    levels: u8,
    is_packed: bool,
}

/// The picture; `color` paints what has no colour of its own.
pub(crate) fn draw(sprite: &Sprite, scale: f64, color: Color) -> Result<Block, Refusal> {
    if sprite.header.contains(" #") && sprite.name.starts_with("person") {
        return Ok(draw_person(48. * scale, color));
    }
    if let Some(picture) = read_picture(sprite, color) {
        let picture = picture?;
        let size = (picture.width * scale, picture.height * scale);
        return Ok(Block::space(size.0, size.1).with([picture.draw(scale)]));
    }
    let raster = decode(sprite).ok_or("its data cannot be read")?;
    let factor = raster
        .width
        .max(raster.height)
        .div_ceil(MOST_SQUARES)
        .max(1);
    let size = (raster.width as f64 * scale, raster.height as f64 * scale);
    let shapes = draw_raster(&raster.reduced(factor), factor as f64 * scale, color);
    Ok(Block::space(size.0, size.1).with(shapes))
}

/// The sprites that have colours, or `None` for one in levels of grey.
fn read_picture(sprite: &Sprite, color: Color) -> Option<Result<Picture, Refusal>> {
    let header = &sprite.header;
    if let Some(start) = header.find("<svg") {
        let first = [&header[start..]];
        let rows = sprite.rows.iter().map(String::as_str);
        let lines: Vec<_> = first.into_iter().chain(rows).collect();
        return Some(images::read_svg(&lines.join("\n"), color));
    }
    if let Some((_, name)) = header.split_once("jar:") {
        let sprite = library::find_sprite(name.trim())?;
        return read_picture(&sprite, color);
    }
    if let Some(start) = header.find("data:image/") {
        return Some(images::read_address(&header[start..], color));
    }
    let rows = sprite.rows.iter().map(String::as_str);
    header
        .contains("/color]")
        .then(|| images::read_colors(&rows.filter(|row| !row.is_empty()).collect::<Vec<_>>()))
}

fn decode(sprite: &Sprite) -> Option<Raster> {
    let rows: Vec<_> = sprite
        .rows
        .iter()
        .map(|row| row.trim())
        .filter(|row| !row.is_empty())
        .collect();
    let format = read_format(&sprite.header);
    match format {
        Some(format) if format.is_packed => {
            let data = if rows.is_empty() {
                sprite.header.split_whitespace().last()?.to_owned()
            } else {
                rows.concat()
            };
            unpack(&data, format)
        }
        Some(format) if format.levels != 16 => decode_stacked(&rows, format),
        _ => decode_hex(&rows),
    }
}

fn read_format(header: &str) -> Option<Format> {
    let (_, rest) = header.split_once('[')?;
    let (size, levels) = rest.split_once(']')?.0.split_once('/')?;
    let (width, height) = size.split_once('x')?;
    let format = Format {
        width: width.trim().parse().ok()?,
        height: height.trim().parse().ok()?,
        levels: levels.trim_end_matches('z').parse().ok()?,
        is_packed: levels.ends_with('z'),
    };
    let is_sound = (1..=LARGEST_SIDE).contains(&format.width)
        && (1..=LARGEST_SIDE).contains(&format.height)
        && matches!(format.levels, 4 | 8 | 16);
    is_sound.then_some(format)
}

/// A digit for each pixel.
fn decode_hex(rows: &[&str]) -> Option<Raster> {
    let (width, height) = (rows.first()?.len(), rows.len());
    if width > LARGEST_SIDE || height > LARGEST_SIDE {
        return None;
    }
    let digit = |row: &str, x: usize| {
        row.as_bytes()
            .get(x)
            .and_then(|byte| char::from(*byte).to_digit(16))
            .unwrap_or(0)
    };
    let levels = rows
        .iter()
        .flat_map(|row| (0..width).map(move |x| f64::from(digit(row, x)) / 15.))
        .collect();
    Some(Raster {
        width,
        height,
        levels,
    })
}

/// A character for two or three pixels below each other.
fn decode_stacked(rows: &[&str], format: Format) -> Option<Raster> {
    let Format {
        width,
        height,
        levels,
        ..
    } = format;
    let shifts: &[u8] = if levels == 8 { &[3, 0] } else { &[4, 2, 0] };
    let level = |x: usize, y: usize| {
        let six = rows
            .get(y / shifts.len())
            .and_then(|row| row.as_bytes().get(x))
            .and_then(|byte| read_six(*byte));
        let part = (six.unwrap_or(0) >> shifts[y % shifts.len()]) & (levels - 1);
        f64::from(part) / f64::from(levels - 1)
    };
    let levels = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| level(x, y))
        .collect();
    Some(Raster {
        width,
        height,
        levels,
    })
}

/// Deflated bytes, one for each pixel, written with six bits in a character.
fn unpack(data: &str, format: Format) -> Option<Raster> {
    let Format {
        width,
        height,
        levels,
        ..
    } = format;
    let sixes: Vec<_> = data
        .bytes()
        .map(|byte| read_six(byte).unwrap_or(0))
        .collect();
    let bytes: Vec<u8> = sixes
        .chunks(4)
        .flat_map(|chunk| {
            let bits = (0..4).fold(0u32, |bits, at| {
                (bits << 6) | u32::from(chunk.get(at).copied().unwrap_or(0))
            });
            [(bits >> 16) as u8, (bits >> 8) as u8, bits as u8]
        })
        // Zeros at the end are not written.
        .chain([0; 16])
        .collect();
    let pixels =
        match miniz_oxide::inflate::decompress_to_vec_with_limit(&bytes, width * height + 1024) {
            Ok(pixels) => pixels,
            Err(failure) => failure.output,
        };
    if pixels.len() < width * height {
        return None;
    }
    let top = levels - 1;
    let levels = pixels[..width * height]
        .iter()
        .map(|pixel| f64::from((*pixel).min(top)) / f64::from(top))
        .collect();
    Some(Raster {
        width,
        height,
        levels,
    })
}

fn read_six(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'A'..=b'Z' => Some(byte - b'A' + 10),
        b'a'..=b'z' => Some(byte - b'a' + 36),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}

impl Raster {
    /// The mean of every `factor` by `factor` pixels.
    fn reduced(self, factor: usize) -> Self {
        if factor == 1 {
            return self;
        }
        let (width, height) = (self.width.div_ceil(factor), self.height.div_ceil(factor));
        let mean = |x: usize, y: usize| {
            let columns = x * factor..((x + 1) * factor).min(self.width);
            let rows = y * factor..((y + 1) * factor).min(self.height);
            let count = columns.len() * rows.len();
            let sum: f64 = rows
                .map(|row| {
                    self.levels[row * self.width..][columns.clone()]
                        .iter()
                        .sum::<f64>()
                })
                .sum();
            sum / count as f64
        };
        let levels = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| mean(x, y))
            .collect();
        Self {
            width,
            height,
            levels,
        }
    }

    /// Stretches of one level in a row: the level out of 15, the first column and the one after the last.
    fn runs(&self, row: usize) -> Vec<(u8, usize, usize)> {
        let levels = &self.levels[row * self.width..(row + 1) * self.width];
        let mut runs: Vec<(u8, usize, usize)> = Vec::new();
        for (x, level) in levels
            .iter()
            .map(|level| (level * 15.).round() as u8)
            .enumerate()
        {
            match runs.last_mut() {
                Some((last, _, end)) if *last == level => *end = x + 1,
                _ => runs.push((level, x, x + 1)),
            }
        }
        runs.into_iter()
            .filter(|(level, _, _)| *level > 0)
            .collect()
    }
}

/// One path for every level, so that a picture is a few shapes.
fn draw_raster(raster: &Raster, side: f64, color: Color) -> Vec<Shape> {
    let mut paths: BTreeMap<u8, Vec<Segment>> = BTreeMap::new();
    for row in 0..raster.height {
        let (top, bottom) = (row as f64 * side, (row + 1) as f64 * side);
        for (level, start, end) in raster.runs(row) {
            let (left, right) = (start as f64 * side, end as f64 * side);
            let corners = [
                go(left, top),
                to(right, top),
                to(right, bottom),
                to(left, bottom),
                Segment::Close,
            ];
            paths.entry(level).or_default().extend(corners);
        }
    }
    let ink = |level: u8| {
        Style::filled(color.with_alpha((u16::from(color.alpha) * u16::from(level) / 15) as u8))
    };
    paths
        .into_iter()
        .map(|(level, segments)| path(segments, ink(level)))
        .collect()
}

/// Stands for the person of the C4 library, whose picture is not part of the engine.
fn draw_person(size: f64, color: Color) -> Block {
    let ink = Style::filled(color);
    let at = |share: f64| share * size;
    let body = vec![
        go(at(0.12), at(0.72)),
        curve(
            (at(0.12), at(0.56)),
            (at(0.22), at(0.52)),
            (at(0.34), at(0.52)),
        ),
        to(at(0.66), at(0.52)),
        curve(
            (at(0.78), at(0.52)),
            (at(0.88), at(0.56)),
            (at(0.88), at(0.72)),
        ),
        to(at(0.88), at(0.82)),
        curve(
            (at(0.88), at(0.9)),
            (at(0.84), at(0.94)),
            (at(0.76), at(0.94)),
        ),
        to(at(0.24), at(0.94)),
        curve(
            (at(0.16), at(0.94)),
            (at(0.12), at(0.9)),
            (at(0.12), at(0.82)),
        ),
        Segment::Close,
    ];
    let head = circle(Point::new(at(0.5), at(0.26)), at(0.21), ink.clone());
    Block::space(size, size).with([head, path(body, ink)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sprite(header: &str, rows: &[&str]) -> Sprite {
        Sprite {
            name: "s".into(),
            header: header.into(),
            rows: rows.iter().map(ToString::to_string).collect(),
        }
    }

    #[test]
    fn should_decode_digits_and_stacked_pixels() {
        // given
        let cases = [
            (sprite("s [2x2/16] {", &["0F", "F0"]), vec![0., 1., 1., 0.]),
            (sprite("s {", &["F"]), vec![1.]),
            // `v` is 57, which is 7 above 1.
            (sprite("s [1x2/8] {", &["v"]), vec![1., 1. / 7.]),
            // `m` is 48, which is 3 above 0 and 0.
            (sprite("s [1x3/4] {", &["m"]), vec![1., 0., 0.]),
        ];
        for (sprite, expected) in cases {
            // when
            let raster = decode(&sprite).unwrap();
            // then
            assert_eq!(raster.levels, expected, "{}", sprite.header);
        }
    }

    #[test]
    fn should_unpack_deflated_pixels() {
        // given a stored block with the pixels 0, 15, 15, 0
        let bytes = [0x01u8, 0x04, 0x00, 0xfb, 0xff, 0x00, 0x0f, 0x0f, 0x00];
        const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_";
        let text: String = bytes
            .chunks(3)
            .flat_map(|chunk| {
                let bits = chunk
                    .iter()
                    .fold(0u32, |bits, byte| (bits << 8) | u32::from(*byte));
                [18, 12, 6, 0].map(|shift| char::from(DIGITS[(bits >> shift) as usize & 63]))
            })
            .collect();
        // when
        let raster = decode(&sprite("s [2x2/16z] {", &[&text])).unwrap();
        // then
        assert_eq!(raster.levels, [0., 1., 1., 0.]);
    }

    #[test]
    fn should_refuse_unreasonable_sizes() {
        // given
        let huge = sprite("s [99999x99999/16z] {", &["0"]);
        // when
        let format = read_format(&huge.header);
        // then
        assert_eq!(format, None);
    }

    #[test]
    fn should_draw_large_pictures_with_fewer_squares() {
        // given
        let row = "F".repeat(200);
        let rows = vec![row.as_str(); 200];
        // when
        let block = draw(&sprite("s {", &rows), 1., Color::BLACK).unwrap();
        // then
        assert_eq!(
            (block.width, block.height, block.shapes.len()),
            (200., 200., 1)
        );
    }
}
