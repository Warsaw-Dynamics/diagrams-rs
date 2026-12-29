use diagram_plantuml::{RenderOptions, render};

fn svg(body: &str) -> String {
    render(
        &format!("@startuml\n{body}\n@enduml"),
        &RenderOptions::default(),
    )
    .unwrap()
    .svg
}

#[test]
fn should_admit_sequence_participants_named_like_state_and_activity_commands() {
    // given
    for name in [
        "start",
        "stop",
        "state",
        "repeat",
        "fork",
        "partition",
        "class",
        "if",
        "while",
    ] {
        for declaration in [
            String::new(),
            format!("actor {name}\n"),
            format!("database {name}\n"),
        ] {
            let body = format!("{declaration}{name} -> Bob : hello");
            // when
            let result = render(
                &format!("@startuml\n{body}\n@enduml"),
                &RenderOptions::default(),
            )
            .unwrap_or_else(|error| panic!("{body}: {error}"));
            // then
            assert_eq!(result.family, "sequence", "{body}");
            assert!(result.svg.contains("hello"));
        }
    }
}

#[test]
fn should_attach_descriptions_to_punctuated_quoted_state_displays() {
    // given
    for display in ["well-known", "left < right", "a -> b"] {
        let body = format!("state \"{display}\" as S : description");
        // when
        let result = svg(&body);
        let xml = roxmltree::Document::parse(&result).unwrap();
        let labels: Vec<_> = xml
            .descendants()
            .filter(|n| n.has_tag_name("text"))
            .filter_map(|n| n.text())
            .collect();
        // then
        assert_eq!(labels, [display, "description"]);
    }
}

#[test]
fn should_keep_note_rows_without_their_common_indent_after_keyword_named_sequence_messages() {
    // given
    let body =
        "state -> Bob : hello\nnote over Bob\n  state value  \n\n  start ! literal\nend note";
    // when
    let result = svg(body);
    let xml = roxmltree::Document::parse(&result).unwrap();
    // then
    let labels: Vec<_> = xml
        .descendants()
        .filter(|n| n.has_tag_name("text"))
        .filter_map(|n| n.text().map(str::trim))
        .collect();
    assert!(labels.contains(&"state value"));
    assert!(labels.contains(&"start ! literal"));
}

#[test]
fn should_keep_implicit_state_family_for_pseudostate_targets() {
    // given
    let body = "A --> [*] : finished";
    // when
    let result = svg(body);
    // then
    assert!(result.contains("state-final"));
    assert!(result.contains("finished"));
}

#[test]
fn should_leave_out_state_arrows_split_between_operator_primitives() {
    // given
    for arrow in [
        "- >", "-- >", "- ->", "- - >", "< -", "<- -", "< --", "-\t>", "<\t-",
    ] {
        let source = format!("@startuml\nstate A\nA {arrow} B\n@enduml");
        // when
        let result = render(&source, &RenderOptions::default());
        // then
        let diagnostics = result.unwrap().diagnostics;
        assert!(
            diagnostics.iter().any(|text| text.contains("line 3")),
            "accepted split arrow {arrow:?}"
        );
    }
}

#[test]
fn should_render_contiguous_state_arrows() {
    // given
    for arrow in ["->", "-->", "<--"] {
        // when
        let result = svg(&format!("state A\nA {arrow} B : literal - x"));
        let xml = roxmltree::Document::parse(&result).unwrap();
        // then
        assert_eq!(
            xml.descendants()
                .filter(|node| node.attribute("data-kind") == Some("state-transition"))
                .count(),
            1,
            "{arrow}"
        );
        assert!(
            xml.descendants()
                .any(|node| node.text() == Some("literal - x")),
            "{arrow}"
        );
    }
}

#[test]
fn should_reuse_initial_and_final_per_scope() {
    // given
    let body = "state One {\n[*] --> A\n[*] --> B\nA --> [*]\nB --> [*]\n}\nstate Two {\n[*] --> C\nC --> [*]\n}\n[*] --> One\nOne --> [*]";
    // when
    let result = svg(body);
    let xml = roxmltree::Document::parse(&result).unwrap();
    // then
    assert_eq!(
        xml.descendants()
            .filter(|n| n.attribute("data-kind") == Some("state-initial"))
            .count(),
        3
    );
    assert_eq!(
        xml.descendants()
            .filter(|n| n.attribute("data-kind") == Some("state-final"))
            .count(),
        3
    );
    assert_eq!(
        xml.descendants()
            .filter(|n| n.attribute("data-kind") == Some("state-transition"))
            .count(),
        8
    );
}

