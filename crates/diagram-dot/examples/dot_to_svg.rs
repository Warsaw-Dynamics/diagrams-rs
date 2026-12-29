//! Writes the SVG of a DOT file: `cargo run -p diagram-dot --example dot_to_svg -- graph.dot > graph.svg`
use diagram_dot::{RenderOptions, render};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("expected the path of a DOT file")?;
    let drawn = render(&std::fs::read_to_string(path)?, &RenderOptions::default())?;
    for remark in &drawn.diagnostics {
        eprintln!("{remark}");
    }
    print!("{}", drawn.svg);
    Ok(())
}
