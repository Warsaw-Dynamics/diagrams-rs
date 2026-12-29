use crate::{
    cli::{Only, RenderJob, SheetOptions},
    corpus::{self, Entry},
    original, pool, raster,
    report::Outcome,
    worker,
};
use resvg::tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
use std::path::Path;

const COLUMN: u32 = 900;
const MAX_HEIGHT: f32 = 1100.0;
const MARGIN: u32 = 12;
const LABEL: u32 = 26;

struct Pair {
    label: String,
    ours: Pixmap,
    theirs: Pixmap,
}

/// Writes `sheet-NNN.png` pages with our picture on the left and the original's on the right.
pub fn write_pages(options: &SheetOptions) -> Result<(), String> {
    let scratch =
        tempfile::tempdir().map_err(|error| format!("cannot create a folder: {error}"))?;
    let entries = spread(choose(options)?, options.limit);
    let pairs = pool::map(&entries, options.workers.jobs, |entry| {
        load_pair(entry, options, scratch.path())
    })
    .into_iter()
    .collect::<Result<Vec<_>, String>>()?;
    for (index, page) in pairs.chunks(options.per_page).enumerate() {
        let path = options.out.join(format!("sheet-{:03}.png", index + 1));
        worker::write_file(&path, &raster::encode(&draw_page(page)?)?)?;
        println!("{}", path.display());
        for pair in page {
            println!("  {}", pair.label);
        }
    }
    Ok(())
}

fn choose(options: &SheetOptions) -> Result<Vec<Entry>, String> {
    let entries = corpus::load(&options.selection)?;
    let Some(only) = options.only else {
        return Ok(entries);
    };
    let keep = pool::map(&entries, options.workers.jobs, |entry| {
        let job = RenderJob {
            source: entry.file.clone(),
            root: None,
            stdlib: None,
            svg: None,
            png: None,
        };
        worker::render_isolated(&job, &options.workers)
            .map(|outcome| (outcome == Outcome::Rendered) == (only == Only::Rendered))
    });
    let kept = entries
        .into_iter()
        .zip(keep)
        .filter_map(|(entry, keep)| match keep {
            Ok(true) => Some(Ok(entry)),
            Ok(false) => None,
            Err(error) => Some(Err(error)),
        });
    kept.collect()
}

/// At most `limit` items at even distances.
fn spread<T>(items: Vec<T>, limit: usize) -> Vec<T> {
    let step = (items.len() as f64 / limit as f64).max(1.0);
    let mut next = 0.0;
    items
        .into_iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let chosen = index as f64 >= next;
            next += if chosen { step } else { 0.0 };
            chosen.then_some(item)
        })
        .collect()
}

fn load_pair(entry: &Entry, options: &SheetOptions, scratch: &Path) -> Result<Pair, String> {
    let root = options.selection.corpus.join("files");
    let include_root = if root.is_dir() {
        root
    } else {
        options.selection.corpus.clone()
    };
    let theirs = original::load(entry, &include_root, &options.refs)
        .or_else(|message| draw_message(&message))?;
    Ok(Pair {
        label: format!("{} ({})", entry.path, entry.family),
        ours: load_ours(entry, options, scratch)?,
        theirs,
    })
}

fn load_ours(entry: &Entry, options: &SheetOptions, scratch: &Path) -> Result<Pixmap, String> {
    let png = scratch.join(format!("{}.png", entry.path));
    let job = RenderJob {
        source: entry.file.clone(),
        root: None,
        stdlib: None,
        svg: None,
        png: Some(png.clone()),
    };
    match worker::render_isolated(&job, &options.workers)? {
        Outcome::Rendered => Pixmap::load_png(&png)
            .map_err(|error| format!("cannot decode our {}: {error}", png.display())),
        outcome => draw_message(&format!("{}: {}", outcome.status(), outcome.message())),
    }
}

fn draw_message(message: &str) -> Result<Pixmap, String> {
    let characters: Vec<char> = message.chars().take(900).collect();
    let lines: String = characters
        .chunks(100)
        .enumerate()
        .map(|(index, line)| {
            draw_line(&line.iter().collect::<String>(), 18 + 18 * index, "#b00020")
        })
        .collect();
    let height = 12 + 18 * characters.len().div_ceil(100).max(1);
    draw_text(&lines, height)
}

fn draw_label(label: &str) -> Result<Pixmap, String> {
    draw_text(&draw_line(label, 18, "#000080"), LABEL as usize)
}

fn draw_line(text: &str, y: usize, colour: &str) -> String {
    let safe: String = text
        .chars()
        .map(|character| match character {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            _ if character.is_control() => " ".into(),
            _ => character.to_string(),
        })
        .collect();
    format!(r#"<text x="4" y="{y}" fill="{colour}">{safe}</text>"#)
}

fn draw_text(lines: &str, height: usize) -> Result<Pixmap, String> {
    raster::rasterise(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{COLUMN}" height="{height}" font-family="sans-serif" font-size="14">{lines}</svg>"#
    ))
}

fn draw_page(pairs: &[Pair]) -> Result<Pixmap, String> {
    let heights: Vec<u32> = pairs.iter().map(row_height).collect();
    let width = 2 * COLUMN + 3 * MARGIN;
    let mut page = raster::new_canvas(width, heights.iter().sum())?;
    let mut top = 0;
    for (pair, height) in pairs.iter().zip(&heights) {
        draw_pair(&mut page, pair, top)?;
        top += height;
    }
    Ok(page)
}

fn row_height(pair: &Pair) -> u32 {
    let tallest = scaled_height(&pair.ours).max(scaled_height(&pair.theirs));
    LABEL + tallest.ceil() as u32 + 2 * MARGIN
}

fn draw_pair(page: &mut Pixmap, pair: &Pair, top: u32) -> Result<(), String> {
    let pictures = top + LABEL + MARGIN / 2;
    draw_scaled(page, &draw_label(&pair.label)?, (MARGIN, top));
    draw_scaled(page, &pair.ours, (MARGIN, pictures));
    draw_scaled(page, &pair.theirs, (2 * MARGIN + COLUMN, pictures));
    Ok(())
}

fn scale(picture: &Pixmap) -> f32 {
    (COLUMN as f32 / picture.width() as f32)
        .min(MAX_HEIGHT / picture.height() as f32)
        .min(1.0)
}

fn scaled_height(picture: &Pixmap) -> f32 {
    picture.height() as f32 * scale(picture)
}

fn draw_scaled(page: &mut Pixmap, picture: &Pixmap, (x, y): (u32, u32)) {
    let paint = PixmapPaint {
        quality: FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    let scale = scale(picture);
    let place = Transform::from_scale(scale, scale).post_translate(x as f32, y as f32);
    page.draw_pixmap(0, 0, picture.as_ref(), &paint, place, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_spread_the_choice_over_all_items() {
        // given
        let items: Vec<usize> = (0..100).collect();

        // when
        let chosen = spread(items, 4);

        // then
        assert_eq!(chosen, [0, 25, 50, 75]);
    }

    #[test]
    fn should_place_both_pictures_on_a_page() {
        // given
        let pair = Pair {
            label: "a <b> & c".into(),
            ours: draw_message("ours").unwrap(),
            theirs: raster::new_canvas(1800, 400).unwrap(),
        };

        // when
        let page = draw_page(&[pair]).unwrap();

        // then
        assert_eq!(page.width(), 2 * COLUMN + 3 * MARGIN);
        assert_eq!(page.height(), LABEL + 200 + 2 * MARGIN);
    }
}