#[test]
fn should_bind_reverse_pseudostates_by_semantic_role() {
    // given
    let body = "state A\nA <-- [*]\n[*] <-- A";
    // when
    let result = svg(body);
    let xml = roxmltree::Document::parse(&result).unwrap();
    let initial = xml
        .descendants()
        .find(|n| n.attribute("data-kind") == Some("state-initial"))
        .unwrap()
        .attribute("id")
        .unwrap();
    let final_id = xml
        .descendants()
        .find(|n| n.attribute("data-kind") == Some("state-final"))
        .unwrap()
        .attribute("id")
        .unwrap();
    let edges: Vec<_> = xml
        .descendants()
        .filter(|n| n.attribute("data-kind") == Some("state-transition"))
        .collect();
    // then
    assert_eq!(edges[0].attribute("data-target"), Some(initial));
    assert_eq!(edges[1].attribute("data-owner"), Some(final_id));
}

#[test]
fn should_attach_ordered_state_descriptions_and_resolve_forward_composites() {
    // given
    let body = "[*] --> Root\nstate \"Root title\" as Root {\nRoot : entry / open\nstate Child : first\nChild : exit / close\nChild --> [*] : done\n}\nRoot : exit / finish";
    // when
    let result = svg(body);
    let xml = roxmltree::Document::parse(&result).unwrap();
    let root = xml
        .descendants()
        .find(|n| n.attribute("data-name") == Some("Root"))
        .unwrap();
    let child = xml
        .descendants()
        .find(|n| n.attribute("data-name") == Some("Root.Child"))
        .unwrap();
    // then
    assert_eq!(root.attribute("data-kind"), Some("state-composite"));
    assert_eq!(child.attribute("data-owner"), root.attribute("id"));
    let labels: Vec<_> = root
        .descendants()
        .filter(|n| n.has_tag_name("text"))
        .filter_map(|n| n.text())
        .collect();
    assert_eq!(labels, ["Root title", "entry / open", "exit / finish"]);
}

#[test]
fn should_select_families_without_reading_payload_as_commands() {
    // given
    for (body, family) in [
        ("class A {\nstart\nloop\nstate B\n}", "class"),
        ("actor A\ndatabase D\nA -> D : [*] start", "sequence"),
        (
            "A -> B : hi\nnote over B\nstate C\nstart\nend note",
            "sequence",
        ),
        (":state A\n[*] --> B;\nstop", "activity"),
        ("class A\nnote \"hello\" as N\nN .. A", "class"),
    ] {
        // when
        let result = render(
            &format!("@startuml\n{body}\n@enduml"),
            &RenderOptions::default(),
        )
        .unwrap();
        // then
        assert_eq!(result.family, family, "{body}");
    }
}

#[test]
fn should_keep_state_description_order_and_hyphenated_literal_text() {
    // given
    let body = "S : first-line\nstate S : second-line\nS : third <value>";
    // when
    let result = svg(body);
    let xml = roxmltree::Document::parse(&result).unwrap();
    let labels: Vec<_> = xml
        .descendants()
        .filter(|n| n.has_tag_name("text"))
        .filter_map(|n| n.text())
        .collect();
    // then
    assert_eq!(labels, ["S", "first-line", "second-line", "third <value>"]);
}

#[test]
fn should_preserve_text_commands_inside_class_members() {
    // given
    let body = "class C {\n:member\nnote over B\nlast\n}";
    // when
    let result = svg(body);
    // then
    assert!(result.contains(":member") && result.contains("note over B"));
}

