use diagram_plantuml::{RenderOptions, render};

fn options() -> RenderOptions {
    RenderOptions::default()
}
fn input(body: &str) -> String {
    format!("@startgantt\n{body}\n@endgantt")
}
fn svg(body: &str) -> String {
    let result = render(&input(body), &options()).unwrap();
    assert_eq!(result.family, "gantt");
    usvg::Tree::from_str(&result.svg, &usvg::Options::default()).unwrap();
    result.svg
}
const ALIASES: &str = "Project starts 2026-11-02\n[Draft brief] as [draft] lasts 2 days\n[Build package] as [build] lasts 3 days\n[build] starts at [draft]'s end\n[Review checkpoint] as [review] happens at [build]'s end\n[Publish checkpoint] happens 1 day after [build]'s end";

#[test]
fn should_resolve_aliases_in_source_order_with_distinct_displays() {
    // given
    let body = ALIASES;
    // when
    let output = svg(body);
    let xml = roxmltree::Document::parse(&output).unwrap();
    let tasks: Vec<_> = xml
        .descendants()
        .filter(|n| {
            matches!(
                n.attribute("data-kind"),
                Some("gantt-bar" | "gantt-milestone")
            )
        })
        .collect();
    // then
    assert_eq!(tasks.len(), 4);
    assert_eq!(
        tasks
            .iter()
            .map(|n| n.attribute("data-owner").unwrap())
            .collect::<Vec<_>>(),
        ["draft", "build", "review", "Publish checkpoint"]
    );
    for display in [
        "Draft brief",
        "Build package",
        "Review checkpoint",
        "Publish checkpoint",
    ] {
        assert!(output.contains(display));
    }
}

#[test]
fn should_use_exclusive_successor_and_last_occupied_milestone_dates() {
    // given
    let body = ALIASES;
    // when
    let output = svg(body);
    let xml = roxmltree::Document::parse(&output).unwrap();
    // then
    for (owner, date) in [
        ("draft", "2026-11-02/2026-11-04"),
        ("build", "2026-11-04/2026-11-07"),
        ("review", "2026-11-06"),
        ("Publish checkpoint", "2026-11-07"),
    ] {
        let task = xml
            .descendants()
            .find(|n| {
                n.attribute("data-owner") == Some(owner)
                    && matches!(
                        n.attribute("data-kind"),
                        Some("gantt-bar" | "gantt-milestone")
                    )
            })
            .unwrap();
        assert_eq!(task.attribute("data-name"), Some(date));
    }
    let edge = xml
        .descendants()
        .find(|n| n.attribute("data-kind") == Some("gantt-dependency"))
        .unwrap();
    assert_eq!(edge.attribute("data-owner"), Some("draft"));
    assert_eq!(edge.attribute("data-target"), Some("build"));
}

#[test]
fn should_cross_leap_days_and_keep_seven_days_open() {
    // given
    for (date, end) in [("2028-02-28", "2028-03-02"), ("2026-10-23", "2026-10-26")] {
        // when
        let output = svg(&format!(
            "Project starts {date}\n[A] requires 3 days\n[B] starts at [A]'s end"
        ));
        // then
        assert!(output.contains(&format!("{date}/{end}")));
        assert!(output.contains(&format!("{end}/")));
    }
}

#[test]
fn should_apply_start_end_and_before_after_offsets() {
    // given
    let body = "Project starts 2026-11-02\n[A] lasts 3 days\n[B] starts 1 day before [A]'s end\n[C] starts 2 days after [A]'s start\n[M] happens 1 day before [A]'s end\n[N] happens 1 day after [A]'s start";
    // when
    let output = svg(body);
    let xml = roxmltree::Document::parse(&output).unwrap();
    // then
    for (id, dates) in [
        ("B", "2026-11-04/2026-11-05"),
        ("C", "2026-11-04/2026-11-05"),
        ("M", "2026-11-03"),
        ("N", "2026-11-03"),
    ] {
        assert!(
            xml.descendants()
                .any(|n| n.attribute("data-owner") == Some(id)
                    && n.attribute("data-name") == Some(dates))
        );
    }
}

