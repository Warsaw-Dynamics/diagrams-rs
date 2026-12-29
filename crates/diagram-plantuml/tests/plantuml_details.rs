//! Details that decide where PlantUML puts things in graph diagrams.
use diagram_plantuml::{
    LayoutProbe, RenderOptions, probe_layout,
    scene::{Point, Scene, Shape, TextRun},
};

fn probe(body: &str) -> LayoutProbe {
    let options = RenderOptions::default();
    probe_layout(&format!("@startuml\n{body}\n@enduml"), &options)
}

fn draw(body: &str) -> Scene {
    probe(body)
        .rendered
        .unwrap_or_else(|error| panic!("{body}: {error}"))
        .scene
}

fn find_text(scene: &Scene, text: &str) -> TextRun {
    let shapes = scene.elements.iter().flat_map(|element| &element.shapes);
    let mut runs = shapes.filter_map(|shape| match shape {
        Shape::Text(run) => Some(run),
        _ => None,
    });
    runs.find(|run| run.text == text)
        .unwrap_or_else(|| panic!("no {text:?}"))
        .clone()
}

fn place(scene: &Scene, text: &str) -> Point {
    find_text(scene, text).origin
}

/// The width of the first box in the drawing.
fn first_width(scene: &Scene) -> f64 {
    let shapes = scene.elements.iter().flat_map(|element| &element.shapes);
    let mut boxes = shapes.filter_map(|shape| match shape {
        Shape::Rect(shape) => Some(shape.bounds.width),
        _ => None,
    });
    boxes.next().expect("the drawing has a box")
}

#[test]
fn should_make_nodes_of_transition_texts_where_the_style_asks_for_it() {
    // given
    let states = "state A\nstate B\nA --> B : go";
    // when
    let [plain, nodes] = ["", "skinparam stateDiagramEdgeLabelStyle node\n"].map(|style| {
        let graph = probe(&format!("{style}{states}")).graphs.remove(0);
        (graph.matches("->").count(), graph.contains("label=<<TABLE"))
    });
    // then
    assert_eq!(plain, (1, true));
    assert_eq!(nodes, (2, false));
}

#[test]
fn should_make_a_class_wide_enough_for_its_qualifiers() {
    // given
    let [short, long] = ["id", "a rather long qualifier"];
    // when
    let widths =
        [short, long].map(|key| first_width(&draw(&format!("class A\nclass B\nA [{key}] --> B"))));
    // then
    assert!(widths[1] > widths[0] + 50., "{widths:?}");
}

#[test]
fn should_put_a_note_on_a_link_on_its_side_of_the_text() {
    // given
    let body = |side: &str| format!("class A\nclass B\nA --> B : go\nnote {side} on link : hint");
    // when
    let [left, right, top, bottom] = ["left", "right", "top", "bottom"].map(|side| {
        let scene = draw(&body(side));
        let (text, note) = (place(&scene, "go"), place(&scene, "hint"));
        (note.x - text.x, note.y - text.y)
    });
    // then
    assert!(left.0 < right.0, "{left:?} {right:?}");
    assert!(top.1 < 0. && bottom.1 > 0., "{top:?} {bottom:?}");
}

#[test]
fn should_keep_the_room_of_hidden_elements() {
    // given
    let body = "class A\nclass Another\nA --> Another\n";
    // when
    let [all, some] = ["", "hide Another"].map(|hide| draw(&format!("{body}{hide}")).bounds);
    // then
    assert_eq!((all.width, all.height), (some.width, some.height));
}

#[test]
fn should_stack_header_title_and_footer_around_a_drawing() {
    // given
    let body = "header above\ntitle Name\nfooter below\nclass A";
    // when
    let scene = draw(body);
    // then
    let heights = ["above", "Name", "A", "below"].map(|text| place(&scene, text).y);
    assert!(heights.is_sorted(), "{heights:?}");
}

#[test]
fn should_scale_a_drawing_with_its_dots_per_inch() {
    // given
    let body = "class A\nclass B\nA --> B";
    // when
    let [usual, double] =
        ["", "skinparam dpi 192\n"].map(|dpi| draw(&format!("{dpi}{body}")).bounds);
    // then
    assert!(
        (double.width - 2. * usual.width).abs() < 1.,
        "{usual:?} {double:?}"
    );
}

#[test]
fn should_keep_words_in_marks_of_sprites_that_are_none() {
    // given
    let body = "component \"<$two words> stay\" as c";
    // when
    let scene = draw(body);
    // then
    assert_eq!(
        find_text(&scene, "<$two words> stay").text,
        "<$two words> stay"
    );
}

#[test]
fn should_centre_the_name_of_a_point_on_the_border_of_a_state() {
    // given
    let body = "state S {\nstate in <<entryPoint>>\nstate T\nin --> T\n}\n[*] --> in";
    // when
    let scene = draw(body);
    // then
    let name = find_text(&scene, "in");
    let middle = name.origin.x + name.metrics.advance / 2.;
    let points = scene.elements.iter().flat_map(|element| &element.shapes);
    let is_centred = points.filter_map(|shape| match shape {
        Shape::Ellipse { bounds, .. } if bounds.width == 12. => Some(bounds.x + 6.),
        _ => None,
    });
    assert!(
        is_centred
            .into_iter()
            .any(|centre| (centre - middle).abs() < 0.02)
    );
}
