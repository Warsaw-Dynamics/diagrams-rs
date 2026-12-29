//! Graph diagrams from source to SVG.
use diagram_plantuml::{RenderOptions, RenderedDiagram, render};

fn draw(body: &str) -> Result<RenderedDiagram, diagram_plantuml::RenderError> {
    let options = RenderOptions::default();
    render(&format!("@startuml\n{body}\n@enduml"), &options)
}

#[test]
fn should_draw_every_graph_family() {
    // given
    let cases = [
        (
            "class A<T> <<(S,#FF7700) spot>> {\n+go() : int\n-name\n}\nA *-- \"1..n\" B : has",
            "class",
        ),
        (
            "object o {\na = 1\n}\nmap m {\nk => v\n}\no --> m::k",
            "object",
        ),
        ("[One] -(0- [Two]\ninterface I\nI -- [One]", "component"),
        ("node N {\nartifact A\ncloud C\n}\nA ..> C", "deployment"),
        (":user: --> (Buy)\nnote right of (Buy) : text", "usecase"),
        (
            "[*] --> A\nstate A {\n[*] -> B\n--\nC -[#red,dashed]-> [*]\n}\nA --> [H]",
            "state",
        ),
    ];
    for (body, family) in cases {
        // when
        let drawn = draw(body).unwrap();
        // then
        assert_eq!(drawn.family, family, "{body}");
        assert!(
            drawn.diagnostics.is_empty(),
            "{body}: {:?}",
            drawn.diagnostics
        );
    }
}

/// The corner of the first rectangle of an element.
fn corner(svg: &str, name: &str) -> (f64, f64) {
    let xml = roxmltree::Document::parse(svg).unwrap();
    let element = xml
        .descendants()
        .find(|node| node.attribute("data-name") == Some(name))
        .unwrap();
    let frame = element
        .descendants()
        .find(|node| node.has_tag_name("rect"))
        .unwrap();
    let read = |key| frame.attribute(key).unwrap().parse().unwrap();
    (read("x"), read("y"))
}

#[test]
fn should_place_elements_where_the_arrows_point() {
    // given
    let body = "class A\nA -left-> L\nA -r-> R\nA -UP-> U\nA --> D\nA ---> E";
    // when
    let svg = draw(body).unwrap().svg;
    // then
    let [a, l, r, u, d, e] = ["A", "L", "R", "U", "D", "E"].map(|name| corner(&svg, name));
    assert!(l.0 < a.0 && a.0 < r.0);
    assert!(l.1 == a.1 && a.1 == r.1);
    assert!(u.1 < a.1 && a.1 < d.1 && d.1 < e.1);
}

#[test]
fn should_draw_from_left_to_right() {
    // given
    let body = "left to right direction\nclass A\nA --> B";
    // when
    let svg = draw(body).unwrap().svg;
    // then
    assert!(corner(&svg, "A").0 < corner(&svg, "B").0);
}

#[test]
fn should_hide_and_remove_what_the_rules_name() {
    // given
    let body = "class A\nclass B $old\nclass C\nA -[hidden]-> C\nremove $old";
    // when
    let svg = draw(body).unwrap().svg;
    // then
    assert!(svg.contains("data-name=\"C\""));
    assert!(!svg.contains("data-name=\"B\""));
    assert!(!svg.contains("data-kind=\"relation\""));
}

#[test]
fn should_link_a_group_with_its_own_inside() {
    // given
    let body = "state A {\nstate B\n}\nA --> B : in\nB --> A : out";
    // when
    let svg = draw(body).unwrap().svg;
    // then
    assert_eq!(svg.matches("data-kind=\"state-transition\"").count(), 2);
}

