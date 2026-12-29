//! What a reader of a PlantUML picture would miss: lost content, wrong places, markup shown as text.
use diagram_plantuml::{
    RenderOptions, RenderedScene, render_scene,
    scene::{Element, Shape, TextRun},
};

fn draw(source: &str) -> RenderedScene {
    let options = RenderOptions::default();
    render_scene(source, &options).unwrap()
}

fn runs(drawn: &RenderedScene) -> Vec<&TextRun> {
    let shapes = drawn
        .scene
        .elements
        .iter()
        .flat_map(|element| &element.shapes);
    let runs = shapes.filter_map(|shape| match shape {
        Shape::Text(run) => Some(run),
        _ => None,
    });
    runs.collect()
}

fn find(drawn: &RenderedScene, is_wanted: impl Fn(&Element) -> bool) -> &Element {
    let mut elements = drawn.scene.elements.iter();
    elements.find(|element| is_wanted(element)).unwrap()
}

fn right_edge(element: &Element) -> f64 {
    let bounds = element.shapes.iter().filter_map(|shape| match shape {
        Shape::Path(path) => path.bounds(),
        Shape::Rect(rect) => Some(rect.bounds),
        _ => None,
    });
    bounds.map(|bounds| bounds.right()).fold(0., f64::max)
}

#[test]
fn should_draw_the_link_of_a_group_to_itself_at_its_border() {
    // given
    let source = "@startuml\nstate Outer {\n[*] --> Inner\n}\nOuter --> Outer : again\n@enduml";
    // when
    let drawn = draw(source);
    // then
    let frame = find(&drawn, |element| element.kind == "state-composite");
    let link = find(&drawn, |element| element.name == "again");
    let (border, reach) = (right_edge(frame), right_edge(link));
    assert!(reach > border + 10., "{reach} {border}");
    assert!(drawn.scene.bounds.right() >= reach);
}

#[test]
fn should_tell_which_lines_of_a_wireframe_are_lost() {
    // given
    let source = "@startsalt\n{\n[OK]\n}\n[lost]\n@endsalt";
    // when
    let drawn = draw(source);
    // then
    assert_eq!(drawn.diagnostics.len(), 1, "{:?}", drawn.diagnostics);
    assert!(drawn.diagnostics[0].contains("line 5") && drawn.diagnostics[0].contains("[lost]"));
}

#[test]
fn should_count_the_lost_lines_it_does_not_name() {
    // given
    let lost = "what is this\n".repeat(30);
    let source = format!(
        "@startuml\nA -> B : hi\n{}{lost}@enduml",
        "A -> B\n".repeat(60)
    );
    // when
    let drawn = draw(&source);
    // then
    let last = drawn.diagnostics.last().unwrap();
    assert!(last.contains("10 more lines"), "{:?}", drawn.diagnostics);
}

#[test]
fn should_read_markup_in_file_names_but_keep_double_underscores() {
    // given
    let source = "@startfiles\n/src/**main**.rs\n/src/__init__.py\n@endfiles";
    // when
    let drawn = draw(source);
    // then
    let texts: Vec<_> = runs(&drawn).iter().map(|run| run.text.as_str()).collect();
    assert_eq!(texts.concat(), "srcmain.rs__init__.py", "{texts:?}");
}

#[test]
fn should_centre_the_lines_of_a_node_when_its_style_asks() {
    // given
    let body = |side: &str| {
        format!(
            "@startmindmap\n<style>\nnode {{\nHorizontalAlignment {side}\n}}\n</style>\n* wide enough\\nx\n@endmindmap"
        )
    };
    // when
    let [left, centre] = ["left", "center"].map(|side| {
        let drawn = draw(&body(side));
        let run = runs(&drawn).into_iter().find(|run| run.text == "x");
        run.unwrap().origin.x
    });
    // then
    assert!(centre > left + 10., "{centre} {left}");
}

#[test]
fn should_not_show_the_stereotype_that_names_a_shape() {
    // given
    let source = "@startuml\nnamespace client <<package>> {\n}\nclass A\n@enduml";
    // when
    let drawn = draw(source);
    // then
    assert!(runs(&drawn).iter().all(|run| !run.text.contains("package")));
}

#[test]
fn should_draw_the_plain_theme_with_its_large_title_and_open_circles() {
    // given
    let source = "@startuml\n!theme plain\ntitle Big\n[*] --> A\n@enduml";
    // when
    let drawn = draw(source);
    // then
    let title = runs(&drawn).into_iter().find(|run| run.text == "Big");
    assert_eq!(title.unwrap().font.size, 22.);
    let start = find(&drawn, |element| element.kind == "state-initial");
    let fill = start.shapes.iter().find_map(|shape| match shape {
        Shape::Ellipse { style, .. } => style.fill.clone(),
        _ => None,
    });
    assert_eq!(fill, Some(diagram_plantuml::scene::Color::WHITE.into()));
}

#[test]
fn should_replace_pictures_that_are_too_large_together() {
    // given
    let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAACAAAAAgACAIAAAA=";
    let lines: String = (0..12)
        .map(|n| format!("class \"<img:{png}> {n}\" as A{n}\n"))
        .collect();
    // when
    let drawn = draw(&format!("@startuml\n{lines}@enduml"));
    // then
    let shapes = drawn
        .scene
        .elements
        .iter()
        .flat_map(|element| &element.shapes);
    let images = shapes.filter(|shape| matches!(shape, Shape::Image(_)));
    assert_eq!(images.count(), 8);
    assert!(
        drawn
            .diagnostics
            .iter()
            .any(|line| line.contains("too large together"))
    );
}
