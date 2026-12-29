use diagram_plantuml::{RenderOptions, RenderedDiagram, render};

fn draw(body: &str) -> RenderedDiagram {
    let options = RenderOptions::default();
    let source = format!("@startuml\n{body}\n@enduml\n");
    render(&source, &options).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn left_out(drawing: &RenderedDiagram) -> Vec<&str> {
    let notes = drawing.diagnostics.iter().map(String::as_str);
    notes.filter(|note| note.contains(" line ")).collect()
}

#[derive(Debug)]
struct Part {
    kind: String,
    name: String,
    owner: String,
    texts: Vec<(String, f64, f64)>,
    /// The points of its lines and polygons.
    points: Vec<(f64, f64)>,
}

fn list_parts(drawing: &RenderedDiagram) -> Vec<Part> {
    let xml = roxmltree::Document::parse(&drawing.svg).unwrap();
    let parts = xml
        .descendants()
        .filter(|node| node.has_attribute("data-kind"));
    let number = |node: roxmltree::Node<'_, '_>, name: &str| -> f64 {
        node.attribute(name)
            .and_then(|value| value.parse().ok())
            .unwrap_or(f64::NAN)
    };
    let read = |part: roxmltree::Node<'_, '_>| {
        let get = |name: &str| part.attribute(name).unwrap_or_default().to_owned();
        let texts = part.descendants().filter(|node| node.has_tag_name("text"));
        let texts = texts.map(|node| {
            let text: String = node
                .descendants()
                .filter(|node| node.is_text())
                .filter_map(|node| node.text())
                .collect();
            (text, number(node, "x"), number(node, "y"))
        });
        let paths = part
            .descendants()
            .filter_map(|node| node.attribute("d").or(node.attribute("points")));
        Part {
            kind: get("data-kind"),
            name: get("data-name"),
            owner: get("data-owner"),
            texts: texts.collect(),
            points: paths.flat_map(read_points).collect(),
        }
    };
    parts.map(read).collect()
}

fn read_points(path: &str) -> Vec<(f64, f64)> {
    let numbers: Vec<f64> = path
        .split(|ch: char| !(ch.is_ascii_digit() || ch == '.' || ch == '-'))
        .filter_map(|number| number.parse().ok())
        .collect();
    numbers
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| (pair[0], pair[1]))
        .collect()
}

fn names_of(parts: &[Part], kind: &str) -> Vec<String> {
    let parts = parts.iter().filter(|part| part.kind == kind);
    parts.map(|part| part.name.clone()).collect()
}

fn texts_of(parts: &[Part], kind: &str) -> Vec<String> {
    let parts = parts.iter().filter(|part| part.kind == kind);
    let texts = parts.flat_map(|part| part.texts.iter().map(|(text, ..)| text.clone()));
    texts.collect()
}

fn find<'p>(parts: &'p [Part], kind: &str, name: &str) -> &'p Part {
    let part = parts
        .iter()
        .find(|part| part.kind == kind && part.name == name);
    part.unwrap_or_else(|| panic!("no {kind} {name} in {parts:?}"))
}

#[test]
fn should_draw_every_kind_of_player() {
    // given
    let body = "clock \"Clock\" as C with period 50 pulse 15 offset 10\n\
        binary \"Enable\" as E\nrobust \"Browser\" as B\nconcise \"User\" as U\n\
        rectangle \"Box\" as R\nanalog \"Volt\" between -4.5 and 6.5 as V\n\
        @0\nE is low\nB is Idle\nU is Idle\nR is One\nV is 1.5\n\
        @100\nE is high\nB is Busy\nU is Busy\nR is Two\nV is 6\n";
    // when
    let drawing = draw(body);
    // then
    assert_eq!(drawing.family, "timing");
    assert_eq!(left_out(&drawing), Vec::<&str>::new());
    let parts = list_parts(&drawing);
    let players = names_of(&parts, "timing-player");
    assert_eq!(
        players,
        ["Clock", "Enable", "Browser", "User", "Box", "Volt"]
    );
    assert_eq!(texts_of(&parts, "timing-levels"), ["Idle", "Busy"]);
    assert_eq!(texts_of(&parts, "timing-tick"), ["0", "50", "100"]);
    let volt = parts
        .iter()
        .find(|part| part.kind == "timing-wave" && part.name == "Volt");
    let bounds: Vec<_> = volt
        .unwrap()
        .texts
        .iter()
        .map(|(text, ..)| text.as_str())
        .collect();
    assert_eq!(bounds, ["-4.5", "6.5"]);
}

#[test]
fn should_follow_all_ways_to_name_a_time() {
    // given
    let body = "clock clk with period 50\nconcise U\nconcise W\n\
        @0 as :start\nU is a\n@+100\nU is b\n@:start+150\nU is c\n@clk*4\nU is d\n\
        @W\n0 is x\n+30 is y\n+30 is z\n";
    // when
    let parts = list_parts(&draw(body));
    // then
    assert_eq!(
        names_of(&parts, "timing-change"),
        ["0:a", "100:b", "150:c", "200:d", "0:x", "30:y", "60:z"]
    );
}

