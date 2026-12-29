//! Skinparams, style sheets, themes and the texts around a diagram, as the drawn scene shows them.
use diagram_plantuml::{
    ColorScheme, RenderOptions, RenderedScene, render_scene,
    scene::{Brush, Color, Element, Shape, Style},
};

fn draw_with(body: &str, options: RenderOptions) -> RenderedScene {
    let options = RenderOptions { ..options };
    render_scene(&format!("@startuml\n{body}\n@enduml"), &options)
        .unwrap_or_else(|error| panic!("{body}: {error}"))
}

fn draw(body: &str) -> RenderedScene {
    draw_with(body, RenderOptions::default())
}

fn find<'s>(scene: &'s RenderedScene, kind: &str) -> &'s Element {
    let mut elements = scene.scene.elements.iter();
    elements
        .find(|element| element.kind == kind)
        .unwrap_or_else(|| panic!("no {kind}"))
}

fn styles(element: &Element) -> impl Iterator<Item = &Style> {
    element.shapes.iter().filter_map(|shape| match shape {
        Shape::Rect(rect) => Some(&rect.style),
        Shape::Ellipse { style, .. } => Some(style),
        Shape::Path(path) => Some(&path.style),
        _ => None,
    })
}

fn fill(element: &Element) -> Option<Brush> {
    styles(element).find_map(|style| style.fill.clone())
}

fn line(element: &Element) -> Option<Brush> {
    let mut strokes = styles(element).filter_map(|style| style.stroke.as_ref());
    strokes.next().map(|stroke| stroke.brush.clone())
}

fn solid(rgb: u32) -> Option<Brush> {
    Some(Color::from_rgb(rgb).into())
}

fn text_of(element: &Element) -> Vec<(&str, Color, f64)> {
    let runs = element.shapes.iter().filter_map(|shape| match shape {
        Shape::Text(run) => Some((run.text.as_str(), run.color, run.font.size)),
        _ => None,
    });
    runs.collect()
}

#[test]
fn should_paint_elements_by_skinparam_and_style_alike() {
    for body in [
        "skinparam participantBackgroundColor #ABC\nskinparam participantBorderColor red\nskinparam ParticipantFontColor Navy\nA -> B",
        "skinparam participant {\nBackgroundColor #AABBCC\nBorderColor #FF0000\nFontColor 000080\n}\nA -> B",
        "<style>\nsequenceDiagram {\n participant {\n  BackgroundColor #AABBCC\n  LineColor: red;\n  FontColor navy\n }\n}\n</style>\nA -> B",
    ] {
        // when
        let scene = draw(body);
        // then
        let participant = find(&scene, "participant");
        assert_eq!(fill(participant), solid(0xaabbcc), "{body}");
        assert_eq!(line(participant), solid(0xff0000), "{body}");
        let text = text_of(participant)[0];
        assert_eq!((text.0, text.1), ("A", Color::from_rgb(0x80)), "{body}");
    }
}

#[test]
fn should_color_class_names_and_members_apart() {
    // given
    let body = "skinparam class {\nAttributeFontColor blue\nFontColor red\n}\nclass A {\nid\n}";
    // when
    let scene = draw(body);
    // then
    let texts = text_of(find(&scene, "class"));
    let color = |name: &str| texts.iter().find(|text| text.0 == name).map(|text| text.1);
    assert_eq!(color("A"), Some(Color::from_rgb(0xff0000)), "{texts:?}");
    assert_eq!(color("id"), Some(Color::from_rgb(0x0000ff)), "{texts:?}");
}

#[test]
fn should_take_the_page_from_the_block_of_the_diagram() {
    // given
    let style = "<style>\nclassDiagram { BackgroundColor pink }\nstateDiagram { BackgroundColor lime }\n</style>";
    // when
    let [classes, states] = ["class A", "state A"].map(|body| draw(&format!("{style}\n{body}")));
    // then
    assert_eq!(
        classes.scene.background,
        Some(Color::from_rgb(0xffc0cb).into())
    );
    assert_eq!(
        states.scene.background,
        Some(Color::from_rgb(0x00ff00).into())
    );
}

