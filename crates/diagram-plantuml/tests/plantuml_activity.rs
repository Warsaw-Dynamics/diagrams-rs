//! Activity diagrams, in both syntaxes, as the drawn scene shows them.
use diagram_plantuml::{RenderOptions, RenderedScene, render_scene, scene::Shape};

fn draw(body: &str) -> RenderedScene {
    let options = RenderOptions::default();
    render_scene(&format!("@startuml\n{body}\n@enduml"), &options)
        .unwrap_or_else(|error| panic!("{body}: {error}"))
}

fn count(drawn: &RenderedScene, kind: &str) -> usize {
    let elements = drawn.scene.elements.iter();
    elements.filter(|element| element.kind == kind).count()
}

/// The left end of the run with this text, and its base line.
fn find_text(drawn: &RenderedScene, text: &str) -> (f64, f64) {
    let shapes = drawn
        .scene
        .elements
        .iter()
        .flat_map(|element| &element.shapes);
    let mut places = shapes.filter_map(|shape| match shape {
        Shape::Text(run) if run.text == text => Some((run.origin.x, run.origin.y)),
        _ => None,
    });
    places.next().unwrap_or_else(|| panic!("no text {text:?}"))
}

fn has_text(drawn: &RenderedScene, text: &str) -> bool {
    let shapes = drawn
        .scene
        .elements
        .iter()
        .flat_map(|element| &element.shapes);
    let mut runs = shapes.filter_map(|shape| match shape {
        Shape::Text(run) => Some(run.text.as_str()),
        _ => None,
    });
    runs.any(|run| run == text)
}

#[test]
fn should_place_branches_side_by_side_and_join_them_below() {
    // given
    let body =
        "start\nif (Valid?) then (yes)\n:Persist;\nelse (no)\n:Reject;\nendif\n:Reply;\nstop";
    // when
    let drawn = draw(body);
    // then
    assert_eq!(drawn.family, "activity");
    let (left, right) = (find_text(&drawn, "Persist"), find_text(&drawn, "Reject"));
    assert!(left.0 < right.0);
    assert_eq!(left.1, right.1);
    assert!(find_text(&drawn, "Valid?").1 < left.1);
    assert!(find_text(&drawn, "Reply").1 > left.1);
    assert!(has_text(&drawn, "yes") && has_text(&drawn, "no"));
}

#[test]
fn should_draw_every_kind_of_block() {
    for (body, texts) in [
        (
            "while (more?) is (yes)\n:work;\nendwhile (no)",
            ["more?", "yes", "no"],
        ),
        (
            "repeat\n:work;\nrepeat while (more?) is (yes) not (no)",
            ["more?", "yes", "no"],
        ),
        (
            "repeat\n:work;\nbackward :again;\nrepeat while (more?)",
            ["work", "again", "more?"],
        ),
        (
            "switch (which?)\ncase (a)\n:one;\ncase (b)\n:two;\nendswitch",
            ["which?", "a", "b"],
        ),
        (
            "fork\n:one;\nfork again\n:two;\nend fork {all}",
            ["one", "two", "{all}"],
        ),
        (
            "split\n:one;\nsplit again\n:two;\nkill\nend split\n:three;",
            ["one", "two", "three"],
        ),
        (
            "partition Outer {\ngroup Inner\n:work;\nend group\n}",
            ["Outer", "Inner", "work"],
        ),
        (
            "|One|\nstart\n|#pink|two|Second|\n:work;",
            ["One", "Second", "work"],
        ),
        (
            "start\n-> why;\n:work;\nnote right: aside",
            ["why", "work", "aside"],
        ),
    ] {
        // when
        let drawn = draw(body);
        // then
        assert_eq!(drawn.family, "activity", "{body}");
        for text in texts {
            assert!(has_text(&drawn, text), "{text:?} is missing from {body}");
        }
    }
}

#[test]
fn should_keep_each_step_in_its_lane() {
    // given
    let body = "|One|\n:a;\n|Two|\n:b;\n|One|\n:c;";
    // when
    let drawn = draw(body);
    // then
    let columns = ["a", "b", "c"].map(|text| find_text(&drawn, text).0);
    assert!(columns[1] > columns[0].max(columns[2]));
    assert!((columns[0] - columns[2]).abs() < 2.);
}

