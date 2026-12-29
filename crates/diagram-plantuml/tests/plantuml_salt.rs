use diagram_plantuml::{RenderOptions, render};

fn options() -> RenderOptions {
    RenderOptions::default()
}
fn input(body: &str) -> String {
    format!("@startsalt\n{body}\n@endsalt")
}
fn svg(body: &str) -> String {
    let output = render(&input(body), &options()).unwrap();
    assert_eq!(output.family, "salt");
    usvg::Tree::from_str(&output.svg, &usvg::Options::default()).unwrap();
    output.svg
}

#[test]
fn should_keep_widget_kinds_and_checked_dispatch_distinct() {
    // given
    let body = "{\nText | \"value   \" | [Apply]\n[X] | [] | [ ] Off\n(X) Selected | () | ( ) Other\n[x]\n}";
    // when
    let output = svg(body);
    let xml = roxmltree::Document::parse(&output).unwrap();
    let kinds: Vec<_> = xml
        .descendants()
        .filter_map(|n| n.attribute("data-kind"))
        .filter(|k| k.starts_with("salt-") && *k != "salt-table" && *k != "salt-cell")
        .collect();
    // then
    assert_eq!(
        kinds,
        [
            "salt-text",
            "salt-field",
            "salt-button",
            "salt-checkbox-on",
            "salt-checkbox-off",
            "salt-checkbox-off",
            "salt-radio-on",
            "salt-radio-off",
            "salt-radio-off",
            "salt-button"
        ]
    );
    for (kind, shape, count) in [
        ("salt-checkbox-on", "polygon", 1),
        ("salt-radio-on", "ellipse", 2),
        ("salt-radio-off", "ellipse", 1),
        ("salt-field", "polyline", 3),
    ] {
        let widget = xml
            .descendants()
            .find(|n| n.attribute("data-kind") == Some(kind))
            .unwrap();
        assert_eq!(
            widget
                .descendants()
                .filter(|n| n.has_tag_name(shape))
                .count(),
            count
        );
    }
}

#[test]
fn should_preserve_salt_raw_apostrophes_escaped_delimiters_and_pua() {
    // given
    let body = "{+\nliteral /' retained | \"value\"\nLabel \\| pipe | Brace \\{literal\\}\n\u{e000}\u{e001}\u{e002} | https://example.test/a\n}";
    // when
    let output = svg(body);
    // then
    for label in [
        "literal /&apos; retained",
        "Label | pipe",
        "Brace {literal}",
        "\u{e000}\u{e001}\u{e002}",
        "https://example.test/a",
    ] {
        assert!(output.contains(label), "{label}: {output}");
    }
}

#[test]
fn should_reserve_field_padding_and_real_colspan_width() {
    // given
    let plain = svg("{\n\"a\"\n}");
    let padded = svg("{\n\"a            \"\n}");
    let span = svg("{#\nA | B\n\"this is a wide field             \" | *\n}");
    let width = |source: &str| {
        roxmltree::Document::parse(source)
            .unwrap()
            .root_element()
            .attribute("width")
            .unwrap()
            .parse::<f64>()
            .unwrap()
    };
    // when / then
    assert!(width(&padded) >= width(&plain) + 80.);
    assert!(width(&span) > width(&padded));
}

#[test]
fn should_bound_source_model_depth_work_output_and_cancel_before_measurement() {
    // given
    let source = input("{#\nA | \"B   \"\n{ [X] C } | [Done]\n}");
    for resource in ["source", "model", "depth", "work", "svg", "cancel"] {
        let mut config = options();
        match resource {
            "source" => config.limits.source_bytes = 16,
            "model" => config.limits.model_items = 2,
            "depth" => config.limits.nesting_depth = 1,
            "work" => config.limits.layout_work = 10,
            "svg" => config.limits.svg_bytes = 4096,
            _ => config.control.cancel(),
        }
        let source = if resource == "svg" {
            input(&format!(
                "{{#\n{}\n}}",
                (0..8).map(|_| "[A]").collect::<Vec<_>>().join("\n")
            ))
        } else {
            source.clone()
        };
        // when
        let error = render(&source, &config).unwrap_err().to_string();
        // then
        let reason = match resource {
            "source" => "16-byte",
            "model" => "model items",
            "depth" => "nesting depth",
            "work" => "work units",
            "svg" => "SVG bytes",
            _ => "cancel",
        };
        assert!(error.contains(reason), "{resource}: {error}");
    }
}

