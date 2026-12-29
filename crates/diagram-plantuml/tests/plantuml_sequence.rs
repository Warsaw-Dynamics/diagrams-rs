//! Sequence diagrams as the drawn scene shows them.
use diagram_plantuml::{
    RenderOptions, RenderedScene, render_scene,
    scene::{Brush, Color, Element, Rect, Shape},
};

fn draw(body: &str) -> RenderedScene {
    let options = RenderOptions::default();
    render_scene(&format!("@startuml\n{body}\n@enduml"), &options)
        .unwrap_or_else(|error| panic!("{body}: {error}"))
}

fn all<'s>(drawn: &'s RenderedScene, kind: &str) -> Vec<&'s Element> {
    let elements = drawn.scene.elements.iter();
    elements.filter(|element| element.kind == kind).collect()
}

fn texts(element: &Element) -> String {
    let runs = element.shapes.iter().filter_map(|shape| match shape {
        Shape::Text(run) => Some(run.text.as_str()),
        _ => None,
    });
    runs.collect::<Vec<_>>().join(" ")
}

fn text_left(element: &Element) -> f64 {
    let runs = element.shapes.iter().filter_map(|shape| match shape {
        Shape::Text(run) => Some(run.origin.x),
        _ => None,
    });
    runs.fold(f64::MAX, f64::min)
}

fn first_box(element: &Element) -> Rect {
    let mut boxes = element.shapes.iter().filter_map(|shape| match shape {
        Shape::Rect(rect) => Some(rect.bounds),
        _ => None,
    });
    boxes.next().expect("a rectangle")
}

fn message_texts(drawn: &RenderedScene) -> Vec<String> {
    let messages = all(drawn, "message");
    messages.into_iter().map(texts).collect()
}

#[test]
fn should_draw_every_kind_of_participant_twice() {
    for kind in [
        "participant",
        "actor",
        "boundary",
        "control",
        "entity",
        "database",
        "collections",
        "queue",
    ] {
        // given
        let body = format!("{kind} \"Some one\" as S\nS -> S : hi");
        // when
        let drawn = draw(&body);
        // then
        assert_eq!(drawn.family, "sequence");
        let heads = all(&drawn, kind);
        assert_eq!(heads.len(), 1, "{kind}");
        assert_eq!(texts(heads[0]), "Some one Some one", "{kind}");
    }
}

#[test]
fn should_put_participants_in_the_order_they_ask_for() {
    // given
    let body = "participant C order 30\nparticipant B order 20\nparticipant A order 10\nA -> C";
    // when
    let drawn = draw(body);
    // then
    let mut heads = all(&drawn, "participant");
    heads.sort_by(|a, b| text_left(a).total_cmp(&text_left(b)));
    let names: Vec<_> = heads.into_iter().map(texts).collect();
    assert_eq!(names, ["A A", "B B", "C C"]);
}

#[test]
fn should_number_messages() {
    for (command, expected) in [
        ("autonumber", ["1 x", "2 x", "3 x"]),
        ("autonumber 10 5", ["10 x", "15 x", "20 x"]),
        ("autonumber 1.1", ["1.1 x", "1.2 x", "1.3 x"]),
        ("autonumber \"(00)\"", ["(01) x", "(02) x", "(03) x"]),
    ] {
        // given
        let body = format!("{command}\nA -> B : x\nB -> A : x\nA -> A : x");
        // when
        let drawn = draw(&body);
        // then
        assert_eq!(message_texts(&drawn), expected, "{command}");
    }
}

#[test]
fn should_nest_activations_beside_each_other() {
    // given
    let body = "A -> B ++ : one\nB -> B ++ #gold : two\nreturn\nreturn";
    // when
    let drawn = draw(body);
    // then
    let bars = all(&drawn, "activation");
    assert_eq!(bars.len(), 2);
    let mut boxes: Vec<_> = bars.into_iter().map(first_box).collect();
    boxes.sort_by(|a, b| b.height.total_cmp(&a.height));
    assert_eq!(boxes[1].x - boxes[0].x, 5.);
    assert!(boxes[1].y > boxes[0].y);
}

#[test]
fn should_draw_an_activation_that_ends_at_the_message_it_starts_with() {
    // given
    let source = "a -> b++ : one\nb -> b : itself\nactivate b\ndeactivate b\nb --> a-- : done";
    // when
    let drawn = draw(source);
    // then
    let heights: Vec<f64> = all(&drawn, "activation")
        .into_iter()
        .map(|bar| first_box(bar).height)
        .collect();
    assert_eq!(heights.len(), 2);
    assert!(heights.iter().all(|height| *height > 0.), "{heights:?}");
}

