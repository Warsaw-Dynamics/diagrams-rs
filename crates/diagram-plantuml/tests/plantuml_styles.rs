use diagram_plantuml::{
    RenderOptions, TextMeasurement, TextMeasurer, render,
    scene::{Font, TextMetrics},
};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq)]
struct Query {
    text: String,
    family: String,
    size: f64,
    weight: String,
    slant: String,
}
struct Recorder(Arc<Mutex<Vec<Query>>>);
impl TextMeasurer for Recorder {
    fn measure(&self, font: &Font, text: &str) -> Option<TextMetrics> {
        self.0.lock().unwrap().push(Query {
            text: text.into(),
            family: font.families.join(", "),
            size: font.size,
            weight: font.weight.to_string(),
            slant: if font.italic { "italic" } else { "normal" }.to_owned(),
        });
        Some(TextMetrics {
            advance: text.chars().count() as f64 * font.size,
            ascent: 0.8 * font.size * 1.2,
            descent: 0.2 * font.size * 1.2,
        })
    }
}
fn options() -> RenderOptions {
    RenderOptions::default()
}
fn recorded() -> (RenderOptions, Arc<Mutex<Vec<Query>>>) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut options = options();
    options.text_measurement = TextMeasurement::Host(Arc::new(Recorder(calls.clone())));
    (options, calls)
}
fn source(body: &str) -> String {
    format!("@startuml\n{body}\n@enduml")
}

#[test]
fn should_keep_repeated_stylesheets_linear_with_and_without_unrelated_definitions() {
    // given
    let sheet = "<style>\nroot {\nFontSize 20\n}\n</style>\n";
    for definitions in [0, 200] {
        let prefix = (0..definitions)
            .map(|index| format!("!define UNUSED_{index} literal\n"))
            .collect::<String>();
        let small = source(&format!("{prefix}{}A -> B : x", sheet.repeat(100)));
        let large = source(&format!("{prefix}{}A -> B : x", sheet.repeat(500)));
        // when
        let small = render(&small, &options()).unwrap();
        let output = render(&large, &options()).unwrap();
        // then
        println!(
            "repeated-sheet definitions={definitions} small-work={} large-work={} source-bytes={}",
            small.layout_work_units,
            output.layout_work_units,
            large.len()
        );
        assert!(output.svg.contains("font-size=\"20\""));
        assert!(
            output.layout_work_units <= small.layout_work_units * 6,
            "definitions {definitions}: work {} vs {}",
            output.layout_work_units,
            small.layout_work_units
        );
        assert!(
            output.layout_work_units < large.len() * 100,
            "definitions {definitions}: work {} for {} source bytes",
            output.layout_work_units,
            large.len()
        );
    }
}

#[test]
fn should_use_measured_frame_kind_and_multiline_caption_extents() {
    // given
    for size in [18, 96] {
        let (config, calls) = recorded();
        let input = source(&format!(
            "skinparam defaultFontSize {size}\nparticipant A\ngroup **Caption**\\n//Second//\ncritical X\nA -> A : inside\nend\nend"
        ));
        // when
        let output = render(&input, &config).unwrap();
        let xml = roxmltree::Document::parse(&output.svg).unwrap();
        // then
        assert!(
            calls
                .lock()
                .unwrap()
                .iter()
                .any(|q| q.text == "critical" && q.size == size as f64)
        );
        for frame in xml
            .descendants()
            .filter(|n| n.attribute("data-kind") == Some("frame"))
        {
            let rect = frame.children().find(|n| n.has_tag_name("rect")).unwrap();
            let number =
                |n: roxmltree::Node<'_, '_>, key| n.attribute(key).unwrap().parse::<f64>().unwrap();
            let mut rows = frame
                .children()
                .filter(|n| n.has_tag_name("text"))
                .map(|n| {
                    let y = number(n, "y");
                    let height = size as f64 * 1.2;
                    let top = y - height * 0.8;
                    let x = number(n, "x");
                    let width = n.text().unwrap().chars().count() as f64 * size as f64;
                    assert!(
                        top > number(rect, "y")
                            && top + height < number(rect, "y") + number(rect, "height")
                    );
                    assert!(
                        x > number(rect, "x")
                            && x + width < number(rect, "x") + number(rect, "width")
                    );
                    (top, top + height)
                })
                .collect::<Vec<_>>();
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            // The caption stands beside the kind, a point lower.
            rows.dedup_by(|next, row| next.0 - row.0 <= 1.);
            for pair in rows.windows(2) {
                assert!(
                    pair[0].1 <= pair[1].0 + 0.001,
                    "{size}px measured header rows overlap: {pair:?}"
                );
            }
        }
    }
}

