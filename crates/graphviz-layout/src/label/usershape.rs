/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, gvc/gvusershape.c, and "gvrender_usershape" of gvc/gvrender.c.
//!
//! PDF is left out. The bytes of a file take the place of a file that is open; what cannot be read has the size 0, as there.

use super::ImageInfo;
use crate::graph::{mapbool, strtod};
use crate::model::{Boxf, Pointf};
use crate::shapes::geom::to_int;

const POINTS_PER_INCH: f64 = 72.0;

/// What a file holds, by its first bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageType {
    Png,
    PostScript,
    Bmp,
    Gif,
    Jpeg,
    Xml,
    Riff,
    Ico,
    Webp,
    Svg,
}

const KNOWN_TYPES: [(&[u8], ImageType); 8] = [
    (b"\x89PNG\x0D\x0A\x1A\x0A", ImageType::Png),
    (b"%!PS-Adobe-", ImageType::PostScript),
    (b"BM", ImageType::Bmp),
    (b"GIF8", ImageType::Gif),
    (b"\xFF\xD8\xFF", ImageType::Jpeg),
    (b"<?xml", ImageType::Xml),
    (b"RIFF", ImageType::Riff),
    (b"\x00\x00\x01\x00", ImageType::Ico),
];

/// "HDRLEN"
const HEADER: usize = 20;

impl ImageInfo {
    /// The type and the size of an image file; none for one of an unknown type.
    pub fn read(bytes: &[u8]) -> Option<(ImageType, Self)> {
        let kind = image_type(bytes)?;
        let (w, h) = match kind {
            ImageType::Png => pair(msb_first(bytes, 16, 4), msb_first(bytes, 20, 4)),
            ImageType::Bmp => bmp_size(bytes),
            ImageType::Gif => pair(lsb_first(bytes, 6, 2), lsb_first(bytes, 8, 2)),
            ImageType::Ico => pair(msb_first(bytes, 6, 1), msb_first(bytes, 7, 1)),
            ImageType::Webp => webp_size(bytes),
            ImageType::Jpeg => jpeg_size(bytes),
            ImageType::Svg => svg_size(bytes),
            ImageType::PostScript => ps_size(bytes),
            ImageType::Xml | ImageType::Riff => None,
        }
        .unwrap_or_default();
        let dpi = if kind == ImageType::PostScript { 72 } else { 0 };
        Some((kind, Self { w, h, dpi }))
    }
}

/// "imagetype"
fn image_type(bytes: &[u8]) -> Option<ImageType> {
    let header = bytes.get(..HEADER)?;
    let (_, kind) = KNOWN_TYPES
        .iter()
        .find(|(magic, _)| header.starts_with(magic))?;
    match kind {
        ImageType::Xml => {
            let rest = if header.contains(&b'>') {
                &bytes[HEADER..]
            } else {
                let end = bytes[HEADER..].iter().position(|&c| c == b'>');
                &bytes[end.map_or(bytes.len(), |end| HEADER + end + 1)..]
            };
            let is_svg = rest.windows(4).any(|tag| tag == b"<svg");
            Some(if is_svg {
                ImageType::Svg
            } else {
                ImageType::Xml
            })
        }
        ImageType::Riff if &header[8..12] == b"WEBP" => Some(ImageType::Webp),
        kind => Some(*kind),
    }
}

fn pair(w: Option<i32>, h: Option<i32>) -> Option<(f64, f64)> {
    Some((f64::from(w?), f64::from(h?)))
}

/// "get_int_lsb_first"
fn lsb_first(bytes: &[u8], start: usize, size: usize) -> Option<i32> {
    let digits = bytes.get(start..start.checked_add(size)?)?;
    to_i32(digits.iter().rev())
}

/// "get_int_msb_first"
fn msb_first(bytes: &[u8], start: usize, size: usize) -> Option<i32> {
    let digits = bytes.get(start..start.checked_add(size)?)?;
    to_i32(digits.iter())
}

fn to_i32<'a>(digits: impl Iterator<Item = &'a u8>) -> Option<i32> {
    let value = digits.fold(0u32, |value, &digit| value << 8 | u32::from(digit));
    i32::try_from(value).ok()
}

fn bmp_size(bytes: &[u8]) -> Option<(f64, f64)> {
    let part = |start| lsb_first(bytes, start, 2);
    let (x_msw, x_lsw, y_msw, y_lsw) = (part(16)?, part(18)?, part(20)?, part(22)?);
    pair(Some(x_msw << 16 | x_lsw), Some(y_msw << 16 | y_lsw))
}

fn webp_size(bytes: &[u8]) -> Option<(f64, f64)> {
    if bytes.get(15) == Some(&b'X') {
        return pair(lsb_first(bytes, 24, 4), lsb_first(bytes, 28, 4));
    }
    pair(lsb_first(bytes, 26, 2), lsb_first(bytes, 28, 2))
}

