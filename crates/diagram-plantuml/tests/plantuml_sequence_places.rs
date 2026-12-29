//! Sequence diagrams stand where PlantUML puts them; the numbers are from its own pictures.
use diagram_plantuml::{RenderOptions, render};

struct Picture(String);

impl Picture {
    fn draw(body: &str) -> Self {
        let options = RenderOptions::default();
        Self(
            render(&format!("@startuml\n{body}\n@enduml"), &options)
                .unwrap()
                .svg,
        )
    }

    fn assert_page(&self, size: [f64; 2]) {
        let xml = roxmltree::Document::parse(&self.0).unwrap();
        assert_eq!(
            size.map(Some),
            ["width", "height"].map(|name| read_number(xml.root_element(), name))
        );
    }

    fn assert_texts(&self, expected: &[(&str, f64, f64)]) {
        let xml = roxmltree::Document::parse(&self.0).unwrap();
        let texts = xml.descendants().filter(|node| node.has_tag_name("text"));
        let found: Vec<_> = texts
            .filter_map(|node| {
                Some((
                    node.text()?.trim(),
                    read_number(node, "x")?,
                    read_number(node, "y")?,
                ))
            })
            .collect();
        for (words, x, y) in expected {
            let is_there = |(text, left, base): &(&str, f64, f64)| {
                text == words && is_near(&[*left, *base], &[*x, *y])
            };
            assert!(found.iter().any(is_there), "{words} at {x} {y}: {found:?}");
        }
    }

    fn assert_lines(&self, expected: &[[f64; 4]]) {
        let xml = roxmltree::Document::parse(&self.0).unwrap();
        let lines = xml
            .descendants()
            .filter_map(|node| node.attribute("points"));
        let found: Vec<Vec<f64>> = lines
            .map(|points| {
                points
                    .split([' ', ','])
                    .filter_map(|number| number.parse().ok())
                    .collect()
            })
            .collect();
        for line in expected {
            assert!(
                found.iter().any(|points| is_near(points, line)),
                "{line:?}: {found:?}"
            );
        }
    }
}

fn read_number(node: roxmltree::Node<'_, '_>, name: &str) -> Option<f64> {
    node.attribute(name)?.parse().ok()
}

fn is_near(found: &[f64], expected: &[f64]) -> bool {
    let mut pairs = found.iter().zip(expected);
    found.len() == expected.len() && pairs.all(|(a, b)| (a - b).abs() < 0.01)
}

#[test]
fn should_place_a_message_with_its_note() {
    // given
    let body = "A -> B : hello\nnote right : a note";
    // when
    let picture = Picture::draw(body);
    // then
    picture.assert_page([156., 144.]);
    picture.assert_texts(&[("A", 17., 31.966), ("B", 70.862, 121.74)]);
    picture.assert_texts(&[("hello", 28.473, 69.965), ("a note", 86.412, 75.965)]);
    picture.assert_lines(&[
        [21.473, 44.068, 21.473, 99.774],
        [21.473, 75.774, 69.412, 75.774],
    ]);
}

#[test]
fn should_place_groups_lives_and_messages_to_oneself() {
    // given
    let body = "A -> B : ask\nactivate B\nB -> B : think\nalt fine\nB --> A : ok\nelse not\nB --> A : no\nend\ndeactivate B";
    // when
    let picture = Picture::draw(body);
    // then
    picture.assert_page([155., 315.]);
    picture.assert_texts(&[
        ("think", 90.462, 101.671),
        ("alt", 28., 147.377),
        ("[fine]", 90.459, 146.239),
    ]);
    picture.assert_texts(&[
        ("ok", 46., 180.083),
        ("[not]", 18., 208.651),
        ("no", 46., 232.771),
    ]);
    picture.assert_lines(&[
        [34., 185.892, 72.462, 185.892],
        [13., 194.892, 135.081, 194.892],
    ]);
}

#[test]
fn should_place_the_sections_of_notes() {
    // given
    let body = "note over A\nabc\n----\ndef\n== k ==\nghi\nend note\n== later ==\nref over A : see";
    // when
    let picture = Picture::draw(body);
    // then
    picture.assert_page([110., 304.]);
    picture.assert_texts(&[
        ("abc", 21., 75.965),
        ("def", 21., 97.671),
        ("k", 34.721, 118.877),
        ("ghi", 21., 137.083),
    ]);
    picture.assert_texts(&[
        ("later", 36.359, 182.789),
        ("ref", 41.719, 216.495),
        ("see", 50.884, 236.426),
    ]);
    picture.assert_lines(&[
        [16., 79.774, 60.383, 79.774],
        [41.663, 116.333, 60.383, 116.333],
    ]);
}

#[test]
fn should_give_later_styles_only_to_later_participants() {
    // given
    let body = "skinparam guillemet false\nparticipant A << spare part >>\nskinparam participantFontSize 30\nA -> B : one\\n\\ttwo";
    // when
    let picture = Picture::draw(body);
    // then
    picture.assert_page([182., 200.]);
    picture.assert_texts(&[
        ("<< spare part >>", 17., 34.69),
        ("A", 64.474, 53.758),
        ("B", 144.894, 49.07),
    ]);
    picture.assert_texts(&[("one", 75.947, 91.757), ("two", 102.987, 109.463)]);
}

#[test]
fn should_draw_with_the_skin_called_rose() {
    // given
    let body = "skin rose\nA -> B : hello";
    // when
    let picture = Picture::draw(body);
    // then
    picture.assert_page([101., 146.]);
    picture.assert_texts(&[("B", 70.862, 119.74), ("hello", 30.473, 73.965)]);
}