#[test]
fn should_keep_quotes_and_backslashes_inside_a_name() {
    // given
    let body = r#"rectangle "[^"]*\\n" as R"#;
    // when
    let svg = draw(body).unwrap().svg;
    // then
    let xml = roxmltree::Document::parse(&svg).unwrap();
    let texts: Vec<_> = xml.descendants().filter_map(|node| node.text()).collect();
    assert!(texts.contains(&r#"[^"]*\n"#), "{texts:?}");
}

#[test]
fn should_attach_a_note_to_the_last_new_element() {
    // given
    let body = "class A\nclass B\nA -> B\nB -> A\nnote right: text";
    // when
    let svg = draw(body).unwrap().svg;
    // then
    let xml = roxmltree::Document::parse(&svg).unwrap();
    let note = xml
        .descendants()
        .find(|node| node.attribute("data-kind") == Some("note"))
        .unwrap();
    assert!(note.attribute("data-name").is_some());
    assert!(corner(&svg, "A").0 < corner(&svg, "B").0);
    let left = note
        .descendants()
        .find_map(|node| node.attribute("x"))
        .and_then(|x| x.parse::<f64>().ok())
        .unwrap();
    assert!(left > corner(&svg, "B").0);
}

#[test]
fn should_lose_only_the_line_it_cannot_read() {
    // given
    let body = "class A\nclass B\nA --> B\n%% nonsense here\nclass C";
    // when
    let drawn = draw(body).unwrap();
    // then
    assert_eq!(drawn.svg.matches("data-kind=\"class\"").count(), 3);
    assert!(
        drawn
            .diagnostics
            .iter()
            .any(|text| text.contains("line 5") && text.contains("nonsense"))
    );
}

#[test]
fn should_reject_a_diagram_of_nonsense() {
    // given
    let body = "class A\n%% one\n%% two\n%% three\n%% four\n%% five";
    // when
    let result = draw(body);
    // then
    assert!(result.unwrap_err().to_string().contains("line"));
}

#[test]
fn should_bound_nesting_of_every_kind() {
    // given
    let depth = 20_000;
    let sources = [
        "package p {\n".repeat(depth),
        "state s {\n".repeat(depth),
        format!("class {}a", "a.".repeat(depth)),
    ];
    for source in sources {
        // when
        let result = draw(&source);
        // then
        assert!(result.is_err(), "{}", &source[..20]);
    }
}

#[test]
fn should_survive_deeply_nested_marks() {
    // given
    let depth = 2_000;
    let sources = [
        format!("class A {{\n{}text\n}}", "<b>".repeat(depth)),
        format!(
            "class A {{\n{}x{}\n}}",
            "(".repeat(depth),
            ")".repeat(depth)
        ),
        format!("class A<{}>", "List<".repeat(depth)),
        format!(
            "json J {{\n\"a\": {}1{}\n}}",
            "[".repeat(depth),
            "]".repeat(depth)
        ),
        format!("rectangle A [\n{}\n]", "|".repeat(depth)),
    ];
    for source in sources {
        // when
        let result = draw(&source);
        // then
        assert!(
            result.is_ok() || result.is_err_and(|error| error.to_string().contains("PlantUML"))
        );
    }
}

#[test]
fn should_keep_the_size_of_a_class_whose_type_parameters_stick_out() {
    // given
    let bodies = [
        "class A {\n+a_long_member : text\n}\nB --> A",
        "class A<T> {\n+a_long_member : text\n}\nB --> A",
    ];
    // when
    let [plain, generic] = bodies.map(|body| draw(body).unwrap().svg);
    // then
    assert_eq!(corner(&plain, "A"), corner(&generic, "A"));
}

#[test]
fn should_center_a_linked_key_in_the_whole_row() {
    // given
    let body = "object London\nmap M {\nUK *-> London\nUSA => a far longer value\n}";
    // when
    let svg = draw(body).unwrap().svg;
    // then
    let xml = roxmltree::Document::parse(&svg).unwrap();
    let left = |text: &str| {
        let label = xml
            .descendants()
            .find(|node| node.has_tag_name("text") && node.text() == Some(text));
        label
            .unwrap()
            .attribute("x")
            .unwrap()
            .parse::<f64>()
            .unwrap()
    };
    assert!(left("USA") < left("UK"));
    assert!(left("a far longer value") - left("USA") < 50.);
}

#[test]
fn should_draw_no_circles_in_strict_uml() {
    // given
    let body = "skinparam style strictuml\ninterface Shape";
    // when
    let svg = draw(body).unwrap().svg;
    // then
    assert!(svg.contains(">Shape<"));
    assert!(!svg.contains(">I<"));
}

#[test]
fn should_put_a_note_right_beside_its_element() {
    // given
    let body = "[A] -> [B]\nnote right of A : text";
    // when
    let svg = draw(body).unwrap().svg;
    // then
    let xml = roxmltree::Document::parse(&svg).unwrap();
    let left = |text: &str| {
        let label = xml
            .descendants()
            .find(|node| node.has_tag_name("text") && node.text() == Some(text));
        label
            .unwrap()
            .attribute("x")
            .unwrap()
            .parse::<f64>()
            .unwrap()
    };
    assert!(left("A") < left("text") && left("text") < left("B"));
}

/// The bottom of the frame of an element.
fn bottom(svg: &str, name: &str) -> f64 {
    let xml = roxmltree::Document::parse(svg).unwrap();
    let element = xml
        .descendants()
        .find(|node| node.attribute("data-name") == Some(name))
        .unwrap();
    let frame = element
        .descendants()
        .find(|node| node.has_tag_name("rect"))
        .unwrap();
    let read = |key| frame.attribute(key).unwrap().parse::<f64>().unwrap();
    read("y") + read("height")
}

#[test]
fn should_keep_room_for_the_triangle_that_heirs_share() {
    // given
    let body = "class A\nA <|-- B\nA <|-- C\nA <|-- D";
    let shared = format!("skinparam groupInheritance 2\n{body}");
    // when
    let [each, one] = [body, &shared].map(|body| draw(body).unwrap().svg);
    // then
    let gap = |svg: &str| corner(svg, "B").1 - bottom(svg, "A");
    assert!(
        (gap(&one) - gap(&each) - 20.).abs() < 0.01,
        "{} and {}",
        gap(&one),
        gap(&each)
    );
}

#[test]
fn should_draw_an_interface_as_a_lollipop() {
    // given
    let body = "class A\nport ()- A";
    // when
    let svg = draw(body).unwrap().svg;
    // then
    let xml = roxmltree::Document::parse(&svg).unwrap();
    let is_lollipop =
        |node: &roxmltree::Node| node.has_tag_name("ellipse") && node.attribute("rx") == Some("5");
    assert_eq!(xml.descendants().filter(is_lollipop).count(), 1, "{svg}");
    assert!(svg.contains(">port<"));
}

#[test]
fn should_take_a_stereotype_for_a_shape_in_class_diagrams_only() {
    // given
    let bodies = [
        "class A\npackage P <<Cloud>> {\nclass B\n}",
        "[A]\npackage P <<Cloud>> {\n[B]\n}",
    ];
    // when
    let [class, component] = bodies.map(|body| draw(body).unwrap().svg);
    // then
    assert_eq!(
        [class.contains("«Cloud»"), component.contains("«Cloud»")],
        [false, true]
    );
}
