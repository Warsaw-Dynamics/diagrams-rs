//! Sources made to exhaust the stack, the memory or the time of the application that draws them.
use diagram_plantuml::{
    BundledLibraries, Includes, RenderControl, RenderError, RenderLimits, RenderOptions,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[path = "hostile/dress.rs"]
mod dress;
#[path = "hostile/families.rs"]
mod families;

/// The stack of the threads that draw.
const STACK: usize = 16 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(3);
/// How long after its timeout a render may take to notice.
const GRACE: Duration = Duration::from_millis(1500);
const MOST_MEMORY: usize = 512 * 1024 * 1024;

#[derive(Clone, Copy)]
enum Language {
    PlantUml,
    Dot,
}

impl Language {
    fn count_elements(self, source: &str, options: &RenderOptions) -> Result<usize, RenderError> {
        let drawn = match self {
            Self::PlantUml => diagram_plantuml::render_scene(source, options),
            Self::Dot => diagram_dot::render_scene(source, options),
        }?;
        Ok(drawn.scene.elements.len())
    }
}

/// Counts what is allocated, so that a test can bound it.
struct Counting;

static IN_USE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
/// The tests measure the time and the memory of the whole process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

// SAFETY: everything is passed on to the system's allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let used = IN_USE.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        PEAK.fetch_max(used, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        IN_USE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[derive(Debug)]
struct Drawn {
    outcome: Result<usize, RenderError>,
    elapsed: Duration,
    memory: usize,
}

fn draw(language: Language, source: String) -> Drawn {
    draw_under(RenderControl::default(), language, source)
}

fn draw_under(control: RenderControl, language: Language, source: String) -> Drawn {
    let options = RenderOptions {
        control,
        limits: RenderLimits {
            timeout: TIMEOUT,
            ..RenderLimits::default()
        },
        includes: Includes::Host(Arc::new(BundledLibraries::default())),
        now: Some(1_798_336_800),
        ..RenderOptions::default()
    };
    let before = IN_USE.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    let started = Instant::now();
    let drawing = thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || language.count_elements(&source, &options));
    let outcome = drawing.unwrap().join().expect("the engine panicked");
    Drawn {
        outcome,
        elapsed: started.elapsed(),
        memory: PEAK.load(Ordering::Relaxed) - before,
    }
}

fn uml(body: impl AsRef<str>) -> (Language, String) {
    (
        Language::PlantUml,
        format!("@startuml\n{}\n@enduml\n", body.as_ref()),
    )
}

fn dot(body: impl AsRef<str>) -> (Language, String) {
    (
        Language::Dot,
        format!("digraph {{\n{}\n}}\n", body.as_ref()),
    )
}

fn numbered(count: usize, line: impl Fn(usize) -> String) -> String {
    (0..count).map(|index| line(index) + "\n").collect()
}