#[test]
fn should_admit_exact_original_state_and_activity_fixtures_deterministically() {
    // given
    for (source, family) in [
        (
            include_str!("../../../fixtures/plantuml/state.puml"),
            "state",
        ),
        (
            include_str!("../../../fixtures/plantuml/activity.puml"),
            "activity",
        ),
    ] {
        let options = RenderOptions::default();
        // when
        let rendered = render(source, &options).unwrap();
        let again = render(source, &options).unwrap();
        // then
        assert_eq!(rendered.family, family);
        assert_eq!(rendered.svg, again.svg);
        assert!(usvg::Tree::from_str(&rendered.svg, &usvg::Options::default()).is_ok());
        let xml = roxmltree::Document::parse(&rendered.svg).unwrap();
        if family == "state" {
            assert_eq!(
                xml.descendants()
                    .filter(|n| n.attribute("data-kind") == Some("state-initial"))
                    .count(),
                3
            );
            let sealed = xml
                .descendants()
                .find(|n| n.attribute("data-name") == Some("Fulfilment.Packed.Sealed"))
                .unwrap();
            let checked = xml
                .descendants()
                .find(|n| n.attribute("data-name") == Some("Fulfilment.Packed.Checked"))
                .unwrap();
            let inspect = xml
                .descendants()
                .find(|n| {
                    n.attribute("data-kind") == Some("state-transition")
                        && n.attribute("data-name") == Some("inspect")
                })
                .unwrap();
            assert_eq!(inspect.attribute("data-owner"), sealed.attribute("id"));
            assert_eq!(inspect.attribute("data-target"), checked.attribute("id"));
            assert_eq!(
                sealed.attribute("data-owner"),
                checked.attribute("data-owner")
            );
        } else {
            for text in ["Valid?", "yes", "Persist", "no", "Reject"] {
                assert!(
                    xml.descendants()
                        .any(|n| n.has_tag_name("text") && n.text() == Some(text)),
                    "missing {text}"
                );
            }
        }
    }
}

#[test]
fn should_enforce_tiny_state_and_activity_limits() {
    // given
    for source in [
        include_str!("../../../fixtures/plantuml/state.puml"),
        include_str!("../../../fixtures/plantuml/activity.puml"),
    ] {
        for limit in ["model", "depth", "work", "svg"] {
            let mut options = RenderOptions::default();
            match limit {
                "model" => options.limits.model_items = 1,
                "depth" => options.limits.nesting_depth = 1,
                "work" => options.limits.layout_work = 1,
                _ => options.limits.svg_bytes = 10,
            }
            let nested = if limit == "depth" && source.contains("start\n") {
                "@startuml\nif (a)\nif (b)\n:A;\nendif\nendif\n@enduml"
            } else {
                source
            };
            // when
            let result = render(nested, &options);
            // then
            assert!(result.is_err(), "ignored {limit}: {source}");
        }
    }
}

#[test]
fn should_preserve_action_opening_line_whitespace_and_comment_like_text() {
    // given
    let body = ":first /'literal'/  \n  next  \nlast;\nstop";
    // when
    let result = svg(body);
    let xml = roxmltree::Document::parse(&result).unwrap();
    let labels: Vec<_> = xml
        .descendants()
        .filter(|n| n.has_tag_name("text"))
        .map(|n| n.text().unwrap_or(""))
        .collect();
    // then
    assert_eq!(labels, ["first", "  next", "last"]);
}

#[test]
fn should_cancel_state_and_activity_inside_layout_measurement() {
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
    for source in [
        include_str!("../../../fixtures/plantuml/state.puml"),
        include_str!("../../../fixtures/plantuml/activity.puml"),
    ] {
        let mut options = RenderOptions::default();
        options.text_measurement =
            TextMeasurement::Host(Arc::new(Canceller(options.control.clone())));
        // when
        let result = render(source, &options);
        // then
        assert!(matches!(result, Err(RenderError::Cancelled(_))));
    }
}

#[test]
fn should_retain_interior_semicolons_and_raw_multiline_action_and_note_rows() {
    // given
    for (body, expected) in [
        (
            ":first; second\n\n  indented\n' literal\nlast;\nstop",
            vec!["first; second", "", "  indented", "last"],
        ),
        (
            "A -> B : hi\nnote over B\nfirst\n\n  indented\n' literal\nend note",
            vec!["first", "", "  indented"],
        ),
    ] {
        // when
        let result = svg(body);
        let xml = roxmltree::Document::parse(&result).unwrap();
        let group = xml
            .descendants()
            .find(|n| matches!(n.attribute("data-kind"), Some("activity-action" | "note")))
            .unwrap();
        let labels: Vec<_> = group
            .descendants()
            .filter(|n| n.has_tag_name("text"))
            .map(|n| n.text().unwrap_or(""))
            .collect();
        // then
        assert_eq!(labels, expected);
    }
}
