//! Wireframes, networks and timing diagrams stand where PlantUML puts them; the numbers are from its own pictures.
use diagram_plantuml::{RenderOptions, render};

struct Picture(String);

impl Picture {
    fn draw(source: &str) -> Self {
        let options = RenderOptions::default();
        Self(render(source, &options).unwrap().svg)
    }

    fn read(&self, tag: &str, names: &[&str]) -> Vec<(String, Vec<f64>)> {
        let xml = roxmltree::Document::parse(&self.0).unwrap();
        let nodes = xml.descendants().filter(|node| node.has_tag_name(tag));
        let read = |node: roxmltree::Node<'_, '_>| {
            let text = node.descendants().filter_map(|part| part.text()).next();
            let numbers = names
                .iter()
                .filter_map(|name| node.attribute(*name)?.parse().ok());
            (text.unwrap_or_default().to_owned(), numbers.collect())
        };
        nodes.map(read).collect()
    }

    fn assert_text(&self, words: &str, place: [f64; 2]) {
        let texts = self.read("text", &["x", "y"]);
        let found = texts
            .iter()
            .any(|(text, at)| text == words && is_near(at, &place));
        assert!(found, "{words} at {place:?}: {texts:?}");
    }

    fn assert_box(&self, bounds: [f64; 4]) {
        let boxes = self.read("rect", &["x", "y", "width", "height"]);
        let found = boxes.iter().any(|(_, at)| is_near(at, &bounds));
        assert!(found, "{bounds:?}: {boxes:?}");
    }

    fn assert_page(&self, size: [f64; 2]) {
        let page = self.read("svg", &["width", "height"]);
        assert!(is_near(&page[0].1, &size), "{size:?}: {:?}", page[0].1);
    }
}

fn is_near(found: &[f64], expected: &[f64]) -> bool {
    let mut pairs = found.iter().zip(expected);
    found.len() == expected.len() && pairs.all(|(a, b)| (a - b).abs() < 0.01)
}

#[test]
fn should_place_the_widgets_of_a_wireframe() {
    // given
    let source = "@startsalt\n{^Box\n [X] Yes | ^One^\n \"ab\" | [Go]\n}\n@endsalt\n";
    // when
    let picture = Picture::draw(source);
    // then
    picture.assert_page([94., 93.]);
    picture.assert_text("Box", [11., 17.828]);
    picture.assert_text("Yes", [26., 35.172]);
    picture.assert_box([8., 25.516, 10., 10.]);
    picture.assert_box([47.308, 22.344, 39., 19.344]);
    picture.assert_text("ab", [9., 57.516]);
    picture.assert_box([49.808, 47.188, 20., 20.344]);
    picture.assert_text("Go", [51.81, 62.016]);
}

#[test]
fn should_place_the_servers_of_a_network() {
    // given
    let source = "@startnwdiag\nnetwork a {\n address = \"10.x\"\n s1 [address = \"1\"]\n s2 [shape = folder]\n}\nnetwork b {\n s1 [address = \"2\"]\n}\n@endnwdiag\n";
    // when
    let picture = Picture::draw(source);
    // then
    picture.assert_page([202., 212.]);
    picture.assert_text("10.x", [5., 34.172]);
    picture.assert_box([33.292, 18.844, 162.612, 5.]);
    picture.assert_box([33.292, 155.152, 70., 5.]);
    picture.assert_box([48.292, 68.826, 32.612, 36.344]);
    picture.assert_text("1", [63.452, 48.103]);
    picture.assert_text("2", [63.452, 134.429]);
    picture.assert_text("s2", [120.904, 100.654]);
}

#[test]
fn should_place_the_states_of_players() {
    // given
    let source = "@startuml\nconcise \"Web\" as W\nrobust \"DB\" as D\n@0\nW is Idle\nD is Low\n@100\nW is Busy\nD is High\n@enduml\n";
    // when
    let picture = Picture::draw(source);
    // then
    picture.assert_page([177., 183.]);
    picture.assert_text("Web", [25., 34.966]);
    picture.assert_text("Idle", [65.276, 61.724]);
    picture.assert_text("Busy", [113.784, 61.724]);
    picture.assert_text("Low", [25., 134.792]);
    picture.assert_text("High", [25., 114.792]);
    picture.assert_text("100", [92.346, 164.895]);
}
