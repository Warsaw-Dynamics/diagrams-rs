//! DOT sources through the public API.

use diagram_dot::scene::{Color, Element, Font, Scene, Shape, TextFit, TextMetrics, TextRun, Turn};
use diagram_dot::{
    IncludeRequest, IncludeResolver, IncludedSource, Includes, RenderError, RenderLimits,
    RenderOptions, RenderedScene, TextMeasurement, TextMeasurer, decode, list_graphs, render,
    render_scene,
};
use std::sync::Arc;

fn options() -> RenderOptions {
    RenderOptions::default()
}

fn draw(source: &str) -> RenderedScene {
    render_scene(source, &options()).unwrap()
}

fn runs(scene: &Scene) -> impl Iterator<Item = &TextRun> {
    let shapes = scene.elements.iter().flat_map(|element| &element.shapes);
    shapes.filter_map(|shape| match shape {
        Shape::Text(run) => Some(run),
        _ => None,
    })
}

fn texts(scene: &Scene) -> Vec<&str> {
    runs(scene).map(|run| run.text.as_str()).collect()
}

fn count(scene: &Scene, kind: &str) -> usize {
    scene
        .elements
        .iter()
        .filter(|element| element.kind == kind)
        .count()
}

fn find<'a>(scene: &'a Scene, label: &str) -> &'a Element {
    let holds = |element: &&Element| {
        let is_label = |shape: &Shape| matches!(shape, Shape::Text(run) if run.text == label);
        element.shapes.iter().any(is_label)
    };
    scene.elements.iter().find(holds).unwrap()
}

/// Where the text of a label starts.
fn place(scene: &Scene, label: &str) -> (f64, f64) {
    let start = |shape: &Shape| match shape {
        Shape::Text(run) if run.text == label => Some((run.origin.x, run.origin.y)),
        _ => None,
    };
    find(scene, label).shapes.iter().find_map(start).unwrap()
}

#[test]
fn should_draw_nodes_edges_and_clusters() {
    // given
    let source = "digraph { subgraph cluster_a { label=Group; a -> b } b -> c [label=next] }";
    // when
    let drawn = draw(source);
    // then
    assert_eq!(count(&drawn.scene, "graph-node"), 3);
    assert_eq!(count(&drawn.scene, "graph-edge"), 2);
    assert_eq!(count(&drawn.scene, "graph-cluster"), 1);
    assert!(
        ["a", "b", "c", "next", "Group"]
            .iter()
            .all(|text| texts(&drawn.scene).contains(text))
    );
    assert_eq!(drawn.diagnostics, Vec::<String>::new());
}

#[test]
fn should_write_dot_as_svg() {
    // given
    let source = "digraph { a -> b }";
    // when
    let svg = render(source, &options()).unwrap().svg;
    // then
    assert!(svg.starts_with("<svg") && svg.contains(">a<"));
}

#[test]
fn should_follow_rankdir() {
    // given
    let source = |direction: &str| format!("digraph {{ rankdir={direction}; first -> second }}");
    // when
    let across = draw(&source("LR")).scene;
    let up = draw(&source("BT")).scene;
    // then
    assert!(place(&across, "first").0 < place(&across, "second").0);
    assert_eq!(place(&across, "first").1, place(&across, "second").1);
    assert!(place(&up, "first").1 > place(&up, "second").1);
}

#[test]
fn should_pass_rank_on_to_inner_subgraphs() {
    // given
    let source = "graph { a -- b -- c; rank=same {a -- b} }";
    // when
    let scene = draw(source).scene;
    // then
    assert_eq!(place(&scene, "a").1, place(&scene, "b").1);
    assert!(place(&scene, "b").1 < place(&scene, "c").1);
}

#[test]
fn should_list_graphs_and_draw_the_chosen_one() {
    // given
    let source = "digraph one { a } graph two { b -- c }";
    let options = RenderOptions {
        diagram: 1,
        ..options()
    };
    // when
    let graphs = list_graphs(source, &RenderLimits::default()).unwrap();
    let drawn = render_scene(source, &options).unwrap();
    // then
    let names: Vec<_> = graphs
        .iter()
        .map(|graph| (graph.name.as_str(), graph.is_directed))
        .collect();
    assert_eq!(names, [("one", true), ("two", false)]);
    assert_eq!(texts(&drawn.scene), ["b", "c"]);
}

#[test]
fn should_draw_without_what_it_does_not_know() {
    // given
    let source = "digraph { a [shape=blob, wobble=3, color=nocolour]; a -> b [arrowhead=zigzag] }";
    // when
    let drawn = draw(source);
    // then
    assert_eq!(texts(&drawn.scene), ["a", "b"]);
    for word in ["blob", "wobble", "nocolour", "zigzag"] {
        assert!(
            drawn.diagnostics.iter().any(|note| note.contains(word)),
            "{word}: {:?}",
            drawn.diagnostics
        );
    }
}