#[test]
fn should_draw_the_line_a_class_asks_for() {
    // when
    let scene = draw("class A #line.dashed:blue");
    // then
    let stroke = styles(find(&scene, "class")).find_map(|style| style.stroke.clone());
    let stroke = stroke.expect("a class has a border");
    assert_eq!(stroke.brush, Color::from_rgb(0x0000ff).into());
    assert!(stroke.dash.iter().any(|length| *length > 0.), "{stroke:?}");
}

#[test]
fn should_let_stereotypes_choose_styles() {
    for look in [
        "skinparam participantBackgroundColor<<db>> red",
        "skinparam participant {\nBackgroundColor<<db>> red\n}",
        "<style>\nparticipant {\n.db { BackgroundColor red }\n}\n</style>",
        "<style>\n.db { BackgroundColor red }\n</style>",
    ] {
        // when
        let scene = draw(&format!(
            "{look}\nparticipant A <<db>>\nparticipant B\nA -> B"
        ));
        // then
        let heads = scene.scene.elements.iter();
        let paints: Vec<_> = heads
            .filter(|element| element.kind == "participant")
            .map(fill)
            .collect();
        assert_eq!(paints[0], solid(0xff0000), "{look}");
        assert_ne!(paints[1], solid(0xff0000), "{look}");
    }
}

#[test]
fn should_keep_the_own_look_without_styles() {
    // given
    let plain = draw("class A");
    // when
    let other = draw("skinparam noteBackgroundColor red\nclass A");
    // then
    assert_eq!(plain.scene, other.scene);
}

#[test]
fn should_paint_backgrounds_gradients_and_transparency() {
    // given
    let gradient =
        "skinparam backgroundColor #red-blue\nskinparam classBackgroundColor white/green\nclass A";
    let clear = "skinparam backgroundColor transparent\nclass A";
    // when
    let [gradient, clear] = [gradient, clear].map(draw);
    // then
    assert!(matches!(gradient.scene.background, Some(Brush::Linear(_))));
    let Some(Brush::Linear(paint)) = fill(find(&gradient, "class")) else {
        panic!("no gradient");
    };
    assert_eq!(paint.stops[0].color, Color::from_rgb(0xffffff));
    let is_clear = match clear.scene.background {
        Some(Brush::Solid(color)) => color.alpha == 0,
        other => other.is_none(),
    };
    assert!(is_clear);
}

#[test]
fn should_apply_themes_and_name_unknown_ones() {
    // when
    let themed = draw("!theme cerulean\nA -> B");
    let unknown = draw("!theme never-heard-of\nA -> B");
    // then
    let plain = draw("A -> B");
    let paint = |scene: &RenderedScene| fill(find(scene, "participant"));
    assert_ne!(paint(&themed), paint(&plain));
    assert_eq!(paint(&unknown), paint(&plain));
    let texts = unknown.diagnostics.join("\n");
    assert!(texts.contains("line 2") && texts.contains("never-heard-of"));
}

#[test]
fn should_choose_colours_by_the_scheme() {
    // given
    let body = "skinparam participantBackgroundColor ?red:lime\nA -> B";
    // when
    let paints = [ColorScheme::Light, ColorScheme::Dark].map(|color_scheme| {
        let options = RenderOptions {
            color_scheme,
            ..RenderOptions::default()
        };
        fill(find(&draw_with(body, options), "participant"))
    });
    // then
    assert_ne!(paints[0], paints[1]);
}

#[test]
fn should_place_texts_around_the_diagram() {
    // given
    let body = "A -> B : hello
caption Below
title
Two
lines
end title
legend top right
Key
endlegend
header Head
footer Foot
mainframe sd **Main**";
    // when
    let scene = draw(body);
    // then
    let top = |kind: &str| {
        let shapes = find(&scene, kind).shapes.iter();
        shapes
            .filter_map(|shape| match shape {
                Shape::Text(run) => Some(run.origin.y),
                _ => None,
            })
            .fold(f64::INFINITY, f64::min)
    };
    let order = [
        "header",
        "title",
        "legend",
        "mainframe",
        "message",
        "caption",
        "footer",
    ];
    let tops: Vec<_> = order.iter().map(|kind| top(kind)).collect();
    assert!(tops.is_sorted(), "{tops:?}");
    let title: Vec<_> = text_of(find(&scene, "title"))
        .iter()
        .map(|text| text.0)
        .collect();
    assert_eq!(title, ["Two", "lines"]);
}