#[test]
fn should_draw_parallel_messages_on_one_row() {
    // given
    let body = "A -> B : x\n& C -> D : y\nA -> B : z";
    // when
    let drawn = draw(body);
    // then
    let messages = all(&drawn, "message");
    let row = |index: usize| {
        let mut runs = messages[index]
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text(run) => Some(run.origin.y),
                _ => None,
            });
        runs.next().unwrap()
    };
    assert_eq!(row(0), row(1));
    assert!(row(2) > row(1));
}

#[test]
fn should_close_frames_that_are_left_open() {
    // given
    let body = "alt yes\nA -> B : x\nelse no\nA -> B : y\nloop 3 times\nB -> A : z";
    // when
    let drawn = draw(body);
    // then
    let frames = all(&drawn, "frame");
    let titles: Vec<_> = frames.into_iter().map(texts).collect();
    assert_eq!(titles, ["alt [yes] [no]", "loop [3 times]"]);
}

#[test]
fn should_lose_only_the_line_it_cannot_read() {
    // given
    let body = "A -> B : x\nB -> C : y\nwobble wobble\nC -> A : z";
    // when
    let drawn = draw(body);
    // then
    assert_eq!(message_texts(&drawn), ["x", "y", "z"]);
    let named = drawn
        .diagnostics
        .iter()
        .any(|text| text.contains("line 4") && text.contains("wobble wobble"));
    assert!(named, "{:?}", drawn.diagnostics);
}

#[test]
fn should_draw_all_pages_unless_told_to_ignore_them() {
    for (first, expected) in [("autonumber stop", 1), ("ignore newpage", 0)] {
        // given
        let body = format!("{first}\nA -> B : x\nnewpage Next\nA -> B : y");
        // when
        let drawn = draw(&body);
        // then
        assert_eq!(message_texts(&drawn), ["x", "y"]);
        assert_eq!(all(&drawn, "newpage").len(), expected, "{first}");
    }
}

#[test]
fn should_align_messages_as_the_document_asks() {
    for (side, expected) in [("left", false), ("right", true), ("reverseDirection", true)] {
        // given
        let longest = "participant \"A participant with a long name\" as A";
        let body = format!("skinparam sequenceMessageAlign {side}\n{longest}\nA -> B : x");
        // when
        let drawn = draw(&body);
        // then
        let label = text_left(all(&drawn, "message")[0]);
        let far = text_left(all(&drawn, "participant")[1]);
        assert_eq!(far.min(400.) - label < 60., expected, "{side}");
    }
}

#[test]
fn should_draw_in_shades_of_grey() {
    // given
    let body = "skinparam monochrome true\nparticipant A #red\nA -> A";
    // when
    let drawn = draw(body);
    // then
    let fill = all(&drawn, "participant")[0]
        .shapes
        .iter()
        .find_map(|shape| match shape {
            Shape::Rect(rect) => rect.style.fill.clone(),
            _ => None,
        });
    assert_eq!(fill, Some(Brush::Solid(Color::from_rgb(0x4c4c4c))));
}

#[test]
fn should_leave_a_gap_between_neighbouring_boxes() {
    // given
    let body = "box One #lightblue\nparticipant A\nend box\nbox Two #lightblue\nparticipant B\nend box\nA -> A : a long text beside the lifeline";
    // when
    let drawn = draw(body);
    // then
    let boxes = all(&drawn, "sequence-box");
    let (one, two) = (first_box(boxes[0]), first_box(boxes[1]));
    assert!(one.x + one.width < two.x, "{one:?} and {two:?}");
}

#[test]
fn should_fill_groups_with_their_colour() {
    // given
    let fill = Color::from_rgb(0xffffff).with_alpha(0xcc);
    for body in [
        "group #FFFFFFCC Some work\nA -> B\nend",
        "alt#Gold #FFFFFFCC works\nA -> B\nend",
    ] {
        // when
        let drawn = draw(body);
        // then
        let mut shapes = drawn.scene.elements.iter().flat_map(|e| &e.shapes);
        let is_filled = |shape: &Shape| matches!(shape, Shape::Rect(rect) if rect.style.fill == Some(Brush::Solid(fill)));
        assert!(shapes.any(is_filled), "{body}");
    }
}
