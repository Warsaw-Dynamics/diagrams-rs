use resvg::{
    tiny_skia::{Color, Pixmap, Transform},
    usvg::{self, fontdb},
};
use std::{
    path::Path,
    sync::{Arc, LazyLock},
};

const MAX_SIDE: f32 = 4096.0;

/// Paints an SVG on white, scaled down when a side exceeds 4096 pixels.
pub fn rasterise(svg: &str) -> Result<Pixmap, String> {
    let tree = usvg::Tree::from_str(svg, &options())
        .map_err(|error| format!("raster: cannot parse the SVG: {error}"))?;
    let size = tree.size();
    let scale = (MAX_SIDE / size.width().max(size.height())).min(1.0);
    let width = (size.width() * scale).ceil() as u32;
    let height = (size.height() * scale).ceil() as u32;
    let mut pixmap = new_canvas(width, height)?;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap)
}

/// A white canvas.
pub fn new_canvas(width: u32, height: u32) -> Result<Pixmap, String> {
    let mut pixmap = Pixmap::new(width, height)
        .ok_or_else(|| format!("raster: cannot allocate {width}x{height} pixels"))?;
    pixmap.fill(Color::WHITE);
    Ok(pixmap)
}

pub fn encode(pixmap: &Pixmap) -> Result<Vec<u8>, String> {
    pixmap
        .encode_png()
        .map_err(|error| format!("raster: cannot encode a PNG: {error}"))
}

fn options() -> usvg::Options<'static> {
    static FONTS: LazyLock<Arc<fontdb::Database>> = LazyLock::new(|| Arc::new(load_fonts()));
    usvg::Options {
        fontdb: Arc::clone(&FONTS),
        ..usvg::Options::default()
    }
}

/// Liberation for the generic families, the system's fonts for other names and scripts.
fn load_fonts() -> fontdb::Database {
    let mut fonts = fontdb::Database::new();
    fonts.load_fonts_dir(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/diagram-web/fonts"),
    );
    fonts.load_system_fonts();
    fonts.set_sans_serif_family("Liberation Sans");
    fonts.set_serif_family("Liberation Serif");
    fonts.set_monospace_family("Liberation Mono");
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_scale_a_huge_drawing_down() {
        // given
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="8192" height="100"/>"#;

        // when
        let pixmap = rasterise(svg).unwrap();

        // then
        assert_eq!((pixmap.width(), pixmap.height()), (4096, 50));
    }
}
