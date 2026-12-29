use diagram_plantuml::{RenderOptions, render};

fn options() -> RenderOptions {
    RenderOptions::default()
}
fn source(body: &str) -> String {
    format!("@startchart\n{body}\n@endchart")
}
fn output(body: &str) -> String {
    let output = render(&source(body), &options()).unwrap();
    assert_eq!(output.family, "chart");
    usvg::Tree::from_str(&output.svg, &usvg::Options::default()).unwrap();
    output.svg
}

#[test]
fn should_render_original_chart_with_default_range_and_real_bar_heights() {
    // given
    let body = "x-axis \"Week\" [\"Mon\", \"Tue\", \"Wed\"]\nbar \"Orders\" [3, 5, 4] labels\nlegend right";
    // when
    let svg = output(body);
    let document = roxmltree::Document::parse(&svg).unwrap();
    let heights: Vec<f64> = document
        .descendants()
        .filter(|n| n.attribute("data-kind") == Some("chart-bar"))
        .map(|n| {
            n.children()
                .find(|n| n.has_tag_name("rect"))
                .unwrap()
                .attribute("height")
                .unwrap()
                .parse()
                .unwrap()
        })
        .collect();
    // then
    assert_eq!(heights, [9., 15., 12.]);
    assert!(svg.contains("100"));
    assert!(svg.contains("Week") && svg.contains("Orders"));
    assert_eq!(svg, output(body));
}

fn count(svg: &str, kind: &str) -> usize {
    svg.matches(&format!("data-kind=\"{kind}\"")).count()
}

#[test]
fn should_draw_every_kind_of_series() {
    // given
    let body = "h-axis [a, b, c]\nv-axis 0 --> 50 grid\nv2-axis \"Share\" 0 --> 1\nbar [1, 2, 3]\nline \"L\" [10, 20, 30] #red\nscatter [.1, .2, .3] #blue v2 <<triangle>>\narea [5, 6, 7] #green\nlegend top\nannotation \"here\" at (b, 20) <<arrow>>";
    // when
    let svg = output(body);
    // then
    for (kind, expected) in [
        ("chart-axis", 3),
        ("chart-grid", 1),
        ("chart-bar", 3),
        ("chart-line", 1),
        ("chart-point", 3),
        ("chart-area", 1),
        ("chart-legend", 4),
        ("chart-annotation", 1),
    ] {
        assert_eq!(count(&svg, kind), expected, "{kind}");
    }
    assert!(svg.contains("#ff0000") && svg.contains("Share"));
}

#[test]
fn should_draw_points_on_a_numeric_axis() {
    // given
    let body = "h-axis -10 --> 10\nv-axis 0 --> 50\nline [(-10,0), (10,50)]\nscatter [(0,25)]";
    // when
    let svg = output(body);
    // then
    assert_eq!(
        (count(&svg, "chart-line"), count(&svg, "chart-point")),
        (1, 1)
    );
}

#[test]
fn should_turn_the_titles_beside_the_axes() {
    // given
    let body = "h-axis [a, b]\nv-axis \"Money\" 0 --> 50\nv2-axis \"Share\" 0 --> 9\nbar [1, 2]";
    let level = body.replace("50\n", "50 label-top\n");
    // when
    let svg = output(body);
    // then
    assert_eq!(svg.matches("rotate(-90 ").count(), 1, "{svg}");
    assert_eq!(svg.matches("rotate(90 ").count(), 1, "{svg}");
    assert!(output(&level).matches("rotate(-90 ").next().is_none());
}

#[test]
fn should_leave_out_chart_lines_that_make_no_sense() {
    for line in [
        "bar [NaN, 2]",
        "bar [1, 2] junk",
        "v-axis 10 --> 0",
        "v-axis spacing 0",
        "area [(1, 2)]",
        "line [(1, 2)]",
    ] {
        // given
        let body = format!("h-axis [a, b]\nbar [1, 2]\n{line}");
        // when
        let output = render(&source(&body), &options()).unwrap();
        // then
        assert_eq!(
            output.diagnostics.len(),
            1,
            "{line}: {:?}",
            output.diagnostics
        );
        assert!(
            output.diagnostics[0].contains(line),
            "{:?}",
            output.diagnostics
        );
    }
}

