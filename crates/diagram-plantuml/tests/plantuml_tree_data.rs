use diagram_plantuml::{RenderOptions, render};

fn options() -> RenderOptions {
    RenderOptions::default()
}

fn checked(family: &str, body: &str) -> String {
    let source = format!("@start{family}\n{body}\n@end{family}");
    let result = render(&source, &options()).unwrap();
    assert_eq!(result.family, family);
    assert_eq!(result.svg, render(&source, &options()).unwrap().svg);
    let tree = usvg::Tree::from_str(&result.svg, &usvg::Options::default()).unwrap();
    assert!(tree.size().width().is_finite() && tree.size().width() > 0.);
    assert!(tree.size().height().is_finite() && tree.size().height() > 0.);
    result.svg
}

#[test]
fn should_keep_long_root_prefixes_and_aliases_distinct_from_display_labels() {
    // given
    let prefix = "*".repeat(16_385);
    let alias = "a".repeat(16_385);
    let cases = [
        ("mindmap", format!("{prefix} Root")),
        ("wbs", format!("{prefix} Root")),
        ("wbs", format!("*({alias}) Root")),
        ("wbs", format!("* \"Root\" as {alias}")),
    ];
    // when
    let outputs = cases
        .iter()
        .map(|(family, body)| checked(family, body))
        .collect::<Vec<_>>();
    // then
    for output in outputs {
        assert!(output.contains("Root"));
    }
    let label = "x".repeat(65_537);
    for (family, body) in [
        ("mindmap", format!("* {label}")),
        ("wbs", format!("* \"{label}\" as code")),
    ] {
        let source = format!("@start{family}\n{body}\n@end{family}");
        let error = render(&source, &options()).unwrap_err();
        assert!(
            matches!(error, diagram_plantuml::RenderError::Backend(ref message) if message == "PlantUML label bytes value 65537 exceeds limit 65536"),
            "{error}"
        );
    }
}

#[test]
fn should_preserve_json_duplicate_rows_types_and_container_row_connections() {
    // given
    let body =
        r#"{"z":1,"a":{"nested":null},"z":3,"flag":true,"ports":[80,443],"empty":{},"array":[]}"#;
    // when
    let result = checked("json", body);
    let xml = roxmltree::Document::parse(&result).unwrap();
    let rows: Vec<_> = xml
        .descendants()
        .filter(|n| {
            n.attribute("data-owner") == Some("d0")
                && n.attribute("data-kind")
                    .is_some_and(|k| k.starts_with("data-row-"))
        })
        .collect();
    // then
    assert_eq!(
        rows.iter()
            .map(|n| n.attribute("data-name").unwrap())
            .collect::<Vec<_>>(),
        ["z", "a", "z", "flag", "ports", "empty", "array"]
    );
    assert_eq!(rows[0].attribute("data-kind"), Some("data-row-number"));
    assert_eq!(rows[3].attribute("data-kind"), Some("data-row-boolean"));
    let links: Vec<_> = xml
        .descendants()
        .filter(|n| n.attribute("data-kind") == Some("data-link"))
        .collect();
    assert_eq!(links.len(), 4);
    assert_eq!(links[0].attribute("data-owner"), rows[1].attribute("id"));
    assert_eq!(links[1].attribute("data-owner"), rows[4].attribute("id"));
}

#[test]
fn should_keep_yaml_string_types_duplicates_quotes_flow_and_literal_blocks() {
    // given
    let body = "z: first\na: 2\nz: last\n\"a:b\": \"v:c # text\"\nflag: true\nnil: null\nobj: {}\nseq: []\ntext: |\n  first\n  second: value\nnext: 'it''s'\nescape: \"x\\\\y\"";
    // when
    let result = checked("yaml", body);
    let xml = roxmltree::Document::parse(&result).unwrap();
    let rows: Vec<_> = xml
        .descendants()
        .filter(|n| {
            n.attribute("data-owner") == Some("d0")
                && n.attribute("data-kind")
                    .is_some_and(|k| k.starts_with("data-row-"))
        })
        .collect();
    let labels: Vec<_> = xml
        .descendants()
        .filter(|n| n.has_tag_name("text"))
        .filter_map(|n| n.text())
        .collect();
    // then
    assert_eq!(
        rows.iter()
            .map(|n| n.attribute("data-name").unwrap())
            .collect::<Vec<_>>(),
        [
            "z", "a", "a:b", "flag", "nil", "obj", "seq", "text", "next", "escape"
        ]
    );
    assert_eq!(rows[1].attribute("data-kind"), Some("data-row-string"));
    for text in [
        "last",
        "2",
        "v:c # text",
        "true",
        "null",
        "{}",
        "first second: value",
        "it''s",
        "x\\y",
    ] {
        assert!(labels.contains(&text), "{text:?}: {labels:?}");
    }
}