#[test]
fn should_measure_and_paint_identical_nested_runs_with_composable_base_styles() {
    // given
    let (options, calls) = recorded();
    let input = source(
        "skinparam defaultFontName Liberation Sans\nskinparam defaultFontSize 22\nskinparam defaultFontColor #123456\nobject \"**Same //Both//**\" as A {\n{static} **Same**\n}",
    );
    // when
    let result = render(&input, &options).unwrap();
    let xml = roxmltree::Document::parse(&result.svg).unwrap();
    let calls = calls.lock().unwrap();
    // then
    for node in xml.descendants().filter(|n| n.has_tag_name("text")) {
        let query = Query {
            text: node.text().unwrap_or("").into(),
            family: node.attribute("font-family").unwrap().into(),
            size: node.attribute("font-size").unwrap().parse().unwrap(),
            weight: node.attribute("font-weight").unwrap().into(),
            slant: node.attribute("font-style").unwrap().into(),
        };
        assert!(
            calls.contains(&query),
            "paint has no matching measurement: {query:?}"
        );
        assert_eq!(node.attribute("fill"), Some("#123456"));
    }
    assert!(
        calls
            .iter()
            .any(|q| q.text == "Both" && q.size == 22. && q.weight == "700" && q.slant == "italic")
    );
}

#[test]
fn should_reserve_chrome_and_keep_default_element_size_separate() {
    // given
    let (options, _) = recorded();
    let input = source(
        "skinparam defaultFontSize 22\nleft header Wide wide wide wide wide wide wide wide\ntitle Top\\nSecond\nlegend Below\nright footer Foot\nA -> B : message",
    );
    // when
    let result = render(&input, &options).unwrap();
    let xml = roxmltree::Document::parse(&result.svg).unwrap();
    // then
    let text = |s| {
        xml.descendants()
            .find(|n| n.has_tag_name("text") && n.text() == Some(s))
            .unwrap()
    };
    assert_eq!(text("Top").attribute("font-size"), Some("14"));
    assert_eq!(text("Below").attribute("font-size"), Some("14"));
    assert_eq!(text("message").attribute("font-size"), Some("22"));
    let y = |s| text(s).attribute("y").unwrap().parse::<f64>().unwrap();
    assert!(
        y("Top") < y("Second")
            && y("Second") < y("message")
            && y("message") < y("Below")
            && y("Below") < y("Foot")
    );
    assert!(
        xml.root_element()
            .attribute("width")
            .unwrap()
            .parse::<f64>()
            .unwrap()
            >= 390.
    );
}

#[test]
fn should_follow_last_authored_matching_style_property_and_keep_color_cache_separate() {
    // given
    let input = source(
        "<style>\ndocument {\ntitle {\nFontColor #ff0000\n}\n}\nroot {\nFontColor #0000ff\n}\nelement {\nFontColor #00ff00\n}\n</style>\ntitle Same\nA -> B : Same",
    );
    // when
    let result = render(&input, &options()).unwrap();
    let xml = roxmltree::Document::parse(&result.svg).unwrap();
    // then
    let colors: Vec<_> = xml
        .descendants()
        .filter(|n| n.has_tag_name("text") && n.text() == Some("Same"))
        .map(|n| n.attribute("fill").unwrap())
        .collect();
    assert!(colors.contains(&"#0000ff") && colors.contains(&"#00ff00"));
}

#[test]
fn should_decode_breaks_once_in_quoted_unquoted_and_chrome_labels() {
    // given
    let input = source(
        r#"title "a\\n b\n c"
participant "a\\n b\n c" as A
A -> B : a\\n b\n c"#,
    );
    // when
    let result = render(&input, &options()).unwrap();
    let xml = roxmltree::Document::parse(&result.svg).unwrap();
    // then
    assert!(
        xml.descendants()
            .filter(|n| n.has_tag_name("text") && n.text() == Some("a\\n b"))
            .count()
            >= 3
    );
    assert!(
        xml.descendants()
            .filter(|n| n.has_tag_name("text") && n.text() == Some(" c"))
            .count()
            >= 3
    );
}

