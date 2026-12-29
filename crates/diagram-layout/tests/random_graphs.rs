//! Invariants on seeded pseudo-random graphs.

mod support;

use diagram_layout::{EdgeStyle, layout};
use support::invariants::find_violation;
use support::random::make_graph;

const SEEDS: std::ops::Range<u64> = 0..5000;

fn check_style(style: EdgeStyle) {
    let mut violations = Vec::new();
    for seed in SEEDS {
        // given
        let graph = make_graph(seed, style);
        // when
        let result = layout(&graph, &|| false);
        // then
        let violation = match &result {
            Ok(drawing) => find_violation(&graph, drawing),
            Err(error) => Some(error.to_string()),
        };
        violations.extend(violation.map(|violation| format!("seed {seed}: {violation}")));
    }
    assert!(
        violations.is_empty(),
        "{} violations:\n{}",
        violations.len(),
        violations.join("\n")
    );
}

#[test]
fn should_keep_all_invariants_with_splines() {
    check_style(EdgeStyle::Splines);
}

#[test]
fn should_keep_all_invariants_with_polylines() {
    check_style(EdgeStyle::Polyline);
}

#[test]
fn should_keep_all_invariants_with_orthogonal_edges() {
    check_style(EdgeStyle::Orthogonal);
}

#[test]
fn should_keep_all_invariants_with_straight_edges() {
    check_style(EdgeStyle::Straight);
}