#[test]
fn should_draw_tables_and_markup_in_legends() {
    // given
    let body = "A -> B\nlegend\n|<#08427B> **person** | other |\nend legend";
    // when
    let drawn = draw(body);
    // then
    let legend = find(&drawn, "legend");
    let texts: String = text_of(legend).into_iter().map(|text| text.0).collect();
    assert_eq!(
        texts.split_whitespace().collect::<Vec<_>>(),
        ["person", "other"]
    );
    let brush = solid(0x08427b);
    assert!(styles(legend).any(|style| style.fill == brush));
}

#[test]
fn should_draw_sprites_in_messages_and_name_missing_ones() {
    for (name, remarks) in [("known", 0), ("unknown", 1)] {
        // given
        let body = format!("sprite $known [2x2/16] {{\nF0\n0F\n}}\nA -> B : <${name}> x");
        // when
        let drawn = draw(&body);
        // then
        assert_eq!(drawn.diagnostics.len(), remarks, "{:?}", drawn.diagnostics);
    }
}

#[test]
fn should_scale_the_finished_diagram() {
    // given
    let natural = draw("A -> B : hello");
    // when
    let double = draw("scale 2\nA -> B : hello");
    let fitted = draw("scale max 50 width\nA -> B : hello");
    let half = draw("scale .5\nA -> B : hello");
    // then
    // Pages end at whole points.
    let is_close = |drawn: f64, wanted: f64| (drawn - wanted).abs() <= 2.;
    assert!(is_close(
        double.scene.bounds.width,
        natural.scene.bounds.width * 2.
    ));
    assert!(is_close(
        half.scene.bounds.width,
        natural.scene.bounds.width / 2.
    ));
    assert!(is_close(fitted.scene.bounds.width, 50.));
    let size = |scene| text_of(find(scene, "message"))[0].2;
    assert_eq!(size(&double), size(&natural) * 2.);
}

#[test]
fn should_name_what_it_ignores() {
    // given
    let body = "skinparam wibble 3
<style>
participant { Wobble 1 }
</style>
hide stereotype
A -> B";
    // when
    let diagnostics = draw(body).diagnostics.join("\n");
    // then
    for parts in [
        ["line 2", "wibble"],
        ["line 4", "obble"],
        ["line 6", "hide stereotype"],
    ] {
        let found = diagnostics
            .lines()
            .any(|text| parts.iter().all(|part| text.contains(part)));
        assert!(found, "{parts:?} in {diagnostics}");
    }
}

fn count_points(element: &Element) -> usize {
    let paths = element.shapes.iter().filter_map(|shape| match shape {
        Shape::Path(path) => Some(path.segments.len()),
        _ => None,
    });
    paths.sum()
}

#[test]
fn should_draw_by_hand_only_when_asked() {
    for (line, is_drawn_by_hand) in [
        ("!option handwritten true", true),
        ("skinparam handwritten true", true),
        ("!option handwritten false", false),
        ("", false),
    ] {
        // given
        let diagrams = ["A -> B : x", "object C", "start\n:a;\nstop", "[*] --> S"];
        // when
        let scenes = diagrams.map(|diagram| draw(&format!("{line}\n{diagram}")));
        // then
        for scene in scenes {
            let most = scene.scene.elements.iter().map(count_points).max();
            assert_eq!(most > Some(20), is_drawn_by_hand, "{line}");
        }
    }
}

#[test]
fn should_keep_the_page_of_a_diagram_drawn_by_hand() {
    // given
    let body = "A -> B : x\nnote right : y";
    // when
    let [plain, drawn] =
        ["", "!option handwritten true\n"].map(|line| draw(&format!("{line}{body}")).scene);
    // then
    assert_eq!(plain.bounds, drawn.bounds);
}

#[test]
fn should_warn_of_the_old_name_of_the_look_in_every_diagram() {
    for diagram in ["A -> B : x", "object C", "start\n:a;\nstop"] {
        // given
        let body = format!("skinparam handwritten false\n{diagram}");
        // when
        let scene = draw(&body);
        // then
        let texts = text_of(find(&scene, "warnings"));
        assert!(
            texts.iter().any(|(text, ..)| text.contains("deprecated")),
            "{diagram}: {texts:?}"
        );
    }
}
