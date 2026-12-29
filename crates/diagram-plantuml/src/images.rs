//! Pictures whose bytes stand in the diagram: sprites in colour or SVG, and `data:` addresses.
//! Follows PlantUML MIT klimt.sprite.SpriteColorBuilder4096, klimt.creole.atom.AtomImg and svg.parser.SvgNanoParser.
//! Copyright 2009-2024 Arnaud Roques.
mod png;
mod vector;

use crate::scene::{Color, Image, ImageFormat, Point, Rect, Shape};
use diagram_scene::internal::decode_base64;

const LARGEST_SIDE: f64 = 2048.;

/// A picture with its natural size.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Picture {
    pub width: f64,
    pub height: f64,
    format: ImageFormat,
    bytes: Vec<u8>,
}

/// Why a picture is not drawn.
pub(super) type Refusal = &'static str;

impl Picture {
    fn new(
        (width, height): (f64, f64),
        format: ImageFormat,
        bytes: Vec<u8>,
    ) -> Result<Self, Refusal> {
        let is_side = |side: f64| side > 0. && side <= LARGEST_SIDE;
        if is_side(width) && is_side(height) {
            return Ok(Self {
                width,
                height,
                format,
                bytes,
            });
        }
        Err("its size is out of bounds")
    }

    pub fn pixels(&self) -> usize {
        (self.width * self.height) as usize
    }

    /// Drawn from the origin.
    pub fn draw(self, scale: f64) -> Shape {
        let origin = Point::new(0., 0.);
        Shape::Image(Image {
            bounds: Rect::new(origin, self.width * scale, self.height * scale),
            format: self.format,
            bytes: self.bytes.into(),
        })
    }
}

/// The picture inside a `data:` address. `ink` paints what an SVG gives no colour.
pub(super) fn read_address(address: &str, ink: Color) -> Result<Picture, Refusal> {
    let data = address
        .strip_prefix("data:image/")
        .ok_or("it is not in the source")?;
    let (kind, data) = data
        .split_once(";base64,")
        .ok_or("its encoding is unknown")?;
    let bytes = decode_base64(data).ok_or("it is no Base64 text")?;
    match kind {
        "png" => png::read(bytes),
        "svg+xml" => {
            let text = String::from_utf8(bytes).map_err(|_| "it is no UTF-8 text")?;
            vector::read(&text, ink)
        }
        _ => Err("its format is unknown"),
    }
}

/// An SVG document. `ink` paints what it gives no colour.
pub(super) fn read_svg(text: &str, ink: Color) -> Result<Picture, Refusal> {
    vector::read(text, ink)
}

/// Rows of a colour sprite: two characters for each pixel.
pub(super) fn read_colors(rows: &[&str]) -> Result<Picture, Refusal> {
    let width = rows.first().map_or(0, |row| row.len() / 2);
    let size = (width as f64, rows.len() as f64);
    if size.0 > LARGEST_SIDE || size.1 > LARGEST_SIDE {
        return Err("its size is out of bounds");
    }
    let pixel = |row: &str, x: usize| {
        let pair = row.as_bytes().get(2 * x..2 * x + 2);
        pair.and_then(read_color).unwrap_or([0; 3])
    };
    let pixels = rows
        .iter()
        .flat_map(|row| (0..width).flat_map(move |x| pixel(row, x)))
        .collect::<Vec<_>>();
    Picture::new(
        size,
        ImageFormat::Png,
        png::write((width, rows.len()), &pixels),
    )
}

/// Four bits of red, green and blue as two digits of base 64.
fn read_color(pair: &[u8]) -> Option<[u8; 3]> {
    const DIGITS: &[u8] = b".,$%&*+-:;<=>?@^_~GHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let digit = |byte: u8| {
        let byte = match byte {
            b'!' => b'.',
            b'#' => b',',
            byte => byte,
        };
        DIGITS.iter().position(|digit| *digit == byte)
    };
    let code = digit(pair[0])? * 64 + digit(pair[1])?;
    Some([code / 256, code / 16 % 16, code % 16].map(|part| part as u8 * 17))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_the_colors_of_a_sprite() {
        // given
        let cases = [("..", [0, 0, 0]), ("!#", [0, 0, 17]), ("zz", [255; 3])];
        for (pair, expected) in cases {
            // when
            let color = read_color(pair.as_bytes());
            // then
            assert_eq!(color, Some(expected), "{pair}");
        }
    }

    #[test]
    fn should_refuse_addresses_without_their_data() {
        // given
        for address in [
            "https://example.test/a.png",
            "data:image/png;base64,TWFu",
            "data:image/gif;base64,TWFu",
            "data:image/png;spm lib/1",
        ] {
            // when
            let picture = read_address(address, Color::BLACK);
            // then
            assert!(picture.is_err(), "{address}");
        }
    }
}
