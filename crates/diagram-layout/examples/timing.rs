//! Times the layout of a large graph: `cargo run --release --example timing -- [nodes] [edges]`.

#[path = "../tests/support/random.rs"]
#[allow(dead_code)] // the other graphs are for the tests
mod random;

use std::error::Error;
use std::time::Instant;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args()
        .skip(1)
        .map(|argument| argument.parse::<usize>());
    let nodes = arguments.next().unwrap_or(Ok(1000))?;
    let edges = arguments.next().unwrap_or(Ok(2000))?;
    for (name, graph) in [
        ("mostly short edges", random::make_large_graph(nodes, edges)),
        ("random edges", random::make_tangle(nodes, edges)),
        ("clusters", random::make_clustered(nodes, edges)),
    ] {
        let start = Instant::now();
        let layout = diagram_layout::layout(&graph, &|| false)?;
        let (time, bounds) = (start.elapsed(), layout.bounds);
        println!(
            "{nodes} nodes, {edges} edges, {name}: {time:?}, {:.0} x {:.0}",
            bounds.width, bounds.height
        );
    }
    Ok(())
}