fn preprocessor_cases() -> Vec<(&'static str, (Language, String))> {
    let long = "x".repeat(100_000);
    vec![
        (
            "minus signs",
            uml(format!("!$x = {}1\nclass A", "-".repeat(200_000))),
        ),
        (
            "negations",
            uml(format!("!ifdef {}A\n!endif\nclass A", "!(".repeat(100_000))),
        ),
        (
            "parentheses",
            uml(format!("!$x = {}1\nclass A", "(".repeat(200_000))),
        ),
        (
            "brackets",
            uml(format!("!$x = {}1\nclass A", "[".repeat(200_000))),
        ),
        (
            "nested conditions",
            uml(format!("{}class A", "!if (1)\n".repeat(25_000))),
        ),
        (
            "nested procedures",
            uml(format!("{}class A", "!procedure $p()\n".repeat(12_000))),
        ),
        (
            "nested calls",
            uml(format!(
                "!function $f($x)\n!return $x\n!endfunction\n!$y = {}1{}\nclass A",
                "$f(".repeat(30_000),
                ")".repeat(30_000)
            )),
        ),
        (
            "unclosed calls",
            uml(format!(
                "!function $f($x)\n!return $x\n!endfunction\nclass {}",
                "$f(".repeat(60_000)
            )),
        ),
        (
            "unclosed builtins",
            uml(format!("!$y = {}\nclass A", "%strlen(".repeat(30_000))),
        ),
        (
            "endless recursion",
            uml("!function $f($x)\n!return $f($x + 1)\n!endfunction\n!$y = $f(1)\nclass A"),
        ),
        (
            "recursive procedure",
            uml("!procedure $f($x)\n$f($x)\n$f($x)\n!endprocedure\n$f(1)\nclass A"),
        ),
        (
            "recursive defaults",
            uml("!function $f($x = $f())\n!return $x\n!endfunction\n!$y = $f()\nclass A"),
        ),
        (
            "self evaluation",
            uml("!$x = \"%eval($x)\"\n!$y = %eval($x)\nclass A"),
        ),
        ("endless loop", uml("!while 1\n!endwhile\nclass A")),
        (
            "deep JSON",
            uml("!$x = []\n!while 1\n!$x = %json_add([], $x)\n!endwhile\nclass A"),
        ),
        (
            "deep JSON objects",
            uml("!$x = {}\n!while 1\n!$x = %json_set({}, \"a\", $x)\n!endwhile\nclass A"),
        ),
        (
            "doubled JSON",
            uml("!$x = [1]\n!while 1\n!$x = %json_merge($x, $x)\n!endwhile\nclass A"),
        ),
        (
            "doubled string",
            uml("!$x = \"aa\"\n!while 1\n!$x = $x + $x\n!endwhile\nclass A"),
        ),
        (
            "long sums",
            uml(format!(
                "!$x = \"{long}\"\n!$y = $x{}\nclass A",
                "+$x".repeat(40_000)
            )),
        ),
        (
            "long repeats in a line",
            uml(format!("!$x = \"{long}\"\nclass A{}", " $x".repeat(40_000))),
        ),
        (
            "long arguments",
            uml(format!(
                "!$x = \"{long}\"\n!$y = %strlen($x{})\nclass A",
                ",$x".repeat(40_000)
            )),
        ),
        (
            "many long variables",
            uml(format!(
                "!$x = \"{long}\"\n!$i = 0\n!while 1\n!$i = $i + 1\n!$z = %set_variable_value(\"v\" + $i, $x)\n!endwhile\nclass A"
            )),
        ),
        (
            "many parameters",
            uml(format!(
                "!function $f({})\n!return 1\n!endfunction\n!$y = $f({})\nclass A",
                (0..9_000)
                    .map(|n| format!("$a{n}=1"))
                    .collect::<Vec<_>>()
                    .join(","),
                (0..9_000)
                    .map(|n| format!("$a{n}=1"))
                    .collect::<Vec<_>>()
                    .join(",")
            )),
        ),
        (
            "unfinished JSON",
            uml(format!(
                "!$x = {{\n{}",
                "\"a\": [\n!$y = {\n".repeat(12_000)
            )),
        ),
        (
            "wide dates",
            uml(format!("!$x = %date(\"{}\")\nclass A", "y".repeat(100_000))),
        ),
        (
            "far dates",
            uml(
                "!$x = %date(\"yyyy\", 9223372036854775807)\n!$y = %date(\"yyyy\", -9223372036854775808)\nclass A",
            ),
        ),
        (
            "extreme numbers",
            uml(
                "!$x = %lighten(\"red\", 9223372036854775807)\n!$x = %darken(\"red\", -9223372036854775808)\n!$x = %hsl_color(9223372036854775807, 9223372036854775807, -1)\n!$x = %substr(\"abc\", 9223372036854775807, 9223372036854775807)\n!$x = %random(-9223372036854775808, 9223372036854775807)\n!$x = %mod(-9223372036854775808, -1)\nclass A",
            ),
        ),
        (
            "many styles",
            uml(format!(
                "<style>\n{}</style>\nclass A",
                "a {\n".repeat(50_000)
            )),
        ),
        (
            "many skinparams",
            uml(format!("skinparam {{\n{}\nclass A", "a {\n".repeat(50_000))),
        ),
    ]
}