#[test]
fn should_show_apostrophes_unicode_and_resource_looking_text_as_written() {
    // given
    let body = r#"{"x":"it's __plain__ /' */ https://example.test/a:b # !include","u":"\uD83D\uDE00 & < >","slash":"a\\nb"}"#;
    // when
    let result = checked("json", body);
    let xml = roxmltree::Document::parse(&result).unwrap();
    let labels: Vec<_> = xml
        .descendants()
        .filter(|n| n.has_tag_name("text"))
        .filter_map(|n| n.text())
        .collect();
    // then
    assert!(labels.contains(&"it's __plain__ /' */ https://example.test/a:b # !include"));
    assert!(labels.contains(&"😀 & < >"));
    assert!(labels.contains(&"a") && labels.contains(&"b"));
}

#[test]
fn should_reject_invalid_data_syntax() {
    // given
    let cases = [
        ("json", "{\"x\":1,}"),
        ("json", "{\"x\":01}"),
        ("json", "[1] trailing"),
        ("json", "{\"x\":1e999999}"),
        ("json", "{\"x\":\"\\q\"}"),
        ("json", "// comment\n{}"),
        ("json", "#comment\n{}"),
        ("yaml", "only words"),
        ("yaml", "a: [b, c]\n- d"),
    ];
    for (family, body) in cases {
        // when
        let result = render(&format!("@start{family}\n{body}\n@end{family}"), &options());
        // then
        assert!(result.is_err(), "admitted {family}: {body}");
    }
}

#[test]
fn should_enforce_source_model_depth_work_output_limits_for_new_families() {
    // given
    for (family, body) in [
        ("mindmap", "* Root\n** Child\n*** Grandchild"),
        ("wbs", "* Root\n** Child\n*** Grandchild"),
        ("json", "{\"a\":{\"b\":[1,2,3]}}"),
        ("yaml", "a:\n  b:\n    - one\n    - two"),
    ] {
        for limit in 0..5 {
            let mut config = options();
            match limit {
                0 => config.limits.source_bytes = 8,
                1 => config.limits.model_items = 1,
                2 => config.limits.nesting_depth = 1,
                3 => config.limits.layout_work = 8,
                _ => config.limits.svg_bytes = 256,
            }
            // when
            let result = render(&format!("@start{family}\n{body}\n@end{family}"), &config);
            // then
            assert!(result.is_err(), "ignored limit {limit} in {family}");
        }
    }
}

#[test]
fn should_not_expand_yaml_aliases() {
    // given
    let body = "a: &a [x,x,x,x]\nb: &b [*a,*a,*a,*a]\n<<: *b";
    // when
    let svg = checked("yaml", body);
    // then
    assert!(svg.contains("*a,*a"), "{svg}");
}

#[test]
fn should_keep_root_scalar_and_empty_container_policies_and_control_character_text() {
    // given
    for body in [
        "null",
        "true",
        "-1.25e2",
        "\"text\"",
        "{}",
        "[]",
        r#"{"\u0000":"\b\f\t\n\u0001"}"#,
    ] {
        // when
        let result = checked("json", body);
        let xml = roxmltree::Document::parse(&result).unwrap();
        // then
        assert!(xml.descendants().any(|n| {
            n.attribute("data-owner") == Some("d0")
                && n.attribute("data-kind")
                    .is_some_and(|k| k.starts_with("data-row-"))
        }));
    }
}

#[test]
fn should_cancel_new_families_during_real_layout_measurement() {
    use diagram_plantuml::{
        RenderControl, RenderError, TextMeasurement, TextMeasurer,
        scene::{Font, TextMetrics},
    };
    use std::sync::Arc;
    struct Canceller(RenderControl);
    impl TextMeasurer for Canceller {
        fn measure(&self, _: &Font, _: &str) -> Option<TextMetrics> {
            self.0.cancel();
            None
        }
    }
    // given
    for (family, body) in [
        ("mindmap", "* Root\n** Child"),
        ("wbs", "* Root\n** Child"),
        ("json", "{\"x\":[1]}"),
        ("yaml", "x:\n  - one"),
    ] {
        let mut config = options();
        config.text_measurement =
            TextMeasurement::Host(Arc::new(Canceller(config.control.clone())));
        // when
        let result = render(&format!("@start{family}\n{body}\n@end{family}"), &config);
        // then
        assert!(matches!(result, Err(RenderError::Cancelled(_))));
    }
}