fn jpeg_size(bytes: &[u8]) -> Option<(f64, f64)> {
    let mut at = 0;
    loop {
        let marker = *bytes.get(at)?;
        at += 1;
        // "standalone_markers"
        if matches!(marker, 0xff | 0x01 | 0xd0..=0xd9) {
            continue;
        }
        if matches!(marker, 0xc0 | 0xc2) {
            return pair(msb_first(bytes, at + 5, 2), msb_first(bytes, at + 3, 2));
        }
        let length = usize::try_from(msb_first(bytes, at, 2)?).ok()?;
        // a length below 2 would lead back; two bytes were read before the skip
        at = (at + length).max(at + 1);
    }
}

fn ps_size(bytes: &[u8]) -> Option<(f64, f64)> {
    const MARK: &[u8] = b"%%BoundingBox:";
    bytes.split(|&c| c == b'\n').find_map(|line| {
        let start = line.windows(MARK.len()).position(|part| part == MARK)?;
        let text = String::from_utf8_lossy(&line[start + MARK.len()..]).into_owned();
        let mut numbers = text.split_ascii_whitespace().map(leading_int);
        let mut next = || numbers.next().flatten();
        let (lx, ly, ux, uy) = (next()?, next()?, next()?, next()?);
        pair(ux.checked_sub(lx), uy.checked_sub(ly))
    })
}

/// "%d"
fn leading_int(text: &str) -> Option<i32> {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let length = digits.bytes().take_while(u8::is_ascii_digit).count();
    text[..text.len() - digits.len() + length].parse().ok()
}

/// "svg_units_convert"
fn svg_units_convert(n: f64, unit: &[u8]) -> f64 {
    match unit {
        b"in" => (n * POINTS_PER_INCH).round(),
        b"px" => (n * POINTS_PER_INCH / 96.0).round(),
        b"pc" => (n * POINTS_PER_INCH / 6.0).round(),
        b"pt" | b"\"" => n.round(),
        b"cm" => (n * (POINTS_PER_INCH * 0.393700787)).round(),
        b"mm" => (n * (POINTS_PER_INCH * 0.0393700787)).round(),
        _ => 0.0,
    }
}

/// The first name="value" of small letters first, and what follows it.
fn find_attribute(s: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let mut i = 0;
    while i < s.len() {
        if !s[i].is_ascii_lowercase() {
            i += 1;
            continue;
        }
        let key = i;
        i += 1 + s[i + 1..]
            .iter()
            .take_while(|c| c.is_ascii_alphabetic())
            .count();
        if s[i..].starts_with(b"=\"") {
            let value = i + 2;
            let length = s[value..].iter().position(|&c| c == b'"')?;
            return Some((
                &s[key..i],
                &s[value..value + length],
                &s[value + length + 1..],
            ));
        }
    }
    None
}

/// "%lf%2s" or "%lf"
fn read_length(value: &[u8]) -> Option<f64> {
    let (n, length) = strtod(value);
    if length == 0 {
        return None;
    }
    let rest = value[length..].trim_ascii_start();
    let end = rest
        .iter()
        .take(2)
        .take_while(|c| !c.is_ascii_whitespace())
        .count();
    Some(svg_units_convert(
        n,
        if end == 0 { b"pt" } else { &rest[..end] },
    ))
}

/// "%*f %*f %lf %lf"
fn read_view_box(value: &[u8]) -> Option<(f64, f64)> {
    let mut rest = value;
    let mut next = || {
        let (n, length) = strtod(rest);
        rest = &rest[length..];
        (length > 0).then_some(n)
    };
    let (_, _, w, h) = (next()?, next()?, next()?, next()?);
    Some((w, h))
}

fn svg_size(bytes: &[u8]) -> Option<(f64, f64)> {
    let (mut hard_width, mut hard_height) = (None, None);
    let mut soft = None;
    for line in bytes.split(|&c| c == b'\n') {
        let mut rest = line;
        while let Some((key, value, after)) = find_attribute(rest) {
            rest = after;
            match key {
                b"width" => {
                    hard_width = read_length(value).or(hard_width);
                    if hard_height.is_some() {
                        break;
                    }
                }
                b"height" => {
                    hard_height = read_length(value).or(hard_height);
                    if hard_width.is_some() {
                        break;
                    }
                }
                b"viewBox" => soft = read_view_box(value).or(soft),
                _ => {}
            }
        }
        if let Some((w, h)) = soft {
            hard_width = hard_width.or(Some(w));
            hard_height = hard_height.or(Some(h));
        }
        if hard_width.is_some() && hard_height.is_some() {
            break;
        }
    }
    // an assertion there
    let whole = |size: Option<f64>| {
        let size = size.unwrap_or(0.0);
        if (0.0..=f64::from(i32::MAX)).contains(&size) {
            size.trunc()
        } else {
            0.0
        }
    };
    Some((whole(hard_width), whole(hard_height)))
}