#[test]
fn should_apply_shared_styles_chrome_constants_and_literal_task_text() {
    // given
    let body = "!define DAYS 2\nskinparam defaultFontName Liberation Sans\nskinparam defaultFontSize 30\ntitle Schedule title\nfooter Schedule footer\nProject starts 2026-11-02\n[**Deploy** https://example.test/x /tmp/data] as [A] lasts DAYS days";
    // when
    let output = svg(body);
    // then
    for text in [
        "Schedule title",
        "Schedule footer",
        "Deploy",
        "https://example.test/x /tmp/data",
        "font-size=\"30\"",
        "Liberation Sans",
    ] {
        assert!(output.contains(text), "{text}");
    }
}

#[test]
fn should_obey_custom_gantt_limits_and_cancellation() {
    // given
    let body = input(ALIASES);
    let mut configs = Vec::new();
    let mut model = options();
    model.limits.model_items = 5;
    configs.push(model);
    let mut work = options();
    work.limits.layout_work = 100;
    configs.push(work);
    let mut bytes = options();
    bytes.limits.svg_bytes = 4096;
    configs.push(bytes);
    let cancelled = options();
    cancelled.control.cancel();
    configs.push(cancelled);
    let mut source = options();
    source.limits.source_bytes = 32;
    configs.push(source);
    let mut depth = options();
    depth.limits.nesting_depth = 0;
    configs.push(depth);
    // when
    let errors: Vec<_> = configs
        .iter()
        .map(|c| render(&body, c).unwrap_err().to_string())
        .collect();
    // then
    for (error, kind) in errors.iter().zip([
        "model items",
        "work units",
        "SVG bytes",
        "cancel",
        "32-byte",
        "nesting_depth",
    ]) {
        assert!(error.contains(kind), "{error}");
    }
}

#[test]
fn should_admit_exact_original_gantt_reference_fixtures() {
    // given
    for input in [
        include_str!("../../../fixtures/plantuml/ganttbase.puml"),
        include_str!("../../../fixtures/plantuml/ganttalias.puml"),
        include_str!("../../../fixtures/plantuml/ganttleap.puml"),
    ] {
        // when
        let output = render(input, &options()).unwrap();
        // then
        assert_eq!(output.family, "gantt");
        assert_eq!(output.svg, render(input, &options()).unwrap().svg);
        usvg::Tree::from_str(&output.svg, &usvg::Options::default()).unwrap();
    }
}

#[test]
fn should_bound_authored_identity_and_display_labels_before_measurement() {
    // given
    for name in ["x".repeat(65_537), "x".repeat(16_000)] {
        let mut config = options();
        if name.len() == 16_000 {
            config.limits.model_items = 5;
        }
        let body = format!("Project starts 2026-11-02\n[{name}] lasts 2 days");
        // when
        let result = render(&input(&body), &config);
        // then
        assert!(result.is_err());
    }
}

#[test]
fn should_cancel_gantt_at_the_first_real_host_measurement() {
    use diagram_plantuml::{
        TextMeasurement, TextMeasurer,
        scene::{Font, TextMetrics},
    };
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    struct Canceller {
        control: diagram_plantuml::RenderControl,
        calls: Arc<AtomicUsize>,
    }
    impl TextMeasurer for Canceller {
        fn measure(&self, _: &Font, _: &str) -> Option<TextMetrics> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            self.control.cancel();
            Some(TextMetrics {
                advance: 30.,
                ascent: 0.8 * 20.,
                descent: 0.2 * 20.,
            })
        }
    }
    // given
    let mut options = options();
    let calls = Arc::new(AtomicUsize::new(0));
    options.text_measurement = TextMeasurement::Host(Arc::new(Canceller {
        control: options.control.clone(),
        calls: calls.clone(),
    }));
    // when
    let result = render(&input(ALIASES), &options);
    // then
    assert!(result.unwrap_err().to_string().contains("cancel"));
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

