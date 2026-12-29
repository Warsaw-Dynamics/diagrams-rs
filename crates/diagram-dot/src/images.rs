//! The image files that a graph names: read through the host, checked, and kept for the painter.

use super::notes::Notes;
use crate::scene::{ImageFormat, Point, Rect};
use crate::{IncludeRequest, Includes};
use diagram_scene::internal::decode_base64;
use graphviz_layout::{ImageInfo, ImageSizes, ImageType};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// For all images of a graph together; a painter keeps them decoded.
const MOST_BYTES: usize = 8 * 1024 * 1024;
const MOST_PIXELS: f64 = 32. * 1024. * 1024.;

/// Reads each file once, however often it is named.
#[derive(Clone)]
pub(super) struct ImageFiles(Rc<Store>);

struct Store {
    includes: Includes,
    source_name: Option<String>,
    /// Where files are looked for in place of the folder of the source.
    folders: RefCell<Vec<String>>,
    notes: Notes,
    bytes_left: Cell<usize>,
    pixels_left: Cell<f64>,
    known: RefCell<HashMap<String, Option<ImageFile>>>,
}

#[derive(Clone)]
pub(super) struct ImageFile {
    info: ImageInfo,
    pub(super) format: ImageFormat,
    pub(super) bytes: Arc<[u8]>,
}

type Checked<T> = Result<T, String>;

impl ImageFiles {
    pub(super) fn new(includes: Includes, source_name: Option<String>, notes: Notes) -> Self {
        Self(Rc::new(Store {
            includes,
            source_name,
            folders: RefCell::default(),
            notes,
            bytes_left: Cell::new(MOST_BYTES),
            pixels_left: Cell::new(MOST_PIXELS),
            known: RefCell::default(),
        }))
    }

    /// Looks for files in these folders, separated by colons.
    pub(super) fn search_in(&self, folders: &str) {
        let folders = folders.split(':').filter(|folder| !folder.is_empty());
        *self.0.folders.borrow_mut() = folders.map(str::to_owned).collect();
    }

    /// The image, or none after a note says why.
    pub(super) fn find(&self, name: &str) -> Option<ImageFile> {
        if let Some(known) = self.0.known.borrow().get(name) {
            return known.clone();
        }
        let image = self.0.open(name).map_err(|reason| {
            let note = format!("the image {name:?} was left out: {reason}");
            self.0.notes.add(note);
        });
        let image = image.ok();
        let mut known = self.0.known.borrow_mut();
        known.insert(name.to_owned(), image.clone());
        image
    }
}

impl ImageSizes for ImageFiles {
    fn image_info(&self, name: &str) -> Option<ImageInfo> {
        self.find(name).map(|image| image.info)
    }
}

impl Store {
    fn open(&self, name: &str) -> Checked<ImageFile> {
        let bytes = self.read(name)?;
        let image = check(bytes)?;
        let bytes_left = self.bytes_left.get().checked_sub(image.bytes.len());
        let pixels_left = self.pixels_left.get() - image.info.w * image.info.h;
        let Some(bytes_left) = bytes_left.filter(|_| pixels_left >= 0.) else {
            return Err("the images of the graph are too large".into());
        };
        self.bytes_left.set(bytes_left);
        self.pixels_left.set(pixels_left);
        Ok(image)
    }

    fn read(&self, name: &str) -> Checked<Vec<u8>> {
        let ask = |path: &str| {
            let from = self.source_name.as_deref();
            self.includes.resolve_image(&IncludeRequest { path, from })
        };
        let folders = self.folders.borrow();
        if folders.is_empty() || name.starts_with('/') {
            return ask(name);
        }
        let mut refusal = String::new();
        for folder in folders.iter() {
            match ask(&format!("{folder}/{name}")) {
                Ok(bytes) => return Ok(bytes),
                Err(reason) => refusal = reason,
            }
        }
        Err(refusal)
    }
}

/// Lets only files pass that painters draw as they are.
fn check(bytes: Vec<u8>) -> Checked<ImageFile> {
    let (kind, info) = ImageInfo::read(&bytes).ok_or("its type is not known")?;
    let (format, bytes) = match kind {
        ImageType::Png => (ImageFormat::Png, bytes),
        ImageType::Jpeg => (ImageFormat::Jpeg, bytes),
        ImageType::Gif => (ImageFormat::Gif, keep_first_picture(bytes)?),
        ImageType::Svg => (ImageFormat::Svg, check_svg(bytes)?),
        _ => return Err("images of its type are not drawn".into()),
    };
    if info.w <= 0. || info.h <= 0. {
        return Err("its size cannot be read".into());
    }
    let bytes = bytes.into();
    Ok(ImageFile {
        info,
        format,
        bytes,
    })
}

/// A GIF without what follows its first picture: painters would decode a whole animation.
fn keep_first_picture(mut bytes: Vec<u8>) -> Checked<Vec<u8>> {
    const HEADER: usize = 13;
    const DESCRIPTOR: usize = 10;
    let end = |bytes: &[u8]| {
        let mut at = HEADER + color_table_size(*bytes.get(10)?);
        while *bytes.get(at)? == b'!' {
            at = skip_blocks(bytes, at + 2)?;
        }
        let is_picture = *bytes.get(at)? == b',';
        let table = color_table_size(*bytes.get(at + DESCRIPTOR - 1)?);
        // one byte before the blocks says how they are packed
        let end = skip_blocks(bytes, at + DESCRIPTOR + table + 1)?;
        is_picture.then_some(end)
    };
    let end = end(&bytes).ok_or("it is no whole GIF")?;
    bytes.truncate(end);
    bytes.push(b';');
    Ok(bytes)
}

fn color_table_size(flags: u8) -> usize {
    match flags & 0x80 {
        0 => 0,
        _ => 3 << ((flags & 7) + 1),
    }
}

