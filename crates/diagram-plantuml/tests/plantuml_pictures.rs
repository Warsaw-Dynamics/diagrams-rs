//! Sprites and pictures whose data stands in the source, in diagrams of different families.
use diagram_plantuml::{
    RenderOptions, RenderedScene, render_scene,
    scene::{Image, ImageFormat, Shape},
};

const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4z8DA8J8BAAf/Af8Bf4mnAAAAAElFTkSuQmCC";

fn draw(body: &str) -> RenderedScene {
    let options = RenderOptions::default();
    render_scene(&format!("@startuml\n{body}\n@enduml"), &options)
        .unwrap_or_else(|error| panic!("{body}: {error}"))
}

fn images(drawn: &RenderedScene) -> Vec<&Image> {
    let shapes = drawn
        .scene
        .elements
        .iter()
        .flat_map(|element| &element.shapes);
    shapes
        .filter_map(|shape| match shape {
            Shape::Image(image) => Some(image),
            _ => None,
        })
        .collect()
}

#[test]
fn should_draw_pictures_that_stand_in_the_source() {
    let svg = "sprite p <svg viewBox=\"0 0 4 2\">\n<circle cx=\"1\" cy=\"1\" r=\"1\"/>\n</svg>";
    let colors = "sprite p [4x2/color] {\n..zz..zz\nzz..zz..\n}";
    for (sprite, text, format, size) in [
        (
            svg.to_owned(),
            "<$p*2>".to_owned(),
            ImageFormat::Svg,
            (8., 4.),
        ),
        (
            colors.to_owned(),
            "<$p>".to_owned(),
            ImageFormat::Png,
            (4., 2.),
        ),
        (
            format!("sprite p {PNG}"),
            "<$p>".to_owned(),
            ImageFormat::Png,
            (2., 1.),
        ),
        (
            String::new(),
            format!("<img:{PNG}{{scale=3}}>"),
            ImageFormat::Png,
            (6., 3.),
        ),
    ] {
        for diagram in [
            format!("A -> B : {text}"),
            format!("rectangle \"{text}\" as r"),
            format!("start\n:{text};\nstop"),
        ] {
            // given
            let body = format!("{sprite}\n{diagram}");
            // when
            let drawn = draw(&body);
            // then
            let images = images(&drawn);
            assert_eq!(images.len(), 1, "{body}\n{:?}", drawn.diagnostics);
            assert_eq!(images[0].format, format, "{body}");
            let bounds = images[0].bounds;
            // Sprites grow with the letters, which have different sizes in the three diagrams.
            let letters = match diagram.split(' ').next() {
                _ if sprite.is_empty() => 13.,
                Some("rectangle") => 14.,
                Some("A") => 13.,
                _ => 12.,
            };
            let expected = (size.0 * letters / 13., size.1 * letters / 13.);
            let off = (bounds.width - expected.0).abs() + (bounds.height - expected.1).abs();
            assert!(off < 1e-9, "{body}: {bounds:?}");
        }
    }
}

#[test]
fn should_say_why_a_picture_is_a_box() {
    for (body, reason) in [
        (
            "A -> B : <img:https://example.test/a.png>",
            "not in the source",
        ),
        ("rectangle \"<img:logo.png>\" as r", "not in the source"),
        ("A -> B : <$nothing>", "not defined"),
        (
            "sprite p <svg width=\"9\" height=\"9\"><image href=\"file:///x\"/></svg>\nA -> B : <$p>",
            "refers to something else",
        ),
    ] {
        // given a picture that needs a file, the network or a definition
        // when
        let drawn = draw(body);
        // then
        assert!(images(&drawn).is_empty(), "{body}");
        let said = drawn.diagnostics.join("\n");
        assert!(said.contains(reason), "{body}: {said}");
    }
}