#[test]
fn should_draw_files_for_other_layouts_in_layers_and_say_so() {
    // given
    let source = "graph { layout=neato; a -- b -- c }";
    // when
    let drawn = draw(source);
    // then
    assert_eq!(count(&drawn.scene, "graph-edge"), 2);
    assert!(drawn.diagnostics.iter().any(|note| note.contains("neato")));
}

#[test]
fn should_draw_what_the_layout_of_dot_returns() {
    // given
    let source = r##"digraph { bgcolor="#102030"; node [shape=box, style="filled,dashed", fillcolor=GREEN, penwidth=2]; a -> b }"##;
    // when
    let scene = draw(source).scene;
    // then
    assert_eq!((scene.bounds.width, scene.bounds.height), (62., 116.));
    assert_eq!(scene.background, Some(Color::from_rgb(0x102030).into()));
    let Some(Shape::Path(frame)) = find(&scene, "a").shapes.first() else {
        panic!("{:?}", find(&scene, "a").shapes);
    };
    assert_eq!(frame.style.fill, Some(Color::from_rgb(0x008000).into()));
    let stroke = frame.style.stroke.as_ref().unwrap();
    assert_eq!(
        (stroke.width, stroke.dash.as_slice()),
        (2., [5., 2.].as_slice())
    );
    let is_edge = |element: &&Element| element.name == "a->b";
    let edge = scene.elements.iter().find(is_edge).unwrap();
    assert_eq!(
        (edge.owner.as_str(), edge.target.as_str()),
        ("node-0", "node-1")
    );
}

#[test]
fn should_bound_what_escapes_repeat() {
    // given
    let name = "x".repeat(50_000);
    let source = format!(
        "digraph \"{name}\" {{ a [URL=\"{}\"] }}",
        "\\G".repeat(50_000)
    );
    // when
    let error = render_scene(&source, &options()).unwrap_err();
    // then
    assert!(
        matches!(&error, RenderError::InvalidSource(message) if message.contains("MiB")),
        "{error}"
    );
}

#[test]
fn should_keep_pinned_places() {
    // given
    let source =
        r#"graph { layout=neato; a [pos="0,0!"]; b [pos="2,0!"]; c [pos="0,1!"]; a -- b -- c }"#;
    // when
    let scene = draw(source).scene;
    // then
    let (a, b, c) = (place(&scene, "a"), place(&scene, "b"), place(&scene, "c"));
    assert!((b.0 - a.0 - 144.0).abs() < 1.0);
    assert!((a.1 - c.1 - 72.0).abs() < 1.0);
}

#[test]
fn should_draw_records_and_tables() {
    // given
    let source = r#"digraph {
        r [shape=record, label="{<top>one|two}|three"];
        t [shape=plain, label=<<table><tr><td port="p">left</td><td><b>right</b></td></tr></table>>];
        r:top -> t:p
    }"#;
    // when
    let scene = draw(source).scene;
    // then
    assert!(place(&scene, "one").1 < place(&scene, "two").1);
    assert!(place(&scene, "two").0 < place(&scene, "three").0);
    assert!(place(&scene, "left").0 < place(&scene, "right").0);
}

#[test]
fn should_carry_links_and_tooltips() {
    // given
    let source = r#"digraph { a [URL="https://example.org/a", tooltip="more"] }"#;
    // when
    let scene = draw(source).scene;
    // then
    let node = find(&scene, "a");
    assert_eq!(node.link.as_deref(), Some("https://example.org/a"));
    assert_eq!(node.tooltip.as_deref(), Some("more"));
}

#[test]
fn should_name_the_place_of_a_syntax_error() {
    // given
    let source = "digraph {\n a -> ;\n}";
    // when
    let error = render_scene(source, &options()).unwrap_err();
    // then
    assert!(
        matches!(&error, RenderError::InvalidSource(message) if message.contains("line 2")),
        "{error}"
    );
}

#[test]
fn should_refuse_a_source_without_a_graph() {
    // given
    let source = "// nothing";
    // when
    let error = render_scene(source, &options()).unwrap_err();
    // then
    assert!(matches!(error, RenderError::InvalidSource(_)));
}

#[test]
fn should_stop_when_cancelled() {
    // given
    let options = options();
    options.control.cancel();
    // when
    let result = render_scene("digraph { a -> b }", &options);
    // then
    assert!(result.is_err());
}