/// The dates of the task named `owner`.
fn dates(svg: &str, owner: &str) -> String {
    let xml = roxmltree::Document::parse(svg).unwrap();
    let task = xml.descendants().find(|node| {
        let kind = node.attribute("data-kind");
        node.attribute("data-owner") == Some(owner)
            && matches!(kind, Some("gantt-bar" | "gantt-milestone"))
    });
    let task = task.unwrap_or_else(|| panic!("no task {owner}"));
    task.attribute("data-name").unwrap().to_owned()
}

#[test]
fn should_schedule_by_calendar_resources_and_references() {
    for (rules, expected) in [
        ("[X] lasts 1 week and 2 days", "2026-11-02/2026-11-11"),
        (
            "[X] starts 2026-11-04 and lasts 2 days",
            "2026-11-04/2026-11-06",
        ),
        (
            "[X] lasts 2 days and ends 5th of november 2026",
            "2026-11-04/2026-11-06",
        ),
        (
            "saturday are closed\nsunday are closed\n[X] lasts 6 days",
            "2026-11-02/2026-11-10",
        ),
        (
            "saturday are closed\nsunday are closed\n[X] lasts 1 week",
            "2026-11-02/2026-11-07",
        ),
        (
            "2026-11-03 to 2026-11-04 are closed\n[X] lasts 2 days",
            "2026-11-02/2026-11-06",
        ),
        ("[X] on {Ann:50%} lasts 2 days", "2026-11-02/2026-11-06"),
        (
            "{Ann} is off on 2026-11-03\n[X] on {Ann} lasts 2 days",
            "2026-11-02/2026-11-05",
        ),
        (
            "[X] lasts 3 days and pauses on 2026-11-03",
            "2026-11-02/2026-11-06",
        ),
        (
            "[A] lasts 2 days\nthen [X] lasts 1 day",
            "2026-11-04/2026-11-05",
        ),
        ("[A] lasts 2 days\n[A] -> [X]", "2026-11-04/2026-11-05"),
        (
            "[A] lasts 2 days\n[X] starts 1 week after [A]'s end",
            "2026-11-11/2026-11-12",
        ),
        (
            "saturday are closed\nsunday are closed\n[A] lasts 5 days\n[X] starts 2 working days after [A]'s end",
            "2026-11-10/2026-11-11",
        ),
        ("[A] lasts 4 days\n[X] happens at [A]'s end", "2026-11-05"),
        (
            "2026-11-05 to 2026-11-06 are named [Fair]\n[X] starts at [Fair]'s end",
            "2026-11-07/2026-11-08",
        ),
        (
            "[A] lasts 2 days\n[X] occurs from [A] to [A]",
            "2026-11-02/2026-11-04",
        ),
        ("[X] starts D+3", "2026-11-05/2026-11-06"),
    ] {
        // given
        let body = format!("Project starts 2026-11-02\n{rules}");
        // when
        let output = svg(&body);
        // then
        assert_eq!(dates(&output, "X"), expected, "{rules}");
    }
}

#[test]
fn should_leave_out_a_line_that_makes_no_sense_and_name_it() {
    for (row, reason) in [
        ("[A] lasts red days", "\"red\" is not expected there"),
        (
            "[A] starts at [missing]'s end",
            "no task is named \"missing\"",
        ),
        ("[A] is colored in nocolor", "unknown color \"nocolor\""),
        ("Project starts 2026-11-03", "before its tasks"),
        ("[A] displays on same row as [A]", "row of itself"),
        ("[A] starts 2026-02-30", "not expected"),
    ] {
        // given
        let body = format!("Project starts 2026-11-02\n[A] lasts 2 days\n{row}");
        // when
        let result = render(&input(&body), &options()).unwrap();
        // then
        let named = result
            .diagnostics
            .iter()
            .any(|message| message.contains("line 4") && message.contains(reason));
        assert!(named, "{row}: {:?}", result.diagnostics);
        assert_eq!(dates(&result.svg, "A"), "2026-11-02/2026-11-04");
    }
}