#[test]
fn should_write_dates_and_clock_times_on_the_axis() {
    for (body, expected) in [
        (
            "@2019/07/02\nU is a\n@2019/07/05\nU is b",
            ["07/02", "07/05"],
        ),
        ("@1:15:00\nU is a\n@1:16:30\nU is b", ["1:15:00", "1:16:30"]),
        (
            "use date format \"YY-MM\"\n@2019/07/02\nU is a\n@2020/08/02\nU is b",
            ["19-07", "20-08"],
        ),
    ] {
        // when
        let parts = list_parts(&draw(&format!("concise U\n{body}")));
        // then
        assert_eq!(texts_of(&parts, "timing-tick"), expected, "{body}");
    }
}

#[test]
fn should_connect_players_and_measure_between_times() {
    // given
    let body = "robust B\nconcise U\n@0\nU is a\nB is a\n@100\nU -> B : go\nU is b\nB is b\n\
        @U\n@0 <-> @+50 : {50 ms}\nhighlight 20 to 60 #Gold : Here\n";
    // when
    let parts = list_parts(&draw(body));
    // then
    let message = find(&parts, "timing-message", "100:100");
    assert_eq!(
        (message.owner.as_str(), message.texts[0].0.as_str()),
        ("U", "go")
    );
    let constraint = find(&parts, "timing-constraint", "0:50");
    assert_eq!(
        (constraint.owner.as_str(), constraint.texts[0].0.as_str()),
        ("U", "{50 ms}")
    );
    assert_eq!(texts_of(&parts, "timing-highlight-edge"), ["Here"]);
}

#[test]
fn should_put_the_levels_of_a_robust_player_in_the_given_order() {
    // given
    let body = "robust B\nB has high,middle,low\n@0\nB is low\n@10\nB is high\n";
    // when
    let parts = list_parts(&draw(body));
    // then
    let levels = parts
        .iter()
        .find(|part| part.kind == "timing-levels")
        .unwrap();
    let mut levels = levels.texts.clone();
    levels.sort_by(|a, b| a.2.total_cmp(&b.2));
    let levels: Vec<_> = levels.iter().map(|(text, ..)| text.as_str()).collect();
    assert_eq!(levels, ["high", "middle", "low"]);
}

#[test]
fn should_scale_or_hide_the_axis() {
    // given
    let body = "concise U\n@0\nU is a\n@100\nU is b\n";
    let place = |parts: &[Part]| {
        let [first, second] = ["0:a", "100:b"].map(|name| {
            let points = &find(parts, "timing-change", name).points;
            points.iter().map(|(x, _)| *x).fold(f64::INFINITY, f64::min)
        });
        second - first
    };
    // when
    let plain = list_parts(&draw(body));
    let scaled = list_parts(&draw(&format!("scale 25 as 50 pixels\n{body}")));
    let hidden = list_parts(&draw(&format!("hide time-axis\n{body}")));
    // then
    assert!((place(&plain) - 50.).abs() < 1., "{}", place(&plain));
    assert!((place(&scaled) - 200.).abs() < 1., "{}", place(&scaled));
    assert_eq!(texts_of(&hidden, "timing-tick"), Vec::<String>::new());
}

#[test]
fn should_hold_notes_and_comments_with_their_player() {
    // given
    let body = "concise U\n@0\nU is a : why\nnote top of U : above\n\
        note bottom of U\nfirst\nsecond\nend note\n@10\nU is {-}\n@20\nU is {hidden}\n";
    // when
    let drawing = draw(body);
    // then
    assert_eq!(left_out(&drawing), Vec::<&str>::new());
    let parts = list_parts(&drawing);
    assert_eq!(
        texts_of(&parts, "timing-note"),
        ["above", "first", "second"]
    );
    assert_eq!(texts_of(&parts, "timing-change"), ["a", "why"]);
}

#[test]
fn should_leave_out_a_line_it_cannot_read() {
    // given
    let body = "concise U\n@0\nU is a\nX is b\n@10\nU is c\nthis makes no sense\n";
    // when
    let drawing = draw(body);
    // then
    assert_eq!(
        names_of(&list_parts(&drawing), "timing-change"),
        ["0:a", "10:c"]
    );
    let [unknown, nonsense] = left_out(&drawing)[..] else {
        panic!("{:?}", drawing.diagnostics);
    };
    assert!(
        unknown.contains("line 5") && unknown.contains("\"X\""),
        "{unknown}"
    );
    assert!(nonsense.contains("line 8"), "{nonsense}");
}

#[test]
fn should_stay_small_whatever_the_times() {
    // given
    let body = "clock C with period 0.001\nconcise U\n@0\nU is a\n@99999999999\nU is b\n";
    // when
    let drawing = draw(body);
    // then
    assert!(drawing.svg.len() < 1_000_000, "{}", drawing.svg.len());
}