fn graph_cases() -> Vec<(&'static str, (Language, String))> {
    let long = "x".repeat(100_000);
    vec![
        ("nested packages", uml("package a {\n".repeat(15_000))),
        (
            "nested packages at the limit",
            uml(numbered(60, |n| format!("package a{n} {{\nclass C{n}")) + &"}\n".repeat(60)),
        ),
        (
            "nested states",
            uml(numbered(10_000, |n| format!("state a{n} {{"))),
        ),
        (
            "nested states at the limit",
            uml(numbered(60, |n| format!("state a{n} {{\n[*] --> b{n}")) + &"}\n".repeat(60)),
        ),
        (
            "dotted names",
            uml(format!("class {}a", "a.".repeat(50_000))),
        ),
        (
            "creole tags",
            uml(format!(
                "class A {{\n{}x\n}}",
                "<b><i><size:10>".repeat(10_000)
            )),
        ),
        (
            "creole brackets",
            uml(format!("class A {{\n{}\n}}", "[[".repeat(60_000))),
        ),
        (
            "creole tables",
            uml(format!("note as N\n{}\nend note", "|".repeat(60_000))),
        ),
        (
            "creole lists",
            uml(format!("note as N\n{} x\nend note", "*".repeat(60_000))),
        ),
        ("generics", uml(format!("class A{}", "<a".repeat(60_000)))),
        (
            "quotes",
            uml(format!("class {}", "\"a\" as ".repeat(20_000))),
        ),
        ("one long name", uml(format!("class {long}"))),
        ("one long member", uml(format!("class A {{\n{long}\n}}"))),
        (
            "a map",
            uml(format!("map A {{\n{}}}", "a => b\n".repeat(15_000))),
        ),
        (
            "json",
            uml(format!("json A {{\n{}\n", "{\"a\":".repeat(30_000))),
        ),
        (
            "complete graph",
            uml(numbered(110, |a| {
                (0..a).map(|b| format!("A{a} --> A{b}\n")).collect()
            })),
        ),
        (
            "many classes",
            uml(numbered(9_000, |n| format!("class A{n}"))),
        ),
        (
            "long chain",
            uml(numbered(4_000, |n| format!("A{n} --> A{}", n + 1))),
        ),
        ("long arrow", uml(format!("A {}> B", "-".repeat(100_000)))),
        (
            "many arrows",
            uml(numbered(9_000, |_| "A --> B : x".into())),
        ),
        (
            "many self arrows",
            uml(numbered(9_000, |_| "A --> A : x".into())),
        ),
        (
            "many hides",
            uml(numbered(3_000, |n| format!("class A{n}"))
                + &numbered(5_000, |n| format!("hide A{n} members"))),
        ),
        (
            "many wildcards",
            uml(numbered(2_000, |n| format!("class A{n}{}", "a".repeat(60)))
                + &numbered(300, |_| format!("hide {}b", "*a".repeat(30)))),
        ),
        (
            "notes",
            uml(numbered(3_000, |n| format!("class A{n}\nnote right : x"))),
        ),
        ("scale", uml("scale 99999999999999999999999\nclass A")),
        ("scale by nothing", uml("scale 1/0\nclass A")),
        ("scale to a width", uml("scale 1e308 width\nclass A")),
        (
            "huge sprite",
            uml("sprite $a [99999999x99999999/16] {\n00\n}\nclass A"),
        ),
        (
            "sprite bomb",
            uml(format!(
                "sprite $a [1024x1024/16z] {{\n{}\n}}\n{}",
                "0".repeat(1_000),
                numbered(4_000, |n| format!("class \"<$a>\" as A{n}"))
            )),
        ),
        (
            "sizes",
            uml(
                "skinparam defaultFontSize 1e300\nskinparam padding 1e300\nskinparam nodesep 1e300\nskinparam ranksep -5\nskinparam wrapWidth 0\nclass \"<size:99999999>a\" as A\nA --> B",
            ),
        ),
        (
            "wrapping",
            uml(format!(
                "skinparam wrapWidth 1\nclass \"{}\" as A",
                "a ".repeat(50_000)
            )),
        ),
    ]
}