#[test]
fn should_draw_every_scale_of_the_calendar() {
    for (scale, label) in [
        ("daily", "November 2026"),
        ("weekly", ">45<"),
        ("monthly", "November"),
        ("quarterly", "Q4"),
        ("yearly", "2026"),
    ] {
        // given
        let body =
            format!("Project starts 2026-11-02\nprintscale {scale} zoom 2\n[A] lasts 90 days");
        // when
        let output = svg(&body);
        // then
        assert!(output.contains(label), "{scale}");
    }
}

#[test]
fn should_take_the_current_date_from_the_host() {
    // given
    let body = input("Project starts 2026-11-02\ntoday is colored in #ff0012\n[A] lasts 9 days");
    let dated = RenderOptions {
        now: Some(1_793_750_400),
        ..options()
    };
    // when
    let with_date = render(&body, &dated).unwrap();
    let without = render(&body, &options()).unwrap();
    // then
    assert!(with_date.svg.contains("#ff0012"));
    let explained = without
        .diagnostics
        .iter()
        .any(|text| text.contains("current date"));
    assert!(explained && !without.svg.contains("#ff0012"));
}

#[test]
fn should_hide_and_show_parts_and_speak_other_languages() {
    // given
    let body = "language de\nProject starts 2026-03-02\nhide footbox\nhide column end\nshow column task\n[A] lasts 2 days";
    // when
    let output = svg(body);
    // then
    assert!(output.contains("März 2026") || output.contains("Mär"));
    assert!(output.contains("Aufgabe") && !output.contains("Ende"));
    assert_eq!(output.matches(">Mo<").count(), 1);
}

#[test]
fn should_refuse_charts_without_bounds() {
    for body in [
        "Project starts 2026-01-01\n[A] starts 2099-01-01",
        "[A] lasts 9999999999999999 days",
    ] {
        // given
        let source = input(body);
        // when
        let result = render(&source, &options());
        // then
        assert!(result.is_err(), "{body}");
    }
}

#[test]
fn should_split_a_bar_by_completion_and_pauses() {
    // given
    let body = "Project starts 2026-11-02\n[A] lasts 4 days and is 50% completed and is colored in #12ab34/#101112 and pauses on 2026-11-04";
    // when
    let output = svg(body);
    // then
    let xml = roxmltree::Document::parse(&output).unwrap();
    let bar = xml
        .descendants()
        .find(|node| node.attribute("data-kind") == Some("gantt-bar"))
        .unwrap();
    let fills: Vec<_> = bar
        .descendants()
        .filter(|node| node.has_tag_name("rect"))
        .filter_map(|node| node.attribute("fill"))
        .collect();
    assert_eq!(fills, ["#12ab34", "#ffffff"]);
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
fn should_split_bars_at_closed_days_where_plantuml_does() {
    // given
    let body = "Project starts 2026-01-05\nsaturday are closed\nsunday are closed\n[Draft] lasts 4 days\n[Build it] lasts 3 days\n[Build it] starts at [Draft]'s end";
    // when
    let output = svg(body);
    // then
    let bars = places(
        &output,
        ("gantt-bar", "rect"),
        ["x", "y", "width", "height"],
    );
    for expected in [
        [125.04, 41., 60., 14.982],
        [189.04, 59.982, 15., 14.982],
        [235.04, 59.982, 30., 14.982],
    ] {
        assert!(bars.contains(&expected), "{expected:?} is not in {bars:?}");
    }
}
