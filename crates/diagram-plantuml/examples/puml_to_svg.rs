//! Writes the SVG of a PlantUML file: `cargo run -p diagram-plantuml --example puml_to_svg -- order.puml > order.svg`
use diagram_plantuml::{RenderOptions, render};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("expected the path of a PlantUML file")?;
    let drawn = render(&std::fs::read_to_string(path)?, &RenderOptions::default())?;
    for remark in &drawn.diagnostics {
        eprintln!("{remark}");
    }
    print!("{}", drawn.svg);
    Ok(())
}
