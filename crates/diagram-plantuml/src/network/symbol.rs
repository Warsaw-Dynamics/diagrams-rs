//! The shape of a server around its description.
//! Translated from PlantUML MIT `asSmall` of decoration/symbol/USymbolCloud, USymbolCollections, USymbolFile,
//! USymbolFolder and USymbolHexagon. Copyright 2009-2024 Arnaud Roques.
use crate::{
    graphs::{
        block::Block,
        enclose_text,
        symbols::{Surrounding, surround},
    },
    kit::{
        cloud::trace_cloud,
        draw::{look_of, stroke_of},
    },
    scene::{Path, Point, Rect, Segment, Shape, Stroke, Style as Look},
    style::Style,
};

type Size = (f64, f64);

/// The shape called `name` around a text, or a rectangle.
pub(super) fn enclose(name: Option<&str>, words: &Block, style: &Style) -> Option<Surrounding> {
    let name = name.unwrap_or("rectangle").to_ascii_lowercase();
    let text = (words.width, words.height);
    match name.as_str() {
        "usecase" => Some(enclose_in_ellipse(words, style)),
        "cloud" => Some(enclose_in_cloud(text, style)),
        "folder" if style.round_corner == 0. => Some(enclose_in_folder(text, style)),
        "file" if style.round_corner == 0. => Some(enclose_in_file(text, style)),
        "hexagon" => Some(leave_room_for_hexagon(text)),
        "collections" => surround(&name, text, style).map(|sheets| Surrounding {
            text: (sheets.text.0 - 2., sheets.text.1 - 2.),
            ..sheets
        }),
        "package" => surround("rectangle", text, style),
        _ => surround(&name, text, style).or_else(|| surround("rectangle", text, style)),
    }
}

fn enclose_in_ellipse(words: &Block, style: &Style) -> Surrounding {
    let (size, text) = enclose_text(words);
    let bounds = Rect::new(Point::new(0., 0.), size.0, size.1);
    let shapes = vec![Shape::Ellipse {
        bounds,
        style: look_of(style),
    }];
    Surrounding { size, text, shapes }
}

fn enclose_in_cloud((width, height): Size, style: &Style) -> Surrounding {
    const MARGIN: f64 = 15.;
    let size = (width + 2. * MARGIN, height + 2. * MARGIN);
    let outline = Shape::Path(Path {
        segments: trace_cloud(size.0, size.1),
        style: look_of(style),
    });
    Surrounding {
        size,
        text: (MARGIN, MARGIN),
        shapes: vec![outline],
    }
}

fn enclose_in_folder((width, height): Size, style: &Style) -> Surrounding {
    /// Of the name in the tab, which nobody sees.
    const NAME: Size = (40., 15.);
    const TAB: Size = (NAME.0 + 6., NAME.1 + 6.);
    const SLOPE: f64 = 7.;
    let size = (width.max(NAME.0) + 30., height + NAME.1 + 23.);
    let corners = [
        (0., 0.),
        (TAB.0, 0.),
        (TAB.0 + SLOPE, TAB.1),
        (size.0, TAB.1),
        size,
        (0., size.1),
    ];
    let rule = [(0., TAB.1), (TAB.0 + SLOPE, TAB.1)];
    let rule = stroke_of(style).map(|stroke| trace(&rule, stroke));
    let outline = Shape::Path(Path::polygon(&corners.map(point), look_of(style)));
    Surrounding {
        size,
        text: (10., 13. + NAME.1),
        shapes: [outline].into_iter().chain(rule).collect(),
    }
}

fn enclose_in_file((width, height): Size, style: &Style) -> Surrounding {
    const MARGIN: f64 = 10.;
    const EAR: f64 = 10.;
    let size = (width + 2. * MARGIN, height + 2. * MARGIN);
    let corners = [
        (0., 0.),
        (0., size.1),
        size,
        (size.0, EAR),
        (size.0 - EAR, 0.),
    ];
    let ear = [(size.0 - EAR, 0.), (size.0 - EAR, EAR), (size.0, EAR)];
    let ear = Path {
        segments: vec![
            Segment::MoveTo(point(ear[0])),
            Segment::LineTo(point(ear[1])),
            Segment::LineTo(point(ear[2])),
        ],
        style: look_of(style),
    };
    let sheet = Path::polygon(&corners.map(point), look_of(style));
    Surrounding {
        size,
        text: (MARGIN, MARGIN),
        shapes: vec![Shape::Path(sheet), Shape::Path(ear)],
    }
}

/// PlantUML shows no outline here, only the text in the middle of twice its width.
fn leave_room_for_hexagon((width, height): Size) -> Surrounding {
    const MARGIN: f64 = 5.;
    Surrounding {
        size: (width * 2., height + 2. * MARGIN),
        text: (width / 2., MARGIN),
        shapes: Vec::new(),
    }
}

fn point((x, y): Size) -> Point {
    Point::new(x, y)
}

fn trace(ends: &[Size; 2], stroke: Stroke) -> Shape {
    Shape::Path(Path::polyline(&ends.map(point), Look::stroked(stroke)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{kit::skin::Skin, style::color::ColorScheme};

    #[test]
    fn should_draw_use_cases_as_ellipses() {
        // given
        let style =
            Skin::of(Default::default(), ColorScheme::Light).find(&["nwdiagDiagram", "server"]);
        let words = Block::space(40., 20.);
        // when
        let shape = enclose(Some("usecase"), &words, &style).unwrap();
        // then
        assert!(matches!(shape.shapes.as_slice(), [Shape::Ellipse { .. }]));
    }

    #[test]
    fn should_leave_room_as_plantuml_does() {
        // given
        let style =
            Skin::of(Default::default(), ColorScheme::Light).find(&["nwdiagDiagram", "server"]);
        for (name, size, text) in [
            ("cloud", (70., 50.), (15., 15.)),
            ("folder", (70., 58.), (10., 28.)),
            ("file", (60., 40.), (10., 10.)),
            ("Hexagon", (80., 30.), (20., 5.)),
            ("no such shape", (60., 40.), (10., 10.)),
        ] {
            // when
            let words = Block::space(40., 20.);
            let shape = enclose(Some(name), &words, &style).unwrap();
            // then
            assert_eq!((shape.size, shape.text), (size, text), "{name}");
        }
    }
}
