use diagram_plantuml::{
    IncludeRequest, IncludeResolver, IncludedSource, Includes, RenderOptions, render, render_scene,
    scene::{Rect, Scene, Shape},
};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

fn options() -> RenderOptions {
    RenderOptions::default()
}

fn fixtures() -> Vec<PathBuf> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/plantuml");
    std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "puml")
        })
        .collect()
}

fn holds(outer: Rect, inner: Rect) -> bool {
    outer.union(inner) == outer
}

/// What a page has to hold: PlantUML counts a text down to its baseline only.
fn find_content(scene: &Scene) -> Option<Rect> {
    let shapes = scene.elements.iter().flat_map(|element| &element.shapes);
    let bounds = shapes.filter_map(|shape| match shape {
        Shape::Text(run) => Some(Rect {
            height: run.metrics.ascent,
            ..run.bounds()
        }),
        shape => shape.bounds(),
    });
    bounds.reduce(Rect::union)
}

fn texts(scene: &Scene) -> Vec<&str> {
    scene
        .elements
        .iter()
        .flat_map(|element| &element.shapes)
        .filter_map(|shape| match shape {
            Shape::Text(run) => Some(run.text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn should_keep_every_fixture_inside_its_canvas_with_unique_element_ids() {
    // given
    let fixtures = fixtures();
    assert!(fixtures.len() > 50);
    for path in fixtures {
        let source = std::fs::read_to_string(&path).unwrap();
        // when
        let scene = render_scene(&source, &options()).unwrap().scene;
        // then
        let content = find_content(&scene).unwrap();
        assert!(holds(scene.bounds, content), "{path:?}: {content:?}");
        let ids: BTreeSet<_> = scene.elements.iter().map(|element| &element.id).collect();
        assert_eq!(ids.len(), scene.elements.len(), "{path:?}");
        assert!(!texts(&scene).is_empty(), "{path:?}");
    }
}

#[test]
fn should_write_the_same_scene_as_svg() {
    // given
    let source = "@startuml\nAlice -> Bob : hello\n@enduml";
    // when
    let scene = render_scene(source, &options()).unwrap().scene;
    let svg = render(source, &options()).unwrap().svg;
    // then
    assert_eq!(scene.to_svg(usize::MAX).unwrap(), svg);
}

#[test]
fn should_name_real_families_before_the_generic_one() {
    // given
    let source = "@startuml\nAlice -> Bob : hello\n@enduml";
    // when
    let scene = render_scene(source, &options()).unwrap().scene;
    // then
    let runs = scene.elements.iter().flat_map(|element| &element.shapes);
    for shape in runs {
        let Shape::Text(run) = shape else { continue };
        assert_eq!(run.font.families.first().unwrap(), "Noto Sans");
        assert_eq!(run.font.families.last().unwrap(), "sans-serif");
    }
}

struct Recorder(Mutex<Vec<(String, Option<String>)>>);
impl IncludeResolver for Recorder {
    fn resolve(&self, request: &IncludeRequest<'_>) -> Result<IncludedSource, String> {
        let from = request.from.map(str::to_owned);
        self.0.lock().unwrap().push((request.path.into(), from));
        Err("not in this project".into())
    }
}

#[test]
fn should_ask_the_host_for_includes_and_report_its_refusal() {
    // given
    let host = Arc::new(Recorder(Mutex::default()));
    let options = RenderOptions {
        includes: Includes::Host(host.clone()),
        source_name: Some("docs/main.puml".into()),
        ..options()
    };
    // when
    let error = render_scene("@startuml\n!include ../a b.puml\n@enduml", &options).unwrap_err();
    // then
    let asked = host.0.lock().unwrap();
    assert_eq!(
        *asked,
        [("../a b.puml".into(), Some("docs/main.puml".into()))]
    );
    let message = error.to_string();
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("not in this project"), "{message}");
}