#[test]
fn should_render_exact_reference_fixtures_deterministically() {
    // given
    for source in [
        include_str!("../../../fixtures/plantuml/saltbase.puml"),
        include_str!("../../../fixtures/plantuml/saltwidgets.puml"),
        include_str!("../../../fixtures/plantuml/saltliteral.puml"),
    ] {
        // when
        let a = render(source, &options()).unwrap();
        let b = render(source, &options()).unwrap();
        // then
        assert_eq!(a.family, "salt");
        assert_eq!(a.svg, b.svg);
        let tree = usvg::Tree::from_str(&a.svg, &usvg::Options::default()).unwrap();
        assert!(tree.size().width() > 0. && tree.size().height() > 0.);
    }
}

#[test]
fn should_preserve_escaped_leading_braces_and_split_unescaped_quoted_delimiters() {
    // given
    let body = "{\n\\{literal\\} | \"a\\|b\" | [c\\|d]\n}";
    // when
    let output = svg(body);
    // then
    assert!(output.contains("{literal}"));
    assert!(output.contains("a|b"));
    assert!(output.contains("c|d"));
}

#[test]
fn should_keep_ordinary_punctuation_and_resource_looking_data_literal() {
    // given
    let body = "{\n^ power | ? | C: notes\nN= label | https://example.test | /tmp/icon.png\nT literal | + label | ! literal\n}";
    // when
    let output = svg(body);
    // then
    for text in [
        "^ power",
        "C: notes",
        "N= label",
        "https://example.test",
        "/tmp/icon.png",
        "T literal",
        "+ label",
        "! literal",
    ] {
        assert!(output.contains(text), "{text}");
    }
}

#[test]
fn should_reject_a_table_in_another_wrapper() {
    // given
    let source = "@startwire\n{ A }\n@endwire";
    // when
    let result = render(source, &options());
    // then
    assert!(result.is_err());
}

#[test]
fn should_stop_salt_after_an_inflight_measurement_cancels() {
    use diagram_plantuml::{
        RenderControl, TextMeasurement, TextMeasurer,
        scene::{Font, TextMetrics},
    };
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    struct Cancel {
        control: RenderControl,
        calls: AtomicUsize,
    }
    impl TextMeasurer for Cancel {
        fn measure(&self, _: &Font, _: &str) -> Option<TextMetrics> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            self.control.cancel();
            None
        }
    }
    // given
    let mut config = options();
    let host = Arc::new(Cancel {
        control: config.control.clone(),
        calls: AtomicUsize::new(0),
    });
    config.text_measurement = TextMeasurement::Host(host.clone());
    // when
    let error = render(&input("{\nFirst | Second\n}"), &config)
        .unwrap_err()
        .to_string();
    // then
    assert!(error.contains("cancel"), "{error}");
    assert_eq!(host.calls.load(Ordering::Relaxed), 1);
}

#[test]
fn should_read_titles_above_tables_and_cells_inside_them() {
    // given
    let mut commands = vec![
        "title: Late title".to_owned(),
        "title : Late title".to_owned(),
        "legend: Late legend".to_owned(),
        "header: Late header".to_owned(),
        "footer: Late footer".to_owned(),
        "TiTlE: Late title".to_owned(),
    ];
    for alignment in ["left", "center", "right"] {
        for region in ["header", "footer"] {
            for separator in [" ", ": ", " : "] {
                commands.push(format!("{alignment} {region}{separator}Late chrome"));
            }
        }
    }
    commands.push("RiGhT\tHeAdEr:\tLate chrome".into());
    for command in &commands {
        let output = svg(&format!("{command}\n{{A}}"));
        assert!(
            output.contains("id=\"document-"),
            "missing prefix chrome for {command}"
        );
    }
    for command in &commands {
        // when
        let output = svg(&format!("{{\nA\n{command}\n}}"));
        // then
        assert!(
            output.contains("Late") && !output.contains("id=\"document-"),
            "{command} is not a cell"
        );
    }
}

