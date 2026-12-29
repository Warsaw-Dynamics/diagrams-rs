//! Sources that press on one diagram type each: many parts, deep nesting, long lines, extreme numbers.
use super::{Language, numbered, uml};

type Case = (&'static str, (Language, String));

pub fn block(kind: &str, body: impl AsRef<str>) -> (Language, String) {
    let source = format!("@start{kind}\n{}\n@end{kind}\n", body.as_ref());
    (Language::PlantUml, source)
}

pub fn cases() -> Vec<Case> {
    [
        gantt_cases(),
        salt_cases(),
        tree_cases(),
        data_cases(),
        railroad_cases(),
        timing_cases(),
        network_cases(),
        chen_cases(),
        chart_cases(),
        ditaa_cases(),
        embedded_cases(),
        flow_cases(),
        picture_cases(),
        many_parts_cases(),
    ]
    .concat()
}

fn gantt_cases() -> Vec<Case> {
    let starts = "Project starts 2020-01-01\n";
    vec![
        (
            "gantt tasks",
            block(
                "gantt",
                numbered(9_000, |n| format!("[T{n}] requires 3 days")),
            ),
        ),
        (
            "gantt chain",
            block(
                "gantt",
                numbered(5_000, |n| {
                    format!("[T{}] starts at [T{n}]'s end and requires 2 days", n + 1)
                }),
            ),
        ),
        (
            "gantt chain backwards",
            block(
                "gantt",
                numbered(5_000, |n| {
                    format!(
                        "[T{n}] requires 2 days\n[T{n}] starts at [T{}]'s end",
                        n + 1
                    )
                }),
            ),
        ),
        (
            "gantt cycle",
            block(
                "gantt",
                "[A] starts at [B]'s end\n[B] starts at [A]'s end\n[A] requires 5 days\n[B] requires 5 days",
            ),
        ),
        (
            "gantt long tasks",
            block(
                "gantt",
                "[A] requires 99999999999999999999 days\n[B] requires 999999999 weeks",
            ),
        ),
        (
            "gantt long year tasks",
            block("gantt", format!("{starts}[A] requires 999999 days")),
        ),
        (
            "gantt dates far apart",
            block(
                "gantt",
                "Project starts 0001-01-01\n[A] starts 0001-01-01\n[B] starts 9999-12-31\n[B] requires 1 day",
            ),
        ),
        (
            "gantt closed for ever",
            block(
                "gantt",
                format!(
                    "{starts}{}[A] requires 10 days",
                    [
                        "monday",
                        "tuesday",
                        "wednesday",
                        "thursday",
                        "friday",
                        "saturday",
                        "sunday"
                    ]
                    .map(|day| format!("{day} are closed\n"))
                    .concat()
                ),
            ),
        ),
        (
            "gantt closed ranges",
            block(
                "gantt",
                format!(
                    "{starts}{}[A] requires 3000 days",
                    "2020-01-01 to 2029-12-31 is closed\n".repeat(4_000)
                ),
            ),
        ),
        (
            "gantt coloured ranges",
            block(
                "gantt",
                format!(
                    "{starts}{}[A] requires 3000 days",
                    "2020-01-01 to 2029-12-31 are colored in red\n".repeat(4_000)
                ),
            ),
        ),
        (
            "gantt resources",
            block(
                "gantt",
                format!(
                    "{starts}{}",
                    numbered(2_000, |n| format!(
                        "[T{n}] on {{R{n}:1%}} requires 100 days"
                    ))
                ),
            ),
        ),
        (
            "gantt one tired resource",
            block(
                "gantt",
                format!("{starts}[A] on {{R:0.0000001%}} requires 100 days"),
            ),
        ),
        (
            "gantt resource off",
            block(
                "gantt",
                format!(
                    "{starts}{{R}} is off on 2020-01-01 to 9999-01-01\n[A] on {{R}} requires 100 days"
                ),
            ),
        ),
        (
            "gantt separators",
            block("gantt", "-- x --\n".repeat(9_000) + "[A] requires 1 day"),
        ),
        (
            "gantt scale",
            block(
                "gantt",
                format!("{starts}printscale daily zoom 1e300\n[A] requires 1000 days"),
            ),
        ),
        (
            "gantt yearly",
            block(
                "gantt",
                format!("{starts}printscale yearly zoom 1000000\n[A] requires 90000 days"),
            ),
        ),
        (
            "gantt arrows",
            block(
                "gantt",
                "[A] requires 3 days\n[B] requires 3 days\n".to_owned()
                    + &"[A] -> [B]\n".repeat(9_000),
            ),
        ),
        (
            "gantt many names",
            block(
                "gantt",
                format!(
                    "[A] requires 3 days\n{}",
                    "[A] is colored in red\n".repeat(9_000)
                ),
            ),
        ),
        (
            "gantt one long line",
            block("gantt", format!("[{}] requires 1 day", "x".repeat(200_000))),
        ),
        ("gantt open brackets", block("gantt", "[".repeat(200_000))),
        (
            "gantt words",
            block(
                "gantt",
                format!("[A] {}", "requires 1 day and ".repeat(10_000)),
            ),
        ),
    ]
}

fn salt_cases() -> Vec<Case> {
    vec![
        ("salt nested grids", block("salt", "{\n".repeat(100_000))),
        (
            "salt nested grids in a line",
            block(
                "salt",
                format!("{}x{}", "{".repeat(100_000), "}".repeat(100_000)),
            ),
        ),
        (
            "salt nested grids at the limit",
            block(
                "salt",
                format!("{}x\n{}", "{+\n".repeat(60), "}\n".repeat(60)),
            ),
        ),
        (
            "salt rows",
            block("salt", format!("{{#\n{}}}", "a | b | c\n".repeat(20_000))),
        ),
        (
            "salt columns",
            block("salt", format!("{{#\n{}\n}}", "a|".repeat(100_000))),
        ),
        (
            "salt ragged",
            block(
                "salt",
                format!("{{#\n{}\n{}}}", "a|".repeat(4_000), "b\n".repeat(4_000)),
            ),
        ),
        (
            "salt spans",
            block("salt", format!("{{#\n{}\n}}", "a|*|".repeat(40_000))),
        ),
        (
            "salt tall spans",
            block("salt", format!("{{#\na\n{}}}", "*\n".repeat(40_000))),
        ),
        (
            "salt trees",
            block(
                "salt",
                format!("{{T\n{}}}", numbered(400, |n| "+".repeat(n + 1) + " x")),
            ),
        ),
        (
            "salt wide tree",
            block("salt", format!("{{T\n{}}}", "+ x | y\n".repeat(20_000))),
        ),
        (
            "salt buttons",
            block("salt", format!("{{\n{}\n}}", "[x] ".repeat(50_000))),
        ),
        (
            "salt fields",
            block("salt", format!("{{\n\"{}\"\n}}", " ".repeat(200_000))),
        ),
        (
            "salt quotes",
            block("salt", format!("{{\n{}\n}}", "\"".repeat(200_000))),
        ),
        (
            "salt lists",
            block("salt", format!("{{\n^{}\n}}", "x^^".repeat(60_000))),
        ),
        (
            "salt tabs",
            block("salt", format!("{{/ {} }}", "a | ".repeat(40_000))),
        ),
        (
            "salt menus",
            block("salt", format!("{{* {} }}", "a | ".repeat(40_000))),
        ),
        (
            "salt sprites",
            block(
                "salt",
                format!(
                    "{{\n<<a\n{}\n>>\n{}}}",
                    ".X".repeat(20_000),
                    "<<a>>\n".repeat(4_000)
                ),
            ),
        ),
        (
            "salt scrolls",
            block("salt", format!("{{S\n{}}}", "a\n".repeat(20_000))),
        ),
        (
            "salt separators",
            block(
                "salt",
                format!("{{\n{}}}", "==\n..\n--\n~~\n".repeat(10_000)),
            ),
        ),
    ]
}

fn tree_cases() -> Vec<Case> {
    let deep = |last: usize| numbered(last, |n| "*".repeat(n + 1) + " x");
    vec![
        ("mindmap deep", block("mindmap", deep(600))),
        ("mindmap deep at the limit", block("mindmap", deep(60))),
        ("mindmap stars", block("mindmap", "*".repeat(200_000))),
        (
            "mindmap wide",
            block("mindmap", format!("* a\n{}", "** b\n".repeat(9_900))),
        ),
        ("mindmap roots", block("mindmap", "* a\n".repeat(9_900))),
        (
            "mindmap comb",
            block(
                "mindmap",
                numbered(9_900, |n| "*".repeat(1 + n % 50) + " x"),
            ),
        ),
        (
            "mindmap both sides",
            block("mindmap", format!("+ a\n{}", "++ b\n-- c\n".repeat(4_900))),
        ),
        (
            "mindmap open text",
            block("mindmap", format!("* a\n{}", "**:b\n".repeat(40_000))),
        ),
        (
            "mindmap open text closed",
            block("mindmap", format!("* a\n{};", "**:b\n".repeat(12_000))),
        ),
        ("wbs deep", block("wbs", deep(600))),
        ("wbs deep at the limit", block("wbs", deep(60))),
        (
            "wbs wide",
            block("wbs", format!("* a\n{}", "** b\n".repeat(9_900))),
        ),
        (
            "wbs comb",
            block("wbs", numbered(9_900, |n| "*".repeat(1 + n % 50) + " x")),
        ),
        (
            "wbs links",
            block(
                "wbs",
                format!(
                    "* a\n{}{}",
                    numbered(6_000, |n| format!("**(n{n}) b")),
                    "n1 -> n2\n".repeat(15_000)
                ),
            ),
        ),
        (
            "mindmap tables",
            block("mindmap", format!("*:{}\n;", "|a|b|\n".repeat(10_000))),
        ),
        (
            "mindmap styles",
            block(
                "mindmap",
                format!(
                    "<style>\n{}</style>\n* a\n{}",
                    numbered(3_000, |n| format!(".s{n} {{\nBackgroundColor red\n}}")),
                    numbered(5_000, |n| format!("** b <<s{}>>", n % 3_000))
                ),
            ),
        ),
    ]
}

fn data_cases() -> Vec<Case> {
    let indented = |last: usize| numbered(last, |n| " ".repeat(n) + "a:");
    vec![
        ("json deep", block("json", "[".repeat(200_000))),
        ("json deep objects", block("json", "{\"a\":".repeat(40_000))),
        (
            "json at the limit",
            block("json", format!("{}1{}", "[".repeat(60), "]".repeat(60))),
        ),
        (
            "json wide",
            block("json", format!("[{}1]", "1,".repeat(100_000))),
        ),
        (
            "json boxes",
            block("json", format!("[{}[]]", "[1],".repeat(9_000))),
        ),
        (
            "json numbers",
            block(
                "json",
                "[1e999999999, -1e-999999999, 123456789012345678901234567890]",
            ),
        ),
        (
            "json string",
            block("json", format!("[\"{}\"]", "x".repeat(200_000))),
        ),
        (
            "json escapes",
            block(
                "json",
                format!("[\"{}\"]", "\\uQ800".replace('Q', "d").repeat(30_000)),
            ),
        ),
        (
            "json highlights",
            block(
                "json",
                format!(
                    "{}[{}[]]",
                    "#highlight \"**\" / \"**\" / \"a\"\n".repeat(2_000),
                    "{\"a\":[1]},".repeat(2_000)
                ),
            ),
        ),
        (
            "json deep highlights",
            block(
                "json",
                format!(
                    "#highlight {}\"a\"\n{}1{}",
                    "\"**\" / ".repeat(20_000),
                    "{\"a\":".repeat(60),
                    "}".repeat(60)
                ),
            ),
        ),
        ("yaml deep", block("yaml", indented(700))),
        ("yaml at the limit", block("yaml", indented(60))),
        ("yaml dashes", block("yaml", "- ".repeat(100_000))),
        (
            "yaml flow",
            block("yaml", format!("a: {}", "[".repeat(200_000))),
        ),
        (
            "yaml flow objects",
            block("yaml", format!("a: {}", "{a: ".repeat(60_000))),
        ),
        ("yaml wide", block("yaml", "a: 1\n".repeat(40_000))),
        (
            "yaml keys",
            block("yaml", numbered(20_000, |n| format!("a{n}: 1"))),
        ),
        (
            "yaml blocks",
            block("yaml", format!("a: |\n{}", "  x\n".repeat(50_000))),
        ),
        (
            "yaml aliases",
            block(
                "yaml",
                "a0: &a0 [x,x]\n".to_owned()
                    + &numbered(60, |n| format!("a{}: &a{} [*a{n},*a{n}]", n + 1, n + 1)),
            ),
        ),
        (
            "hcl deep",
            block("hcl", "a = ".to_owned() + &"[".repeat(200_000)),
        ),
        ("hcl deep blocks", block("hcl", "a {\n".repeat(50_000))),
        (
            "hcl wide",
            block("hcl", format!("a {{\n{}}}", "b = 1\n".repeat(30_000))),
        ),
        (
            "hcl blocks",
            block("hcl", "a \"b\" {\nc = 1\n}\n".repeat(9_000)),
        ),
        (
            "hcl calls",
            block("hcl", format!("a = {}", "f(".repeat(100_000))),
        ),
    ]
}

fn railroad_cases() -> Vec<Case> {
    vec![
        (
            "ebnf groups",
            block("ebnf", format!("a = {}", "(".repeat(200_000))),
        ),
        (
            "ebnf closed groups",
            block(
                "ebnf",
                format!("a = {}b{};", "(".repeat(100_000), ")".repeat(100_000)),
            ),
        ),
        (
            "ebnf at the limit",
            block(
                "ebnf",
                format!("a = {}b{};", "{".repeat(60), "}".repeat(60)),
            ),
        ),
        (
            "ebnf sequence",
            block("ebnf", format!("a = {}b;", "b , ".repeat(50_000))),
        ),
        (
            "ebnf choice",
            block("ebnf", format!("a = {}b;", "b | ".repeat(50_000))),
        ),
        ("ebnf rules", block("ebnf", "a = b;\n".repeat(30_000))),
        (
            "ebnf comments",
            block("ebnf", format!("a = {}b;", "(* x *) ".repeat(25_000))),
        ),
        (
            "ebnf repeats",
            block(
                "ebnf",
                format!("a = {}b;", "99999999999999 * ".repeat(10_000)),
            ),
        ),
        (
            "ebnf suffixes",
            block("ebnf", format!("a = b{};", "*".repeat(100_000))),
        ),
        ("regex groups", block("regex", "(".repeat(200_000))),
        (
            "regex closed groups",
            block(
                "regex",
                format!("{}a{}", "(".repeat(100_000), ")".repeat(100_000)),
            ),
        ),
        (
            "regex at the limit",
            block("regex", format!("{}a{}", "(".repeat(60), ")*".repeat(60))),
        ),
        ("regex choice", block("regex", "a|".repeat(100_000))),
        ("regex letters", block("regex", "a?".repeat(100_000))),
        (
            "regex suffixes",
            block("regex", format!("a{}", "+".repeat(100_000))),
        ),
        (
            "regex repeats",
            block(
                "regex",
                "a{99999999999999999999,99999999999999999999}".repeat(4_000),
            ),
        ),
        ("regex classes", block("regex", "[".repeat(200_000))),
        (
            "regex long class",
            block("regex", format!("[{}]", "a-z".repeat(60_000))),
        ),
        ("regex escapes", block("regex", "\\".repeat(200_001))),
    ]
}

fn timing_cases() -> Vec<Case> {
    let clock = "clock c with period 1\nrobust \"A\" as A\n@0\nA is x\n";
    vec![
        (
            "timing fast clock",
            uml(format!("{clock}@999999999\nA is y")),
        ),
        (
            "timing tiny period",
            uml("clock c with period 0.000000001\nconcise \"A\" as A\n@0\nA is x\n@1000\nA is y"),
        ),
        (
            "timing pulses",
            uml(
                "clock c with period 1e300 pulse 1e-300 offset -1e300\nconcise \"A\" as A\n@0\nA is x\n@10\nA is y",
            ),
        ),
        (
            "timing far times",
            uml(
                "concise \"A\" as A\n@-99999999999999999999\nA is x\n@99999999999999999999\nA is y",
            ),
        ),
        (
            "timing far apart",
            uml("concise \"A\" as A\n@0\nA is x\n@1\nA is z\n@999999999999\nA is y"),
        ),
        (
            "timing changes",
            uml(format!(
                "concise \"A\" as A\n{}",
                numbered(9_000, |n| format!("@{n}\nA is s{n}"))
            )),
        ),
        (
            "timing states",
            uml(format!(
                "robust \"A\" as A\n{}",
                numbered(9_000, |n| format!("@{n}\nA is s{n}"))
            )),
        ),
        (
            "timing backwards",
            uml(format!(
                "robust \"A\" as A\n{}",
                numbered(9_000, |n| format!("@{}\nA is s{}", 9_000 - n, n % 7))
            )),
        ),
        (
            "timing players",
            uml(numbered(4_000, |n| format!("concise \"P{n}\" as P{n}"))
                + "@0\nP1 is x\n@5\nP1 is y"),
        ),
        (
            "timing players and changes",
            uml(numbered(300, |n| format!("robust \"P{n}\" as P{n}"))
                + &numbered(5_000, |n| format!("@{n}\nP{} is x{}", n % 300, n % 9))),
        ),
        (
            "timing messages",
            uml(format!(
                "concise \"A\" as A\nconcise \"B\" as B\n@0\nA is x\nB is x\n@9\nA is y\n{}",
                "A@0 -> B@+1 : m\n".repeat(9_000)
            )),
        ),
        (
            "timing constraints",
            uml(format!(
                "concise \"A\" as A\n@0\nA is x\n@9\nA is y\n{}",
                "A@0 <-> @5 : m\n".repeat(9_000)
            )),
        ),
        (
            "timing highlights",
            uml(format!(
                "concise \"A\" as A\n@0\nA is x\n@9\nA is y\n{}",
                "highlight 1 to 3 #red : m\n".repeat(6_000)
            )),
        ),
        (
            "timing scale",
            uml("scale 1 as 1000000000 pixels\nconcise \"A\" as A\n@0\nA is x\n@9\nA is y"),
        ),
        (
            "timing small scale",
            uml("scale 1 as 50 pixels\nconcise \"A\" as A\n@0\nA is x\n@99999\nA is y"),
        ),
        (
            "timing no scale",
            uml("scale 0 as 0 pixels\nconcise \"A\" as A\n@0\nA is x\n@9\nA is y"),
        ),
        (
            "timing analog",
            uml(format!(
                "analog \"A\" between -1e308 and 1e308 as A\nA ticks num on multiple 0.0001\n{}",
                numbered(5_000, |n| format!("@{n}\nA is {n}"))
            )),
        ),
        (
            "timing analog ticks",
            uml(
                "analog \"A\" between 0 and 1000000000 as A\nA ticks num on multiple 1\n@0\nA is 1\n@9\nA is 5",
            ),
        ),
        (
            "timing binary",
            uml(format!(
                "binary \"A\" as A\n{}",
                numbered(9_000, |n| format!("@{n}\nA is {}", n % 2))
            )),
        ),
        (
            "timing dates",
            uml("concise \"A\" as A\n@0001/01/01\nA is x\n@9999/12/31\nA is y"),
        ),
        (
            "timing height",
            uml("robust \"A\" as A\nA is 1e300 pixels height\n@0\nA is x\n@9\nA is y"),
        ),
    ]
}

fn network_cases() -> Vec<Case> {
    vec![
        (
            "nwdiag nested",
            block(
                "nwdiag",
                "nwdiag {\n".to_owned() + &"network a {\n".repeat(20_000),
            ),
        ),
        (
            "nwdiag servers",
            block(
                "nwdiag",
                format!(
                    "nwdiag {{\nnetwork a {{\n{}}}\n}}",
                    numbered(9_000, |n| format!("s{n};"))
                ),
            ),
        ),
        (
            "nwdiag networks",
            block(
                "nwdiag",
                format!(
                    "nwdiag {{\n{}}}",
                    numbered(3_000, |n| format!("network n{n} {{\ns{n}; t;\n}}"))
                ),
            ),
        ),
        (
            "nwdiag matrix",
            block(
                "nwdiag",
                format!(
                    "nwdiag {{\n{}}}",
                    numbered(90, |n| format!(
                        "network n{n} {{\n{}}}",
                        numbered(90, |s| format!("s{s};"))
                    ))
                ),
            ),
        ),
        (
            "nwdiag sparse",
            block(
                "nwdiag",
                format!(
                    "nwdiag {{\n{}}}",
                    numbered(2_500, |n| format!("network n{n} {{\ns{n}; s{};\n}}", n + 1))
                ),
            ),
        ),
        (
            "nwdiag groups",
            block(
                "nwdiag",
                format!(
                    "nwdiag {{\nnetwork a {{\n{}}}\n{}}}",
                    numbered(1_000, |n| format!("s{n};")),
                    numbered(3_000, |n| format!(
                        "group g{n} {{\ns{}; s{};\n}}",
                        n % 1_000,
                        (n * 7) % 1_000
                    ))
                ),
            ),
        ),
        (
            "nwdiag links",
            block(
                "nwdiag",
                format!(
                    "nwdiag {{\nnetwork a {{\n{}}}\n{}}}",
                    "s1; s2;\n",
                    "s1 -- s2;\n".repeat(9_000)
                ),
            ),
        ),
        (
            "nwdiag properties",
            block(
                "nwdiag",
                format!(
                    "nwdiag {{\nnetwork a {{\ns [{}]\n}}\n}}",
                    "address = \"x\", ".repeat(12_000)
                ),
            ),
        ),
    ]
}

fn chen_cases() -> Vec<Case> {
    vec![
        (
            "chen nested",
            block("chen", "entity A {\n".to_owned() + &"b {\n".repeat(50_000)),
        ),
        (
            "chen nested at the limit",
            block(
                "chen",
                format!("entity A {{\n{}{}}}", "b {\n".repeat(60), "}\n".repeat(60)),
            ),
        ),
        (
            "chen attributes",
            block(
                "chen",
                format!("entity A {{\n{}}}", numbered(9_000, |n| format!("a{n}"))),
            ),
        ),
        (
            "chen entities",
            block("chen", numbered(4_000, |n| format!("entity A{n} {{\n}}"))),
        ),
        (
            "chen links",
            block(
                "chen",
                "entity A {\n}\nrelationship R {\n}\n".to_owned() + &"R -1- A\n".repeat(9_000),
            ),
        ),
        (
            "chen long cardinality",
            block(
                "chen",
                format!(
                    "entity A {{\n}}\nentity B {{\n}}\nA -{}- B",
                    "1".repeat(60_000)
                ),
            ),
        ),
    ]
}

fn chart_cases() -> Vec<Case> {
    let axis = "h-axis [a, b, c]\n";
    vec![
        (
            "chart huge values",
            block(
                "chart",
                format!("{axis}v-axis 0 --> 1e308\nbar \"x\" [1e308, -1e308, 1e308]"),
            ),
        ),
        (
            "chart not numbers",
            block(
                "chart",
                format!("{axis}v-axis nan --> inf\nbar \"x\" [nan, inf, -inf]"),
            ),
        ),
        (
            "chart spacing",
            block(
                "chart",
                format!("{axis}v-axis 0 --> 1000000000 spacing 0.0001\nbar \"x\" [1, 2, 3]"),
            ),
        ),
        (
            "chart horizontal spacing",
            block(
                "chart",
                "h-axis 0 --> 1000000000 spacing 0.0001\nv-axis 0 --> 1\nline \"x\" [1, 2, 3]",
            ),
        ),
        (
            "chart no spacing",
            block(
                "chart",
                format!("{axis}v-axis 0 --> 10 spacing 0\nbar \"x\" [1, 2, 3]"),
            ),
        ),
        (
            "chart backwards",
            block(
                "chart",
                format!("{axis}v-axis 10 --> -10\nbar \"x\" [1, 2, 3]"),
            ),
        ),
        (
            "chart samples",
            block("chart", format!("line \"x\" [{}1]", "1, ".repeat(60_000))),
        ),
        (
            "chart labelled samples",
            block(
                "chart",
                format!("bar \"x\" [{}1] labels", "1, ".repeat(9_000)),
            ),
        ),
        (
            "chart categories",
            block(
                "chart",
                format!("h-axis [{}a]\nbar \"x\" [1]", "a, ".repeat(60_000)),
            ),
        ),
        (
            "chart series",
            block(
                "chart",
                format!(
                    "{axis}legend right\n{}",
                    numbered(9_000, |n| format!("bar \"x{n}\" [1, 2, 3]"))
                ),
            ),
        ),
        (
            "chart grid",
            block(
                "chart",
                format!("{axis}v-axis 0 --> 1e9 spacing 1 grid\nline \"x\" [1, 2, 3]"),
            ),
        ),
        (
            "chart notes",
            block(
                "chart",
                format!(
                    "{axis}bar \"x\" [1, 2, 3]\n{}",
                    "annotation \"a\" at (b, 1)\n".repeat(8_000)
                ),
            ),
        ),
    ]
}

fn ditaa_cases() -> Vec<Case> {
    let row = |text: &str, times: usize| text.repeat(times) + "\n";
    let boxes = format!("{}{}", row("+--", 300), row("|  ", 300)).repeat(100);
    vec![
        ("ditaa pluses", block("ditaa", row("+", 500).repeat(400))),
        ("ditaa boxes", block("ditaa", boxes)),
        ("ditaa one line", block("ditaa", "-".repeat(200_000))),
        ("ditaa one column", block("ditaa", "|\n".repeat(100_000))),
        (
            "ditaa wide and high",
            block(
                "ditaa",
                format!("{}{}", row("-", 100_000), "|\n".repeat(60_000)),
            ),
        ),
        ("ditaa words", block("ditaa", row("a b ", 120).repeat(400))),
        ("ditaa slashes", block("ditaa", row("/\\", 250).repeat(400))),
        ("ditaa arrows", block("ditaa", row("<->", 160).repeat(400))),
        (
            "ditaa spaces",
            block("ditaa", format!("{}x", " ".repeat(200_000))),
        ),
        (
            "ditaa tabs",
            block("ditaa", format!("{}x", "\t".repeat(200_000))),
        ),
        (
            "ditaa colours",
            block("ditaa", row("|cRED c123|", 40).repeat(400)),
        ),
        (
            "ditaa nested boxes",
            block(
                "ditaa",
                (0..200)
                    .map(|n: usize| {
                        let side = "| ".repeat(n.min(199 - n));
                        let far = " |".repeat(n.min(199 - n));
                        format!("{side}+{}+{far}\n", "-".repeat(4 * (100 - n.min(199 - n))))
                    })
                    .collect::<String>(),
            ),
        ),
    ]
}

fn embedded_cases() -> Vec<Case> {
    let inner = |kind: &str, body: &str| {
        "{{KIND\nBODY\n}}\n"
            .replace("KIND", kind)
            .replace("BODY", body)
    };
    let note = |text: String| uml(format!("class A\nnote as N\n{text}end note"));
    let gantt = inner("gantt", "[A] requires 900 days");
    vec![
        ("embedded openings", note("{{\n".repeat(60_000))),
        (
            "embedded nested",
            note(format!(
                "{}{}",
                "{{\nclass A\nnote as N\n".repeat(200),
                "end note\n}}\n".repeat(200)
            )),
        ),
        ("embedded many", note(inner("salt", "{ a }").repeat(4_000))),
        ("embedded big ones", note(gantt.repeat(1_000))),
        (
            "embedded in every note",
            uml(numbered(3_000, |n| {
                format!("class A{n}\nnote right\n{gantt}end note")
            })),
        ),
        (
            "embedded in every row",
            block(
                "mindmap",
                format!("* a\n{}", format!("**:x\n{gantt};\n").repeat(3_000)),
            ),
        ),
        (
            "embedded in tables",
            note(format!("|a|{}|\n", "{{salt\\n{ a }\\n}}|".repeat(3_000))),
        ),
        (
            "embedded in one line",
            uml(format!("A -> B : {}", "\\n{{\\nA->B\\n}}\\n".repeat(3_000))),
        ),
        (
            "embedded in messages",
            uml("A -> B : x\\n{{\\nA->B\\n}}\n".repeat(4_000)),
        ),
        (
            "mixed separators",
            uml(format!("A -> B : {}", "\\n{{ ".repeat(10_000))),
        ),
        ("unclosed icons", note("<&".repeat(30_000) + "\n")),
        ("escapes", note("~".repeat(60_000) + "\n")),
        ("urls", note("http://".repeat(9_000) + "\n")),
        (
            "unicode openings",
            note("{{é\n<U+D800><U+FFFFFFFF>&#99999999;\n".repeat(2_000)),
        ),
        (
            "images",
            note(format!(
                "<img:data:image/png;base64,{}>\n",
                "A".repeat(60_000)
            )),
        ),
        ("latex", block("latex", "\\frac{".repeat(40_000))),
        ("math rows", block("math", "x\n".repeat(60_000))),
        (
            "dot block",
            block(
                "dot",
                format!(
                    "digraph {{\n{}}}",
                    numbered(4_000, |n| format!("a{n} -> a{}", n + 1))
                ),
            ),
        ),
    ]
}

fn flow_cases() -> Vec<Case> {
    let deep = |open: &str, close: &str, count: usize| {
        uml(format!(
            "start\n{}:x;\n{}",
            open.repeat(count),
            close.repeat(count)
        ))
    };
    vec![
        ("activity ifs", deep("if (a) then (b)\n", "endif\n", 10_000)),
        (
            "activity ifs at the limit",
            deep("if (a) then (b)\n:y;\nelse (c)\n", "endif\n", 60),
        ),
        ("activity forks", deep("fork\n", "end fork\n", 10_000)),
        (
            "activity loops at the limit",
            deep("while (a)\n:y;\n", "endwhile\n", 60),
        ),
        (
            "activity repeats at the limit",
            deep("repeat\n:y;\n", "repeat while (a)\n", 60),
        ),
        ("activity partitions", deep("partition a {\n", "}\n", 60)),
        (
            "activity steps",
            uml(format!("start\n{}", ":x;\n".repeat(9_000))),
        ),
        (
            "activity branches",
            uml(format!(
                "if (a) then (b)\n{}endif",
                "elseif (c) then (d)\n:x;\n".repeat(4_000)
            )),
        ),
        (
            "activity wide fork",
            uml(format!(
                "fork\n{}:x;\nend fork",
                ":x;\nfork again\n".repeat(4_000)
            )),
        ),
        (
            "activity lanes",
            uml(numbered(3_000, |n| format!("|L{n}|\n:x;"))),
        ),
        (
            "activity switch",
            uml(format!(
                "switch (a)\n{}endswitch",
                "case (b)\n:x;\n".repeat(4_000)
            )),
        ),
        (
            "sequence participants",
            uml(numbered(9_000, |n| format!("participant P{n}"))),
        ),
        ("sequence messages", uml("A -> B : x\n".repeat(9_000))),
        (
            "sequence groups",
            uml("group a\n".repeat(20_000) + "A -> B"),
        ),
        (
            "sequence groups at the limit",
            uml("group a\nA -> B\n".repeat(60) + &"end\n".repeat(60)),
        ),
        (
            "sequence activations",
            uml(format!("A -> B\n{}", "activate B\n".repeat(9_000))),
        ),
        (
            "sequence far messages",
            uml(numbered(3_000, |n| format!("P0 -> P{} : x", n + 1))),
        ),
        (
            "sequence notes over all",
            uml(numbered(400, |n| format!("P{n} -> P{}", n + 1))
                + &"note over P0, P400 : x\n".repeat(4_000)),
        ),
        (
            "sequence spaces",
            uml("A -> B\n|||\n||999999999999||\n...x...\n"),
        ),
        (
            "sequence numbers",
            uml(
                "autonumber 99999999999999999999 99999999999999999999 \"<b>[000]\"\nA -> B\nA -> B",
            ),
        ),
        (
            "sequence dividers",
            uml("A -> B\n".to_owned() + &"== x ==\n".repeat(9_000)),
        ),
    ]
}

/// Pictures that are small in the source and large when drawn.
fn picture_cases() -> Vec<Case> {
    // The head of a PNG file of 2048 by 2048 pixels.
    let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAACAAAAAgACAIAAAA=";
    let classes = |line: &str| uml(numbered(1_000, |n| format!("class \"{line} {n}\" as A{n}")));
    let sprite = |body: String| {
        uml(format!(
            "sprite $a {body}\n{}",
            numbered(1_500, |n| format!("class \"<$a> {n}\" as A{n}"))
        ))
    };
    let svg = |inside: String| format!("<svg viewBox=\"0 0 2048 2048\">{inside}</svg>");
    vec![
        ("large images", classes(&format!("<img:{png}>"))),
        ("large image sprite", sprite(png.to_owned())),
        (
            "svg sprite",
            sprite(svg("<path d=\"M0 0L9 9\"/>".repeat(2_000))),
        ),
        ("deep svg sprite", sprite(svg("<g>".repeat(60_000)))),
        (
            "svg entities",
            sprite(format!(
                "<!DOCTYPE a [<!ENTITY b \"{}\">]>{}",
                "&b;".repeat(9_000),
                svg("&b;".repeat(9_000))
            )),
        ),
        (
            "color sprite",
            sprite(format!(
                "[2048x100/color] {{\n{}}}",
                format!("{}\n", "zz".repeat(900)).repeat(100)
            )),
        ),
        (
            "grey sprite",
            sprite(format!(
                "[1024x200/16] {{\n{}}}",
                format!("{}\n", "0F".repeat(500)).repeat(200)
            )),
        ),
        (
            "packed sprite",
            sprite(format!("[99999999x99999999/16z] {}", "z".repeat(90_000))),
        ),
        (
            "sprites",
            uml(
                numbered(5_000, |n| format!("sprite $s{n} [2x2/16] {{\n0F\nF0\n}}"))
                    + "class \"<$s1>\" as A",
            ),
        ),
        (
            "scaled icon",
            uml("class \"<&heart*1e300> <&heart,scale=99999999> <&heart*NaN>\" as A"),
        ),
        (
            "link openings",
            uml(format!("class \"{}\" as A", "[[".repeat(50_000))),
        ),
        (
            "links",
            uml(numbered(3_000, |n| {
                format!("class A{n} [[http://a.test{{{}}} b]]", "x".repeat(40))
            })),
        ),
    ]
}

/// Enough parts to be slow, and few enough to be drawn.
fn many_parts_cases() -> Vec<Case> {
    let closed = "Project starts 2020-01-01\n".to_owned()
        + &[
            "monday",
            "tuesday",
            "wednesday",
            "thursday",
            "friday",
            "saturday",
            "sunday",
        ]
        .map(|day| format!("{day} are closed\n"))
        .concat();
    vec![
        (
            "gantt closed tasks",
            block(
                "gantt",
                closed + &numbered(4_000, |n| format!("[T{n}] requires 3 days")),
            ),
        ),
        (
            "timing note openings",
            block(
                "uml",
                "robust \"a\" as A\n".to_owned() + &"note top of A\n".repeat(12_000),
            ),
        ),
        (
            "chen deep attributes",
            block(
                "chen",
                "entity E {\n".to_owned()
                    + &numbered(59, |n| {
                        format!("\"{}\" as a{n}{} {{", "e".repeat(900), "a".repeat(900))
                    })
                    + &"}\n".repeat(60),
            ),
        ),
        ("formula lines", block("math", "x\n".repeat(20_000))),
    ]
}
