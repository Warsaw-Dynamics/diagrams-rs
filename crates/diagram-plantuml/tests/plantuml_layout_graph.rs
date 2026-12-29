//! The graph that a layout gets, and the picture made from its answer.
use diagram_plantuml::{RenderOptions, probe_layout, scene::Shape};

fn options() -> RenderOptions {
    RenderOptions::default()
}

fn list_statements(source: &str) -> Vec<String> {
    let probe = probe_layout(source, &options());
    let graph = probe.graphs.first().expect("the diagram has a graph");
    graph.lines().map(|line| line.trim().to_owned()).collect()
}

fn position(statements: &[String], start: &str) -> usize {
    let found = statements
        .iter()
        .position(|statement| statement.starts_with(start));
    found.unwrap_or_else(|| panic!("no {start:?} in {statements:#?}"))
}

#[test]
fn should_write_nodes_groups_and_lines_as_plantuml_does() {
    // given
    let source =
        "@startuml\npackage P {\nclass A\n}\nclass B\nclass C\nA --> B : go\nA -> C\n@enduml";
    // when
    let statements = list_statements(source);
    // then
    assert_eq!(statements[0], "digraph unix {");
    let expected = [
        r#"nodesep="0.486111";"#,
        r#"ranksep="0.833333";"#,
        r#"remincross="true";"#,
    ];
    assert_eq!(statements[1..4], expected);
    let group = position(&statements, "subgraph cluster");
    assert!(group < position(&statements, r#"sh0010 [shape="rect""#));
    let level = &statements[position(&statements, "sh0010->sh0012")];
    assert!(level.contains(r#"minlen="0""#), "{level}");
    let steep = &statements[position(&statements, "sh0010->sh0011")];
    assert!(
        steep.contains(r#"minlen="1""#) && steep.contains("label=<<TABLE"),
        "{steep}"
    );
}

#[test]
fn should_keep_room_for_qualifiers_beside_a_class() {
    // given
    let source = "@startuml\nclass Shop\nclass Customer\nShop [id: long] -> Customer\n@enduml";
    // when
    let statements = list_statements(source);
    // then
    let shop = &statements[position(&statements, "sh0006 [")];
    assert!(
        shop.contains(r#"shape="plaintext""#) && shop.contains(r#"PORT="h""#),
        "{shop}"
    );
}

#[test]
fn should_draw_straight_down_with_the_distances_of_dot() {
    // given
    let source = "@startchen\nentity A {\n}\nentity B {\n}\nA -- B\n@endchen";
    // when
    let probe = probe_layout(source, &options());
    // then
    let scene = probe.rendered.expect("the diagram is drawn").scene;
    let boxes = scene.elements.iter().flat_map(|element| &element.shapes);
    let boxes: Vec<_> = boxes
        .filter_map(|shape| match shape {
            Shape::Rect(shape) => Some(shape.bounds),
            _ => None,
        })
        .collect();
    let [first, second] = boxes[..] else {
        panic!("{boxes:?}")
    };
    assert!(
        (first.x + first.width / 2. - second.x - second.width / 2.).abs() < 0.02,
        "{boxes:?}"
    );
    // Two ranks apart, 60 pixels each, with a point of dot's own on the way.
    assert!(
        (second.y - first.y - first.height - 120.).abs() < 1.5,
        "{boxes:?}"
    );
}