fn dot_cases() -> Vec<(&'static str, (Language, String))> {
    let long = "x".repeat(100_000);
    let table = "<table><tr><td>";
    vec![
        ("nested subgraphs", dot("{".repeat(200_000))),
        (
            "nested clusters at the limit",
            dot(numbered(60, |n| format!("subgraph cluster{n} {{ a{n}")) + &"}\n".repeat(60)),
        ),
        (
            "nested tables",
            dot(format!("a [label=<{}x>]", table.repeat(10_000))),
        ),
        (
            "nested tables at the limit",
            dot(format!(
                "a [label=<{}x{}>]",
                table.repeat(20),
                "</td></tr></table>".repeat(20)
            )),
        ),
        (
            "wide spans",
            dot(format!(
                "a [label=<<table><tr>{}</tr></table>>]",
                "<td colspan='99999' rowspan='99999'>x</td>".repeat(5_000)
            )),
        ),
        (
            "huge cells",
            dot(format!(
                "a [label=<<table><tr>{}</tr></table>>]",
                "<td width='1e300' height='1e300' border='1e9' cellpadding='1e9'>x</td>"
                    .repeat(1_000)
            )),
        ),
        (
            "nested records",
            dot(format!(
                "a [shape=record label=\"{}\"]",
                "{".repeat(200_000)
            )),
        ),
        (
            "record fields",
            dot(format!(
                "a [shape=record label=\"{}\"]",
                "|".repeat(200_000)
            )),
        ),
        (
            "graph name in labels",
            (
                Language::Dot,
                format!(
                    "digraph \"{long}\" {{ a [label=\"{}\"] }}",
                    "\\G".repeat(50_000)
                ),
            ),
        ),
        (
            "node name in labels",
            dot(format!("\"{long}\" [label=\"{}\"]", "\\N".repeat(50_000))),
        ),
        (
            "graph name in tables",
            (
                Language::Dot,
                format!(
                    "digraph \"{long}\" {{ a [label=<{}>] }}",
                    "\\G".repeat(50_000)
                ),
            ),
        ),
        (
            "graph name in links",
            (
                Language::Dot,
                format!(
                    "digraph \"{long}\" {{ a [URL=\"{}\"] }}",
                    "\\G".repeat(50_000)
                ),
            ),
        ),
        (
            "a long default label",
            dot(format!(
                "node [label=\"{long}\"]\n{}",
                numbered(9_000, |n| format!("n{n}"))
            )),
        ),
        (
            "a long default link",
            dot(format!(
                "node [URL=\"{long}\" tooltip=\"{long}\"]\n{}",
                numbered(9_000, |n| format!("n{n}"))
            )),
        ),
        (
            "a default table",
            dot(format!(
                "node [label=<<table>{}</table>>]\n{}",
                "<tr><td>x</td></tr>".repeat(5_000),
                numbered(9_000, |n| format!("n{n}"))
            )),
        ),
        (
            "a default edge label",
            dot(format!(
                "edge [label=\"{}\"]\n{}",
                "x ".repeat(50_000),
                numbered(5_000, |n| format!("n{n} -> n{}", n + 1))
            )),
        ),
        (
            "products",
            dot(format!(
                "{{{}}} -> {{{}}}",
                numbered(9_000, |n| format!("a{n}")),
                numbered(9_000, |n| format!("b{n}"))
            )),
        ),
        (
            "products of one",
            dot(format!(
                "{{{}}}",
                "a -> {a a a a a a a a a a a a a a a a a a a a a a}\n".repeat(4_000)
            )),
        ),
        (
            "complete graph",
            dot(numbered(140, |a| {
                (0..a).map(|b| format!("{a} -> {b}\n")).collect()
            })),
        ),
        (
            "a long chain",
            dot(numbered(4_900, |n| format!("{n} -> {}", n + 1))),
        ),
        (
            "a wide star",
            dot(numbered(9_000, |n| format!("a -> b{n}"))),
        ),
        ("many loops", dot("a -> a\n".repeat(9_000))),
        ("parallel edges", dot("a -> b [label=x]\n".repeat(9_000))),
        (
            "orthogonal",
            dot(format!(
                "splines=ortho\n{}",
                numbered(60, |a| (0..a).map(|b| format!("{a} -> {b}\n")).collect())
            )),
        ),
        (
            "extreme numbers",
            dot(
                "graph [nodesep=1e300 ranksep=-1e300 size=\"1e300,1e-300\" ratio=1e300 margin=1e300 pad=1e300 fontsize=1e300 quantum=1e300 dpi=0]\nnode [width=1e300 height=-1 fontsize=1e300 penwidth=1e300 peripheries=999999999 sides=999999999 skew=1e300 distortion=-1e300 orientation=1e300 margin=1e300 shape=polygon]\nedge [minlen=999999999999 weight=99999999999 penwidth=1e300 arrowsize=1e300 labeldistance=1e300 labelangle=1e300 headlabel=x label=y]\na -> b -> a",
            ),
        ),
        (
            "numbers that are none",
            dot(
                "graph [nodesep=nan ranksep=inf size=\"nan,inf\" ratio=nan]\nnode [width=nan height=inf fontsize=nan pos=\"nan,nan!\"]\na -> b",
            ),
        ),
        (
            "far places",
            dot("node [pos=\"1e300,-1e300!\"]\na; b [pos=\"-1e300,1e300!\"]\na -> b"),
        ),
        (
            "huge nodes with labels beside them",
            dot(format!(
                "node [width=60000 height=60000 xlabel=x]\n{}",
                numbered(100, |n| format!("n{n} -> n{} [xlabel=y]", n + 1))
            )),
        ),
        (
            "many sides",
            dot(format!(
                "node [shape=polygon sides=99999 peripheries=99999]\n{}",
                numbered(5_000, |n| format!("n{n}"))
            )),
        ),
        (
            "long minimum lengths",
            dot(numbered(5_000, |n| {
                format!("{n} -> {} [minlen=10000]", n + 1)
            })),
        ),
        (
            "many colours",
            dot(format!(
                "a [style=wedged fillcolor=\"{}\"] a -> b [color=\"{}\"]",
                "red:".repeat(20_000),
                "red:".repeat(20_000)
            )),
        ),
        (
            "a gradient",
            dot(format!(
                "a [style=filled fillcolor=\"{}\"]",
                "red;0.0001:".repeat(10_000)
            )),
        ),
        (
            "arrow heads",
            dot(format!(
                "a -> b [arrowhead={}]",
                "olboxinvdot".repeat(9_000)
            )),
        ),
        (
            "joined strings",
            dot(format!("a [label={}\"x\"]", "\"x\" + ".repeat(30_000))),
        ),
    ]
}