/// Behind the empty block that ends a row of blocks.
fn skip_blocks(bytes: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let size = usize::from(*bytes.get(at)?);
        at += size + 1;
        if size == 0 {
            return Some(at);
        }
    }
}

/// Refuses an SVG document that loads files or that takes a painter far more work than its size suggests.
fn check_svg(bytes: Vec<u8>) -> Checked<Vec<u8>> {
    const COSTLY: [&str; 6] = [
        "use",
        "filter",
        "pattern",
        "mask",
        "foreignobject",
        "script",
    ];
    let text = String::from_utf8(bytes).map_err(|_| "it is not UTF-8 text")?;
    let lower = text.to_ascii_lowercase();
    let mut tags = lower.split('<').skip(1).map(tag_name);
    if let Some(tag) = tags.find(|tag| COSTLY.contains(tag)) {
        return Err(format!("SVG images with <{tag}> are not drawn"));
    }
    // a backslash could hide a word of a style sheet
    let is_hiding = ["<!entity", "@import", "\\"]
        .iter()
        .any(|word| lower.contains(word));
    let is_quote = |ch: char| ch.is_whitespace() || matches!(ch, '=' | '"' | '\'');
    let mut targets = ["href", "url("]
        .iter()
        .flat_map(|start| lower.split(start).skip(1))
        .map(|text| text.trim_start_matches(is_quote));
    let is_inside = |target: &str| target.starts_with('#') || target.starts_with(DATA);
    if is_hiding || !targets.all(is_inside) {
        return Err("it refers to something outside of it".into());
    }
    check_data(&text, &lower)?;
    Ok(text.into_bytes())
}

const DATA: &str = "data:image/";

/// Refuses an SVG document with images inside that a painter would need much memory for. `lower` is `text` in lower case.
fn check_data(text: &str, lower: &str) -> Checked<()> {
    const MOST_PIXELS: f64 = 4. * 1024. * 1024.;
    let mut pixels = 0.;
    for (start, _) in lower.match_indices(DATA) {
        let data = text[start..].split(['"', '\'']).next().unwrap_or_default();
        let data = data
            .split_once(";base64,")
            .map(|(_, data)| data.split_whitespace().collect::<String>());
        let bytes = data.and_then(|data| decode_base64(&data));
        let (kind, info) = bytes
            .and_then(|bytes| ImageInfo::read(&bytes))
            .ok_or("an image inside it cannot be read")?;
        if !matches!(kind, ImageType::Png | ImageType::Jpeg | ImageType::Gif) {
            return Err("images of the type of one inside it are not drawn".into());
        }
        pixels += info.w * info.h;
    }
    if pixels > MOST_PIXELS {
        return Err("the images inside it are too large".into());
    }
    Ok(())
}

/// Without a prefix such as "svg:".
fn tag_name(tag: &str) -> &str {
    let end = tag.find(|ch: char| ch.is_whitespace() || matches!(ch, '/' | '>'));
    let name = &tag[..end.unwrap_or(tag.len())];
    name.rsplit(':').next().unwrap_or(name)
}

impl ImageFile {
    /// As large as fits into `area`: at its upper left corner, or in the middle of a turned page.
    pub(super) fn fit(&self, area: Rect, align: ImageAlign) -> Rect {
        let ImageInfo { w, h, .. } = self.info;
        let scale = (area.width / w).min(area.height / h);
        let (width, height) = (w * scale, h * scale);
        let share = match align {
            ImageAlign::Corner => 0.,
            ImageAlign::Middle => 0.5,
        };
        let corner = Point::new(
            area.x + (area.width - width) * share,
            area.y + (area.height - height) * share,
        );
        Rect::new(corner, width, height)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ImageAlign {
    Corner,
    Middle,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The heads of PNG files of 16 by 16 and of 65,535 by 65,535 pixels.
    const SMALL: &str =
        "<image href='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAIAAAA='/>";
    const HUGE: &str =
        "<image href='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAA//8AAP//CAIAAAA='/>";
    const HEAD: &str = "<?xml version=\"1.0\"?>\n<svg width=\"10\" height=\"10\">";

    #[test]
    fn should_refuse_svg_images_that_reach_outside_or_repeat_themselves() {
        for (content, is_drawn) in [
            ("<rect width=\"3\"/>", true),
            ("<rect fill=\"url(#g)\"/>", true),
            (SMALL, true),
            (HUGE, false),
            ("<image xlink:href=\"data:image/png;base64,AA==\"/>", false),
            ("<image href=\"/etc/passwd\"/>", false),
            ("<image href = '//host/share.png'/>", false),
            ("<image href=\"&#47;a.png\"/>", false),
            ("<image href=\"data:image/svg+xml;base64,AA==\"/>", false),
            ("<rect style=\"fill:url( 'http://a.test/#g')\"/>", false),
            ("<svg:use href=\"#a\"/>", false),
        ] {
            // when
            let checked = check(format!("{HEAD}{content}</svg>").into_bytes());
            // then
            assert_eq!(checked.is_ok(), is_drawn, "{content}");
        }
    }

    #[test]
    fn should_keep_only_the_first_picture_of_a_gif() {
        // given
        let start = b"GIF89a\x02\0\x02\0\0\0\0!\xf9\x04\0\0\0\0\0".as_slice();
        let picture = b",\0\0\0\0\x02\0\x02\0\0\x02\x02\x44\x01\0".as_slice();
        // when
        let kept = keep_first_picture([start, picture, picture, b";"].concat());
        let broken = keep_first_picture([start, &picture[..9]].concat());
        // then
        assert_eq!(kept, Ok([start, picture, b";"].concat()));
        assert!(broken.is_err());
    }
}
