//! Blocks in the languages of other programs, and diagrams inside labels.
use diagram_plantuml::{RenderOptions, RenderedDiagram, render};

fn draw(source: &str) -> RenderedDiagram {
    let options = RenderOptions::default();
    render(source, &options).unwrap_or_else(|error| panic!("{source}\n{error}"))
}

fn count(svg: &str, kind: &str) -> usize {
    svg.matches(&format!("data-kind=\"{kind}\"")).count()
}

#[test]
fn should_draw_boxes_lines_and_text_of_ditaa() {
    // given
    let source = "@startditaa\n+------+   /----\\\n| cBLU |-=>|{s} |\n| Shop |   |    |\n+------+   \\----/\n@endditaa";
    // when
    let drawn = draw(source);
    // then
    assert_eq!(drawn.family, "ditaa");
    let kinds = ["ditaa-shape", "ditaa-shadow", "ditaa-line", "ditaa-text"];
    assert_eq!(kinds.map(|kind| count(&drawn.svg, kind)), [2, 2, 1, 1]);
    assert!(drawn.svg.contains("#5555bb") && drawn.svg.contains("stroke-dasharray"));
}

#[test]
fn should_follow_the_options_after_startditaa() {
    // given
    let body = "+--+\n|  |\n+--+\n@endditaa";
    // when
    let plain = draw(&format!("@startditaa\n{body}"));
    let bare = draw(&format!("@startditaa(--no-shadows, scale=2)\n{body}"));
    // then
    let shadows = [&plain, &bare].map(|drawn| count(&drawn.svg, "ditaa-shadow"));
    assert_eq!(shadows, [1, 0]);
}

#[test]
fn should_survive_a_large_ditaa_grid() {
    // given
    let rows = vec!["+-".repeat(60); 40].join("\n");
    // when
    let result = render(
        &format!("@startditaa\n{rows}\n@endditaa"),
        &RenderOptions::default(),
    );
    // then
    assert!(result.is_ok() || result.unwrap_err().to_string().contains("limit"));
}

#[test]
fn should_draw_a_dot_graph() {
    // given
    let source = "@startdot\ndigraph g {\n  a -> b [label=\"go\"];\n}\n@enddot";
    // when
    let drawn = draw(source);
    // then
    assert_eq!(drawn.family, "dot");
    let kinds = ["graph-node", "graph-edge"].map(|kind| count(&drawn.svg, kind));
    assert_eq!(kinds, [2, 1]);
}

#[test]
fn should_show_formulas_as_text() {
    for word in ["math", "latex"] {
        // given
        let source = format!("@start{word}\ncolor red\nsum_(i=0)^n x\n@end{word}");
        // when
        let drawn = draw(&source);
        // then
        assert!(drawn.svg.contains("sum_(i=0)^n x") && drawn.svg.contains("#ff0000"));
        assert_eq!(drawn.diagnostics.len(), 1, "{:?}", drawn.diagnostics);
    }
}

#[test]
fn should_draw_a_diagram_inside_a_label() {
    // given
    let label = "{{salt\n{+\nName | \"Ada  \"\n[Save]\n}\n}}";
    let sources = [
        format!("@startuml\nA -> B\nnote left\nbefore\n{label}\nend note\n@enduml"),
        format!("@startuml\nclass A\nnote left of A\nbefore\n{label}\nend note\n@enduml"),
        format!("@startuml\nstart\n:before\n{label};\n@enduml"),
    ];
    for source in sources {
        // when
        let drawn = draw(&source);
        // then
        let has_words = ["before", "Ada", "Save"].map(|word| drawn.svg.contains(word));
        assert_eq!(has_words, [true; 3], "{source}");
        assert!(!drawn.svg.contains(">[Save]<"), "{source}");
        assert!(drawn.diagnostics.is_empty(), "{:?}", drawn.diagnostics);
    }
}

#[test]
fn should_say_why_a_diagram_inside_a_label_is_missing() {
    // given
    let inner = "{{mindmap\n*:deep\n{{json\n1\n}}\n;\n}}";
    let nested = format!(
        "note left\n{{{{\nA -> B\nlegend\n{{{{\nA -> B\ntitle\n{inner}\nend title\n}}}}\nend legend\n}}}}\nend note\n"
    );
    for label in ["note left\n{{json\n{ : }\n}}\nend note\n", &nested] {
        // when
        let drawn = draw(&format!("@startuml\nA -> B\n{label}@enduml"));
        // then
        let diagnostics = drawn.diagnostics.join(" ");
        assert!(diagnostics.contains("inside a label"), "{diagnostics}");
    }
}