/// Where "gvrender_usershape" puts an image that is to fill the polygon "a", for an output of "dpi".
pub(crate) fn place_image(
    info: ImageInfo,
    dpi: f64,
    a: &[Pointf],
    (scale, position): (&str, &str),
) -> Option<Boxf> {
    let dpi = if info.dpi == 0 {
        dpi
    } else {
        f64::from(info.dpi)
    };
    let points = |length: f64| f64::from(to_int(length * POINTS_PER_INCH / dpi));
    let (mut iw, mut ih) = (points(info.w), points(info.h));
    if iw <= 0.0 && ih <= 0.0 {
        return None;
    }
    let first = *a.first()?;
    let mut b = a.iter().fold(
        Boxf {
            ll: first,
            ur: first,
        },
        |b, p| Boxf {
            ll: Pointf::new(b.ll.x.min(p.x), b.ll.y.min(p.y)),
            ur: Pointf::new(b.ur.x.max(p.x), b.ur.y.max(p.y)),
        },
    );
    let (pw, ph) = (b.ur.x - b.ll.x, b.ur.y - b.ll.y);
    let (scalex, scaley) = (pw / iw, ph / ih);
    match scale.to_ascii_lowercase().as_str() {
        "width" => iw *= scalex,
        "height" => ih *= scaley,
        "both" => {
            iw *= scalex;
            ih *= scaley;
        }
        scale if mapbool(scale) => {
            let smaller = if scalex < scaley { scalex } else { scaley };
            iw *= smaller;
            ih *= smaller;
        }
        _ => {}
    }
    let position = position.to_ascii_lowercase();
    let known = ["tl", "tc", "tr", "ml", "mc", "mr", "bl", "bc", "br"];
    let position = if known.contains(&position.as_str()) {
        position.as_str()
    } else {
        "mc"
    };
    if iw < pw {
        match &position[1..] {
            "l" => b.ur.x = b.ll.x + iw,
            "r" => {
                b.ll.x += pw - iw;
                b.ur.x = b.ll.x + iw;
            }
            _ => {
                b.ll.x += (pw - iw) / 2.0;
                b.ur.x -= (pw - iw) / 2.0;
            }
        }
    }
    if ih < ph {
        match &position[..1] {
            "t" => b.ll.y = b.ur.y - ih,
            "b" => {
                b.ll.y += ih;
                b.ur.y = b.ll.y - ih;
            }
            _ => {
                b.ll.y += (ph - ih) / 2.0;
                b.ur.y -= (ph - ih) / 2.0;
            }
        }
    }
    if b.ll.x > b.ur.x {
        std::mem::swap(&mut b.ll.x, &mut b.ur.x);
    }
    if b.ll.y > b.ur.y {
        std::mem::swap(&mut b.ll.y, &mut b.ur.y);
    }
    Some(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_the_sizes_of_image_files() {
        // given
        let gif = b"GIF89a\x20\x01\x40\x00\0\0\0\0\0\0\0\0\0\0\0\0\0";
        let jpeg = b"\xff\xd8\xff\xe0\x00\x04ab\xff\xc0\x00\x11\x08\x00\x30\x00\x50\x03\0\0\0\0";
        let svg =
            b"<?xml version=\"1.0\"?>\n<svg viewBox=\"0 0 30 20\"\n width=\"96px\" height=\"1in\">";
        let boxed = b"<?xml version=\"1.0\"?>\n<svg viewBox=\"0 0 30 20\">\n<rect width=\"9\"/>";
        let files: [&[u8]; 5] = [
            gif,
            jpeg,
            svg,
            boxed,
            b"plain text, long enough for a header",
        ];
        // when
        let sizes =
            files.map(|file| ImageInfo::read(file).map(|(kind, info)| (kind, info.w, info.h)));
        // then
        let expected = [
            Some((ImageType::Gif, 288.0, 64.0)),
            Some((ImageType::Jpeg, 80.0, 48.0)),
            Some((ImageType::Svg, 30.0, 20.0)),
            Some((ImageType::Svg, 30.0, 20.0)),
            None,
        ];
        assert_eq!(sizes, expected);
    }

    #[test]
    fn should_place_an_image_in_its_polygon() {
        // given
        let info = ImageInfo {
            w: 20.0,
            h: 10.0,
            dpi: 0,
        };
        let polygon = [Pointf::new(0.0, 0.0), Pointf::new(100.0, 100.0)];
        let cases = [
            (("false", "mc"), [40.0, 45.0, 60.0, 55.0]),
            (("true", "mc"), [0.0, 25.0, 100.0, 75.0]),
            (("width", "tl"), [0.0, 90.0, 100.0, 100.0]),
            (("both", "br"), [0.0, 0.0, 100.0, 100.0]),
            (("", "br"), [80.0, 0.0, 100.0, 10.0]),
        ];
        for (how, expected) in cases {
            // when
            let b = place_image(info, 72.0, &polygon, how).unwrap();
            // then
            assert_eq!([b.ll.x, b.ll.y, b.ur.x, b.ur.y], expected, "{how:?}");
        }
    }
}