#[test]
fn should_preserve_escaped_markup_urls_angles_pua_and_lone_markers() {
    // given
    let input = source(
        "A -> B : ~**literal~** <angle> https://one/a https://two/b \u{e02a} left -- right ** // __ ~<b> ",
    );
    // when
    let result = render(&input, &options()).unwrap();
    let xml = roxmltree::Document::parse(&result.svg).unwrap();
    // then
    assert!(xml.descendants().any(|n| n.has_tag_name("text") && n.text().is_some_and(|s| s.contains("**literal** <angle> https://one/a https://two/b \u{e02a} left -- right ** // __ <b>"))));
}

#[test]
fn should_accept_crossed_unclosed_and_linked_markup() {
    // given
    for label in [
        "**a //b** c//",
        "<b>x",
        "<B>x</i>",
        "**<img:x>**",
        "~~wave~~",
        "[[link]]",
        "<color:#ff0000>x</color>",
    ] {
        // when
        let result = render(&source(&format!("A -> B : {label}")), &options());
        // then
        assert!(result.is_ok(), "rejected {label}");
    }
}

#[test]
fn should_keep_region_keyword_boundaries_before_raw_label_ownership() {
    // given
    for command in [
        "title{Caption}",
        "title;Caption",
        "legend{Caption}",
        "header;Caption",
        "footer{Caption}",
    ] {
        // when
        let result = render(&source(&format!("{command}\nA -> B : x")), &options());
        // then
        assert!(result.is_err(), "accepted non-keyword region {command}");
    }
}

#[test]
fn should_read_regions_in_any_case_on_one_or_more_lines() {
    // given
    for command in [
        "TiTlE: Caption",
        "LEGEND : Caption",
        "LeFt HeAdEr: Caption",
        "CENTER footer Caption",
        "right HEADER : Caption",
    ] {
        // when
        let output = render(&source(&format!("{command}\nA -> B : x")), &options()).unwrap();
        // then
        assert!(output.svg.contains(">Caption</text>"), "{command}");
    }
    for role in ["title", "legend", "header", "footer"] {
        // when
        let result = render(
            &source(&format!("{role}\nCaption\nend {role}\nA -> B : x")),
            &options(),
        )
        .unwrap();
        // then
        assert!(result.svg.contains(">Caption</text>"), "{role}");
    }
}

#[test]
fn should_keep_finite_font_axes_and_case_insensitive_multiline_rules() {
    // given
    for size in [6, 14, 96] {
        let (config, calls) = recorded();
        let input = source(&format!(
            "<StYlE>\nROOT {{\nFontName \"Liberation Sans\";\nFontColor #12AbEf;\n}}\nElEmEnT {{\nFontSize {size};\nFontStyle ItAlIc;\n}}\ndocument {{\nBackgroundColor #fEdCbA;\ntitle {{\nFontStyle normal;\n}}\n}}\n</STYLE>\ntitle Top\nA -> B : Exact"
        ));
        // when
        let output = render(&input, &config).unwrap();
        // then
        assert!(output.svg.contains("#fedcba"));
        assert!(output.svg.contains("#12abef"));
        assert!(
            calls
                .lock()
                .unwrap()
                .iter()
                .any(|query| query.text == "Exact"
                    && query.size == f64::from(size)
                    && query.slant == "italic"
                    && query.family == "Liberation Sans, sans-serif")
        );
    }
    for value in ["-6", "x", "100000000"] {
        // when
        let result = render(
            &source(&format!("skinparam defaultFontSize {value}\nA -> B : x")),
            &options(),
        )
        .unwrap();
        // then
        assert!(
            result.diagnostics.iter().any(|text| text.contains(value)),
            "{:?}",
            result.diagnostics
        );
    }
}

#[test]
fn should_apply_each_region_skinparam_axis_to_its_owned_region() {
    // given
    for role in ["title", "legend", "header", "footer"] {
        for (style, weight, slant) in [
            ("plain", "400", "normal"),
            ("normal", "400", "normal"),
            ("bold", "700", "normal"),
            ("italic", "400", "italic"),
        ] {
            let input = source(&format!(
                "skinparam {role}FontName \"Liberation Sans\"\nskinparam {role}FontSize 31\nskinparam {role}FontColor #aBcD09\nskinparam {role}FontStyle {style}\n{role} Caption\nA -> B : Body"
            ));
            // when
            let output = render(&input, &options()).unwrap();
            let xml = roxmltree::Document::parse(&output.svg).unwrap();
            let region = xml
                .descendants()
                .find(|node| node.has_tag_name("text") && node.text() == Some("Caption"))
                .unwrap();
            // then
            assert_eq!(
                region.attribute("font-family"),
                Some("Liberation Sans, sans-serif")
            );
            assert_eq!(region.attribute("font-size"), Some("31"));
            assert_eq!(region.attribute("fill"), Some("#abcd09"));
            assert_eq!(region.attribute("font-weight"), Some(weight));
            assert_eq!(region.attribute("font-style"), Some(slant));
        }
    }
}