#[test]
fn should_draw_an_activity_whose_blocks_do_not_end() {
    // given
    let body = "start\nif (x) then (yes)\nwhile (y)\n:deep;";
    // when
    let drawn = draw(body);
    // then
    assert!(has_text(&drawn, "deep"));
}

#[test]
fn should_lose_only_the_step_it_cannot_read() {
    // given
    let body = "start\n:one;\nwobble wobble\n:two;\nstop";
    // when
    let drawn = draw(body);
    // then
    assert!(has_text(&drawn, "one") && has_text(&drawn, "two"));
    let mut remarks = drawn.diagnostics.iter();
    assert!(remarks.any(|text| text.contains("line 4") && text.contains("wobble wobble")));
}

#[test]
fn should_refuse_blocks_nested_too_deeply() {
    // given
    let body = format!("start\n{}:x;", "if (a) then (b)\n".repeat(5000));
    let options = RenderOptions::default();
    // when
    let result = render_scene(&format!("@startuml\n{body}\n@enduml"), &options);
    // then
    assert!(result.unwrap_err().to_string().contains("nesting depth"));
}

#[test]
fn should_draw_the_old_syntax_as_a_graph() {
    // given
    let body = "(*) --> \"first\"\nif \"ok?\" then\n-->[yes] \"second\" as s\nelse\n\
        -->[no] ===bar===\nendif\n===bar=== --> (*)\ns --> (*)\nnote right: aside";
    // when
    let drawn = draw(body);
    // then
    assert_eq!(drawn.family, "activity");
    for text in ["first", "ok?", "yes", "second", "no", "aside"] {
        assert!(has_text(&drawn, text), "{text:?} is missing");
    }
    assert!(find_text(&drawn, "first").1 < find_text(&drawn, "second").1);
    assert_eq!(count(&drawn, "activity"), 2);
}

/// The numbers are those of PlantUML's own picture, whose texts keep three decimals.
fn assert_places(body: &str, size: (f64, f64), places: &[(&str, f64, f64)]) {
    // when
    let drawn = draw(body);
    let page = drawn.scene.bounds;
    // then
    assert_eq!((page.width.floor(), page.height.floor()), size, "{body}");
    for (text, x, y) in places {
        let place = find_text(&drawn, text);
        let is_equal = (place.0 - x).abs() < 0.01 && (place.1 - y).abs() < 0.01;
        assert!(is_equal, "{text}: {place:?} instead of {:?}", (x, y));
    }
}

#[test]
fn should_place_a_test_as_plantuml_does() {
    // given
    let body = "start\nif (Valid?) then (yes)\n:Keep;\nelse (no)\n:Drop;\nendif\n:Reply;\nstop";
    let places = [
        ("Valid?", 62.172, 71.268),
        ("no", 104.158, 63.777),
        ("Drop", 99.98, 111.828),
        ("Reply", 61.751, 198.172),
    ];
    assert_places(body, (158., 273.), &places);
}

#[test]
fn should_place_lanes_as_plantuml_does() {
    // given
    let body = "|One|\nstart\n:Ask;\n|Two|\n:Answer;\n|One|\n:Read;\nstop";
    let places = [
        ("One", 31.505, 38.016),
        ("Two", 96.815, 38.016),
        ("Answer", 94.344, 167.462),
        ("Read", 36., 223.806),
    ];
    assert_places(body, (178., 300.), &places);
}

#[test]
fn should_place_loops_and_forks_as_plantuml_does() {
    // given
    let body = "start\nwhile (More?) is (yes)\n:Take;\nendwhile (no)\nfork\n:Left;\nfork again\n:Right;\nend fork\nstop";
    let places = [
        ("More?", 71.526, 71.268),
        ("yes", 91.602, 90.759),
        ("Take", 74.312, 135.087),
        ("Right", 107.516, 239.431),
    ];
    assert_places(body, (179., 340.), &places);
}

#[test]
fn should_keep_padding_around_texts() {
    // given
    let body = "skinparam padding 8\nif (Valid?) then (yes)\n:Keep;\nelse (no)\n:Drop;\nendif";
    let places = [
        ("Valid?", 78.172, 43.973),
        ("no", 136.158, 28.482),
        ("Drop", 123.98, 96.024),
    ];
    assert_places(body, (190., 172.), &places);
}