#[test]
fn should_admit_exact_fresh_original_tree_and_data_fixtures() {
    // given
    for (family, source) in [
        (
            "mindmap",
            include_str!("../../../fixtures/plantuml/mindmap.puml"),
        ),
        ("wbs", include_str!("../../../fixtures/plantuml/wbs.puml")),
        ("json", include_str!("../../../fixtures/plantuml/json.puml")),
        ("yaml", include_str!("../../../fixtures/plantuml/yaml.puml")),
    ] {
        // when
        let result = render(source, &options()).unwrap();
        // then
        assert_eq!(result.family, family);
        assert_eq!(result.svg, render(source, &options()).unwrap().svg);
        usvg::Tree::from_str(&result.svg, &usvg::Options::default()).unwrap();
    }
}

#[test]
fn should_keep_quotes_and_marks_inside_yaml_flow_lists() {
    // given
    let body = r#"items: ["escaped\" *literal", "&quoted"]"#;
    // when
    let svg = checked("yaml", body);
    // then
    let xml = roxmltree::Document::parse(&svg).unwrap();
    let labels: Vec<_> = xml.descendants().filter_map(|n| n.text()).collect();
    assert!(labels.contains(&"escaped\" *literal"), "{labels:?}");
    assert!(labels.contains(&"&quoted"), "{labels:?}");
}

#[test]
fn should_mark_highlighted_rows_with_their_style() {
    // given
    let style = "<style>\nyamlDiagram {\n highlight {\n BackGroundColor lime\n }\n .hot {\n BackGroundColor tomato\n }\n}\n</style>";
    let body = "a: 1\nb:\n  - c: 2\n  - c: 3\n#highlight \"a\"\n#highlight b / 1 / c <<hot>>";
    // when
    let svg = checked("yaml", &format!("{style}\n{body}"));
    // then
    assert_eq!(
        svg.to_lowercase().matches("fill=\"#00ff00\"").count(),
        1,
        "{svg}"
    );
    assert_eq!(
        svg.to_lowercase().matches("fill=\"#ff6347\"").count(),
        1,
        "{svg}"
    );
}

#[test]
fn should_bound_the_depth_of_yaml() {
    // given
    let deep = |depth: usize| {
        let lines = (0..depth).map(|level| format!("{}k:", " ".repeat(level)));
        lines.collect::<Vec<_>>().join("\n")
    };
    // when
    let admitted = render(&format!("@startyaml\n{}\n@endyaml", deep(60)), &options());
    let rejected = render(&format!("@startyaml\n{}\n@endyaml", deep(200)), &options());
    let dashes = "- ".repeat(5_000);
    let listed = render(&format!("@startyaml\n{dashes}x\n@endyaml"), &options());
    // then
    assert!(admitted.is_ok());
    for result in [rejected, listed] {
        let error = result.unwrap_err().to_string();
        assert!(error.contains("nesting depth"), "{error}");
    }
}

#[test]
fn should_render_long_whitespace_quote_and_escape_flow_fields_with_bounded_work() {
    // given
    for size in [4_000, 8_000, 16_000] {
        let spaces = " ".repeat(size);
        for body in [
            format!("a: [{spaces}]"),
            format!("a: [{spaces}\" quoted \",{spaces}\\\"literal]"),
        ] {
            let source = format!("@startyaml\n{body}\n@endyaml");
            let mut config = options();
            config.limits.layout_work = 20 * source.len() + 1_024;
            // when
            let output = render(&source, &config).unwrap();
            // then
            assert_eq!(output.family, "yaml");
            usvg::Tree::from_str(&output.svg, &usvg::Options::default()).unwrap();
            assert!(output.layout_work_units <= config.limits.layout_work);
            let xml = roxmltree::Document::parse(&output.svg).unwrap();
            let labels: Vec<_> = xml
                .descendants()
                .filter(|n| n.has_tag_name("text"))
                .filter_map(|n| n.text())
                .collect();
            if body.contains("quoted") {
                assert!(labels.contains(&" quoted "));
                assert!(labels.contains(&"\"literal"));
            }
            eprintln!(
                "render flow source_bytes={} work={} limit={}",
                source.len(),
                output.layout_work_units,
                config.limits.layout_work
            );
        }
    }
}