impl Drawn {
    fn is_within_bounds(&self) -> bool {
        self.elapsed <= TIMEOUT + GRACE && self.memory <= MOST_MEMORY
    }

    fn describe(&self) -> String {
        let outcome: String = format!("{:?}", self.outcome).chars().take(150).collect();
        let (time, memory) = (self.elapsed.as_millis(), self.memory / 1024 / 1024);
        format!("{time} ms, {memory} MiB, {outcome}")
    }
}

/// `HOSTILE_CASE=text` draws only the cases with the text in their names.
#[test]
fn should_survive_sources_made_to_exhaust_it() {
    // given
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let only = std::env::var("HOSTILE_CASE").unwrap_or_default();
    let cases = [
        preprocessor_cases(),
        graph_cases(),
        dot_cases(),
        families::cases(),
        dress::cases(),
    ]
    .concat();
    let chosen = cases.into_iter().filter(|(name, _)| name.contains(&only));
    // when
    let drawn: Vec<(&str, Drawn)> = chosen
        .map(|(name, (language, source))| {
            // printed before, as an exhausted stack ends the process
            eprintln!("{name}: {} bytes", source.len());
            let drawn = draw(language, source);
            eprintln!("    {}", drawn.describe());
            (name, drawn)
        })
        .collect();
    // then
    let failures: Vec<String> = drawn
        .iter()
        .filter(|(_, drawn)| !drawn.is_within_bounds())
        .map(|(name, drawn)| format!("{name}: {}", drawn.describe()))
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

/// How long a render may go on after it is cancelled. Shared build machines need over 400 ms for the longest cases.
const LATEST_STOP: Duration = Duration::from_millis(1200);
/// Renders that end sooner are not worth cancelling.
const SHORTEST_CANCELLED: Duration = Duration::from_millis(100);

/// Cancels a render after `delay` and measures how long it goes on; zero if it was finished before.
fn measure_stop((language, source): (Language, String), delay: Duration) -> Duration {
    let control = RenderControl::default();
    let handle = control.clone();
    let canceller = thread::spawn(move || {
        thread::sleep(delay);
        handle.cancel();
    });
    let drawn = draw_under(control, language, source);
    canceller.join().unwrap();
    drawn.elapsed.saturating_sub(delay)
}

#[test]
fn should_stop_soon_after_it_is_cancelled() {
    // given
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let only = std::env::var("HOSTILE_CASE").unwrap_or_default();
    let cases = [
        graph_cases(),
        dot_cases(),
        families::cases(),
        dress::cases(),
    ]
    .concat()
    .into_iter();
    let slow = cases
        .filter(|(name, _)| name.contains(&only))
        .filter_map(|(name, source)| {
            let elapsed = draw(source.0, source.1.clone()).elapsed;
            (elapsed > SHORTEST_CANCELLED).then_some((name, source, elapsed))
        });
    // when
    let stops = slow.map(|(name, source, elapsed)| {
        let delays = (1..8).map(|part| elapsed * part / 8);
        let latest = delays
            .map(|delay| measure_stop(source.clone(), delay))
            .max();
        eprintln!("{name}: {elapsed:?}, stops within {latest:?}");
        (name, latest.unwrap_or_default())
    });
    let late: Vec<_> = stops.filter(|(_, latest)| *latest > LATEST_STOP).collect();
    // then
    assert!(late.is_empty(), "{late:#?}");
}