#[test]
fn should_style_data_preamble_without_interpreting_literal_payload() {
    // given
    for (wrapper, payload) in [
        ("json", r#"{"title":"literal"}"#),
        ("yaml", "title: literal\nblock: |\n  title body\n  <style>"),
    ] {
        let input = format!(
            "@start{wrapper}\ntitle Data\n<style>\nelement {{\nFontSize 24\nFontColor #123456\n}}\n</style>\n{payload}\n@end{wrapper}"
        );
        // when
        let result = render(&input, &options()).unwrap();
        let xml = roxmltree::Document::parse(&result.svg).unwrap();
        // then
        assert!(xml.descendants().any(|n| n.has_tag_name("text")
            && n.text() == Some("literal")
            && n.attribute("font-size") == Some("24")
            && n.attribute("fill") == Some("#123456")));
    }
}

#[test]
fn should_draw_block_markup_in_messages() {
    // given
    for label in ["* item", "# item", "= heading", "| a | b |", "----"] {
        // when
        let result = render(&source(&format!("A -> B : {label}")), &options());
        // then
        assert!(result.is_ok(), "rejected block markup {label:?}");
    }
}

#[test]
fn should_keep_chrome_contained_and_separate_from_every_family_body() {
    // given
    for (wrapper, body) in [
        (
            "uml",
            "participant A\nA -> B : **request**\nnote over B : //note//",
        ),
        (
            "uml",
            "package \"**Outer**\" as P {\npackage \"Inner\" as Q {\nclass \"__Type__\" as A {\n{abstract} **member**\n}\n}\nclass B\nA --> \"//many//\" B : --relation--\n}",
        ),
        (
            "uml",
            "state S {\nstate \"**Child**\" as C\n[*] --> C : //start//\n}",
        ),
        (
            "uml",
            "start\npartition \"**Group**\" {\n:__action__;\n}\nstop",
        ),
        ("mindmap", "* **Root**\n** //Child//"),
        ("wbs", "* **Root**\n** //Child//"),
    ] {
        let (options, _) = recorded();
        let preamble = "skinparam defaultFontSize 24\nleft header A very wide header with many words\ntitle **Top**\\n//Second//\nlegend __Bottom__\nright footer --Foot--";
        let input = format!("@start{wrapper}\n{preamble}\n{body}\n@end{wrapper}");
        // when
        let result = render(&input, &options).unwrap();
        let xml = roxmltree::Document::parse(&result.svg).unwrap();
        let bounds: Vec<f64> = xml
            .root_element()
            .attribute("viewBox")
            .unwrap()
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        // then
        for node in xml.descendants().filter(|n| n.has_tag_name("text")) {
            let x: f64 = node.attribute("x").unwrap().parse().unwrap();
            let y: f64 = node.attribute("y").unwrap().parse().unwrap();
            let size: f64 = node.attribute("font-size").unwrap().parse().unwrap();
            let width = node.text().unwrap_or("").chars().count() as f64 * size;
            assert!(
                x >= bounds[0] && x + width <= bounds[0] + bounds[2] + 0.001,
                "horizontal containment {wrapper}: {node:?}"
            );
            assert!(
                y - 0.96 * size >= bounds[1] - 0.001 && y + size / 4.5 <= bounds[1] + bounds[3],
                "vertical containment {wrapper}"
            );
        }
        let title_bottom = xml
            .descendants()
            .filter(|n| {
                n.has_tag_name("text")
                    && n.parent().unwrap().attribute("id") == Some("document-title")
            })
            .map(|n| n.attribute("y").unwrap().parse::<f64>().unwrap() + 14. / 4.5)
            .fold(0., f64::max);
        let body_top = xml
            .descendants()
            .filter(|n| {
                n.has_tag_name("text")
                    && !n
                        .parent()
                        .unwrap()
                        .attribute("id")
                        .unwrap_or("")
                        .starts_with("document-")
            })
            .map(|n| n.attribute("y").unwrap().parse::<f64>().unwrap() - 24. * 1.2)
            .fold(f64::INFINITY, f64::min);
        assert!(title_bottom < body_top, "chrome overlaps {wrapper} body");
        usvg::Tree::from_str(&result.svg, &usvg::Options::default()).unwrap();
    }
}

#[test]
fn should_replace_chrome_regions_and_their_alignment() {
    // given
    let input =
        source("left header Old\nright header New\ntitle OldTitle\ntitle Final\nA -> B : message");
    // when
    let result = render(&input, &options()).unwrap();
    let xml = roxmltree::Document::parse(&result.svg).unwrap();
    // then
    assert!(!result.svg.contains("Old"));
    let header = xml
        .descendants()
        .find(|n| n.has_tag_name("text") && n.text() == Some("New"))
        .unwrap();
    assert!(header.attribute("x").unwrap().parse::<f64>().unwrap() > 24.);
    assert_eq!(
        xml.descendants()
            .filter(|n| n.attribute("id") == Some("document-header"))
            .count(),
        1
    );
}

#[test]
fn should_enforce_run_depth_and_all_public_limits_for_styled_input() {
    // given
    let input = source("title Top\nA -> B : **a //b __c --d--__//**");
    for limit in [0, 1, 3, 4, 5] {
        let mut config = options();
        match limit {
            0 => config.limits.source_bytes = 8,
            1 => config.limits.model_items = 5,
            3 => config.limits.layout_work = 100,
            4 => config.limits.svg_bytes = 400,
            _ => config.control.cancel(),
        }
        // when
        let result = render(&input, &config);
        // then
        assert!(result.is_err(), "ignored style limit {limit}");
    }
}

#[test]
fn should_keep_keyed_data_style_words_literal_and_leave_out_unsupported_data_preamble() {
    // given
    for key in ["skinparam", "title", "header", "left header heading"] {
        let input = format!("@startyaml\n{key}: literal\n@endyaml");
        // when
        let result = render(&input, &options()).unwrap();
        // then
        assert!(result.svg.contains(&format!(">{key}</text>")));
        assert!(!result.svg.contains("document-title"));
    }
    for command in [
        "legend Extra",
        "left footer Extra",
        "center header Extra",
        "right header Extra",
    ] {
        // when
        let result = render(
            &format!("@startyaml\n{command}\nx: value\n@endyaml"),
            &options(),
        );
        // then
        let diagnostics = result.unwrap().diagnostics;
        assert!(diagnostics[0].contains(command), "{diagnostics:?}");
    }
}

#[test]
fn should_cancel_between_styled_run_host_calls() {
    struct Canceller(diagram_plantuml::RenderControl, Arc<Mutex<Vec<String>>>);
    impl TextMeasurer for Canceller {
        fn measure(&self, _: &Font, text: &str) -> Option<TextMetrics> {
            self.1.lock().unwrap().push(text.into());
            if text == "stop" {
                self.0.cancel();
            }
            None
        }
    }
    // given
    let mut config = options();
    let calls = Arc::new(Mutex::new(Vec::new()));
    config.text_measurement =
        TextMeasurement::Host(Arc::new(Canceller(config.control.clone(), calls.clone())));
    // when
    let result = render(&source("A -> B : before **stop**//later//"), &config);
    // then
    assert!(matches!(
        result,
        Err(diagram_plantuml::RenderError::Cancelled(_))
    ));
    let calls = calls.lock().unwrap();
    assert!(calls.iter().any(|text| text == "stop"));
    assert!(!calls.iter().any(|text| text == "later"));
}

#[test]
fn should_make_the_page_of_a_graph_as_large_as_plantuml_does() {
    // given
    let source = "@startuml\nskinparam defaultFontSize 24\nleft header A very wide header with many words\ntitle **Top**\\n//Second//\nlegend __Bottom__\nright footer --Foot--\nstate A\nA --> B\n@enduml";
    let options = RenderOptions::default();
    // when
    let result = render(source, &options).unwrap();
    let xml = roxmltree::Document::parse(&result.svg).unwrap();
    // then
    assert_eq!(xml.root_element().attribute("viewBox"), Some("0 0 179 328"));
}