#[test]
fn should_survive_extreme_charts() {
    for body in [
        "h-axis -1 --> 1e3 spacing 1",
        "v-axis 0 --> 999999999999999 spacing 1\nbar [1]\nh-axis [a]",
        "h-axis [a]\nv-axis 0 --> .0001\nbar [100000000000000] labels",
        "h-axis []\nbar []",
    ] {
        // when
        let result = render(&source(body), &options());
        // then
        let svg = result.map(|output| output.svg).unwrap_or_default();
        assert!(!svg.contains("NaN") && !svg.contains("inf"), "{body}");
    }
}

#[test]
fn should_bound_chart_model_output_and_cancellation() {
    // given
    let input = source("x-axis [\"a\",\"b\",\"c\"]\nbar [-10,0,150] labels\nlegend bottom");
    for resource in ["source", "model", "output", "cancel"] {
        let mut config = options();
        match resource {
            "source" => config.limits.source_bytes = 10,
            "model" => config.limits.model_items = 4,
            "output" => config.limits.svg_bytes = 100,
            _ => config.control.cancel(),
        };
        // when
        let result = render(&input, &config);
        // then
        assert!(result.is_err(), "{resource}");
    }
}

/// The shapes of `tag` in elements of `kind` as the numbers of `names`, to a thousandth.
fn places(svg: &str, (kind, tag): (&str, &str), names: [&str; 4]) -> Vec<[f64; 4]> {
    let document = roxmltree::Document::parse(svg).unwrap();
    let number = |node: roxmltree::Node<'_, '_>, name: &str| {
        let value: f64 = node.attribute(name).unwrap_or("0").parse().unwrap();
        (value * 1000.).round() / 1000.
    };
    let elements = document
        .descendants()
        .filter(|node| node.attribute("data-kind") == Some(kind));
    let shapes = elements.flat_map(|element| element.descendants());
    let shapes = shapes.filter(|node| node.has_tag_name(tag));
    shapes
        .map(|node| names.map(|name| number(node, name)))
        .collect()
}

#[test]
fn should_put_stacked_bars_where_plantuml_does() {
    // given
    let body = "h-axis [a, b, c]\nv-axis -20 --> 60\nbar \"One\" [10, -5, 20]\nbar \"Two\" [5, -8, 12]\nstackMode stacked\nlegend bottom";
    // when
    let svg = output(body);
    // then
    let bounds = ["x", "y", "width", "height"];
    assert_eq!(
        places(&svg, ("chart-bar", "rect"), bounds),
        [
            [96.667, 247.5, 80., 37.5],
            [96.667, 228.75, 80., 18.75],
            [230., 285., 80., 18.75],
            [230., 303.75, 80., 30.],
            [363.333, 210., 80., 75.],
            [363.333, 165., 80., 45.],
        ]
    );
    assert_eq!(
        places(&svg, ("chart-legend", "rect"), bounds),
        [[70., 410., 12., 12.], [129.482, 410., 12., 12.]]
    );
}

#[test]
fn should_turn_the_titles_of_upright_axes() {
    // given
    let body = "h-axis [a]\nv-axis \"Net\" 0 --> 1\nv2-axis \"Share\" 0 --> 1\nbar [1]";
    // when
    let svg = output(body);
    // then
    let document = roxmltree::Document::parse(&svg).unwrap();
    let turned: Vec<_> = document
        .descendants()
        .filter(|node| node.attribute("transform").is_some())
        .map(|node| {
            let turn = node.attribute("transform").unwrap();
            let numbers = turn.trim_start_matches("rotate(").trim_end_matches(')');
            let numbers: Vec<f64> = numbers.split(' ').map(|n| n.parse().unwrap()).collect();
            (node.text().unwrap(), numbers)
        })
        .collect();
    assert_eq!(turned.len(), 2);
    for ((text, numbers), expected) in turned.iter().zip([
        ("Net", [-90., 29.534, 221.795]),
        ("Share", [90., 510.466, 191.065]),
    ]) {
        assert_eq!(*text, expected.0);
        let is_near = |(number, expected): (&f64, f64)| (number - expected).abs() < 0.001;
        assert!(numbers.iter().zip(expected.1).all(is_near), "{numbers:?}");
    }
}

#[test]
fn should_draw_the_axes_of_a_chart_that_only_has_a_style() {
    // given
    let styled = source("<style>\nchartDiagram { FontSize 12 }\n</style>");
    // when
    let results = [styled, source("")].map(|source| render(&source, &options()));
    // then
    assert!(results[0].is_ok(), "{:?}", results[0]);
    assert!(results[1].is_err());
}
