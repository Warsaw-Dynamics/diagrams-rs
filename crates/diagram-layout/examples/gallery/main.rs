//! Writes sample layouts as SVG and PNG: `cargo run --example gallery -- <directory> [file.txt ...]`.
//! The files hold graphs in the notation of `tests/support/notation.rs`; without any, the built-in samples are drawn.
//! `seed:7`, `seed:7:ortho`, `seed:7:polyline` and `seed:7:straight` draw the random graphs of the tests.

#[path = "../../tests/support/notation.rs"]
mod notation;
#[path = "../../tests/support/random.rs"]
#[allow(dead_code)] // timing graphs are for the tests
mod random;
mod samples;
mod svg;

use std::error::Error;
use std::path::{Path, PathBuf};

use diagram_layout::{EdgeStyle, Graph};

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args_os().skip(1).map(PathBuf::from);
    let directory = arguments
        .next()
        .ok_or("usage: gallery <directory> [file.txt ...]")?;
    std::fs::create_dir_all(&directory)?;
    let (seeds, files): (Vec<PathBuf>, Vec<PathBuf>) =
        arguments.partition(|name| name.to_string_lossy().starts_with("seed:"));
    for seed in &seeds {
        draw_seed(&directory, &seed.to_string_lossy())?;
    }
    if files.is_empty() && seeds.is_empty() {
        for (name, text) in samples::SAMPLES {
            draw(&directory.join(name), text)?;
        }
    }
    for file in files {
        let name = file.file_stem().ok_or("a file without a name")?;
        draw(&directory.join(name), &std::fs::read_to_string(&file)?)?;
    }
    Ok(())
}

fn draw_seed(directory: &Path, name: &str) -> Result<(), Box<dyn Error>> {
    let mut words = name.split(':').skip(1);
    let seed: u64 = words.next().ok_or("seed: needs a number")?.parse()?;
    let style = match words.next() {
        None => EdgeStyle::Splines,
        Some("ortho") => EdgeStyle::Orthogonal,
        Some("polyline") => EdgeStyle::Polyline,
        Some("straight") => EdgeStyle::Straight,
        Some(other) => return Err(format!("unknown edge style: {other}").into()),
    };
    let graph = random::make_graph(seed, style);
    draw_graph(
        &directory.join(name.replace(':', "_")),
        &graph,
        &svg::Texts::of_ids(&graph),
    )
}

fn draw(target: &Path, text: &str) -> Result<(), Box<dyn Error>> {
    draw_graph(target, &notation::read(text), &svg::Texts::read(text))
}

fn draw_graph(target: &Path, graph: &Graph, texts: &svg::Texts) -> Result<(), Box<dyn Error>> {
    let layout = diagram_layout::layout(graph, &|| false)?;
    let svg = svg::write(graph, &layout, texts);
    std::fs::write(target.with_extension("svg"), &svg)?;
    let mut options = resvg::usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    options.fontdb_mut().set_sans_serif_family("DejaVu Sans");
    let tree = resvg::usvg::Tree::from_str(&svg, &options)?;
    let size = tree.size().to_int_size();
    let mut pixels =
        resvg::tiny_skia::Pixmap::new(size.width(), size.height()).ok_or("the drawing is empty")?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixels.as_mut(),
    );
    pixels.save_png(target.with_extension("png"))?;
    println!("{}", target.with_extension("svg").display());
    Ok(())
}