#[test]
fn should_preserve_literal_controls_and_noncommand_text_near_chrome_keywords() {
    // given
    let body = "{\n\"title: field\" | [left header: button]\n[X] right footer: checkbox | (X) center header: radio\nsubtitle: ordinary | left title: ordinary\nright headerboard: ordinary | titlecase ordinary\n}";
    // when
    let output = svg(body);
    let xml = roxmltree::Document::parse(&output).unwrap();
    // then
    for text in [
        "title: field",
        "left header: button",
        "right footer: checkbox",
        "center header: radio",
        "subtitle: ordinary",
        "left title: ordinary",
        "right headerboard: ordinary",
        "titlecase ordinary",
    ] {
        assert!(output.contains(text), "missing {text}");
    }
    for kind in [
        "salt-field",
        "salt-button",
        "salt-checkbox-on",
        "salt-radio-on",
    ] {
        assert_eq!(
            xml.descendants()
                .filter(|n| n.attribute("data-kind") == Some(kind))
                .count(),
            1,
            "{kind}"
        );
    }
}

/// How many elements of `kind` there are, and how many shapes named `tag` are in them.
fn count(svg: &str, kind: &str, tag: &str) -> (usize, usize) {
    let xml = roxmltree::Document::parse(svg).unwrap();
    let elements: Vec<_> = xml
        .descendants()
        .filter(|node| node.attribute("data-kind") == Some(kind))
        .collect();
    let shapes = elements.iter().flat_map(|node| node.descendants());
    let shapes = shapes.filter(|node| node.has_tag_name(tag)).count();
    (elements.len(), shapes)
}

#[test]
fn should_draw_the_border_a_panel_asks_for() {
    for (opener, lines) in [
        ("{", 0),
        ("{+", 8),
        ("{#", 12),
        ("{-", 6),
        ("{!", 6),
        ("{^", 8),
    ] {
        // given
        let body = format!("{opener}\nA | B\nC | D\n}}");
        // when
        let output = svg(&body);
        // then
        assert_eq!(
            count(&output, "salt-table", "polyline").1,
            lines,
            "{opener}"
        );
    }
}

#[test]
fn should_draw_the_widgets_that_hold_others() {
    // given
    let body = "{+\n{* File | Edit\nFile | New | - | Quit }\n{/ One | Two }\n{T+\n+A | [b]\n++C | x\n}\n{S\ny }\n{^\"Box\"\n^Pick^one^two^\n}\n{ N= | [Top] | S= | low }\n....\n<<dot\nXX.\n.XX\n>>\n<<dot>>\n}";
    // when
    let output = svg(body);
    // then
    for (kind, elements) in [
        ("salt-menu", 1),
        ("salt-list", 2),
        ("salt-tabs", 1),
        ("salt-tree", 1),
        ("salt-tree-border", 1),
        ("salt-scrollbar", 1),
        ("salt-title", 1),
        ("salt-droplist", 1),
        ("salt-button", 2),
        ("salt-line", 1),
        ("salt-image", 2),
    ] {
        assert_eq!(count(&output, kind, "g").0, elements, "{kind}");
    }
    assert!(output.rfind("salt-list") > output.rfind("salt-image"));
}

#[test]
fn should_draw_black_on_white_and_the_other_way_round_in_the_dark() {
    // given
    let source = input("{+\n[Save]\n}");
    let dark = RenderOptions {
        color_scheme: diagram_plantuml::ColorScheme::Dark,
        ..options()
    };
    // when
    let light = render(&source, &options()).unwrap().svg;
    let dark = render(&source, &dark).unwrap().svg;
    // then
    assert!(light.contains("#eeeeee") && light.contains("#000000"));
    assert!(dark.contains("#222222") && dark.contains("stroke=\"#ffffff\""));
}