#[test]
fn should_read_latin_1_bytes() {
    // given
    let bytes = b"graph { caf\xe9 }";
    // when
    let source = decode(bytes);
    // then
    assert_eq!(source, "graph { café }");
}

/// Paints every text as wide as its font size, and has one font of its own.
struct WideHost;

impl TextMeasurer for WideHost {
    fn measure(&self, font: &Font, _: &str) -> Option<TextMetrics> {
        Some(TextMetrics {
            advance: 10. * font.size,
            ascent: font.size,
            descent: 0.,
        })
    }

    fn has_family(&self, family: &str) -> bool {
        matches!(family, "Host Sans" | "Arial")
    }
}

#[test]
fn should_size_text_by_the_host_only_with_a_font_that_dot_does_not_know() {
    // given
    let hosted = RenderOptions {
        text_measurement: TextMeasurement::Host(Arc::new(WideHost)),
        ..options()
    };
    let cases = [
        ("Times-Roman", true),
        ("Arial Bold", true),
        ("Courier New, monospace", true),
        ("Not Installed", true),
        ("Host Sans", false),
    ];
    for (font, is_same) in cases {
        let source = format!("digraph {{ node [fontname={font:?}]; first -> second }}");
        // when
        let [ours, theirs] =
            [options(), hosted.clone()].map(|options| render_scene(&source, &options).unwrap());
        // then
        assert_eq!(ours.scene == theirs.scene, is_same, "{font}");
    }
}

#[test]
fn should_hold_each_line_at_its_anchor() {
    // given
    let source = "digraph { a [shape=box, width=3, label=\"left\\lmiddle\\nright\\r\"] }";
    // when
    let drawn = draw(source);
    // then
    let runs = runs(&drawn.scene).map(|run| (run.text.as_str(), run.fit));
    let expected = [
        ("left", TextFit::Start),
        ("middle", TextFit::Middle),
        ("right", TextFit::End),
    ];
    assert_eq!(runs.collect::<Vec<_>>(), expected);
}

#[test]
fn should_turn_the_page_to_landscape() {
    // given
    let level = "digraph { a [shape=ellipse, width=2]; a -> b }";
    let turned = level.replace("digraph {", "digraph { rotate=90;");
    // when
    let [level, turned] = [level, &turned].map(|source| draw(source).scene);
    // then
    let size = |scene: &Scene| (scene.bounds.width, scene.bounds.height);
    let (width, height) = size(&level);
    assert_eq!(size(&turned), (height, width));
    assert!(runs(&turned).all(|run| run.turn == Turn::Up));
    let page = turned.bounds;
    assert!(runs(&turned).all(|run| page.union(run.bounds()) == page));
}

/// Has one image of 96 by 48 pixels.
struct OneImage;

impl IncludeResolver for OneImage {
    fn resolve(&self, _: &IncludeRequest<'_>) -> Result<IncludedSource, String> {
        Err("only images".into())
    }

    fn resolve_image(&self, request: &IncludeRequest<'_>) -> Result<Vec<u8>, String> {
        let header = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x60\0\0\0\x30".to_vec();
        match (request.path, request.from) {
            ("pictures/a.png", Some("/project/graph.dot")) => Ok(header),
            _ => Err("no such file".into()),
        }
    }
}

#[test]
fn should_draw_and_size_the_images_that_the_host_opens() {
    // given
    let source = "digraph { imagepath=\"other:pictures\"; node [shape=box, label=\"\", margin=0, height=0, width=0]
        a [image=\"a.png\"]; b [image=\"b.png\"] }";
    let options = RenderOptions {
        includes: Includes::Host(Arc::new(OneImage)),
        source_name: Some("/project/graph.dot".into()),
        ..options()
    };
    // when
    let drawn = render_scene(source, &options).unwrap();
    // then
    let shapes = drawn
        .scene
        .elements
        .iter()
        .flat_map(|element| &element.shapes);
    let images: Vec<_> = shapes
        .filter_map(|shape| match shape {
            Shape::Image(image) => Some((image.bounds.width, image.bounds.height)),
            _ => None,
        })
        .collect();
    // 96 pixels are 72 points, and one more on each side is that of the node
    assert_eq!(images, [(74., 37.)]);
    assert_eq!(drawn.diagnostics.len(), 1, "{:?}", drawn.diagnostics);
    assert!(drawn.diagnostics[0].contains("b.png"));
}

#[test]
fn should_draw_a_strict_graph_whose_edges_have_different_keys() {
    // given
    let source = "strict digraph { a -> b [key=one label=first]; a -> b [key=two label=second] }";
    // when
    let drawn = draw(source);
    // then
    assert_eq!(count(&drawn.scene, "graph-edge"), 1);
    assert!(texts(&drawn.scene).contains(&"first"));
}
