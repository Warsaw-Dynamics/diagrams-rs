//! What surrounds a diagram or changes its look: hand drawing, titles, images and scales.
use super::{Language, dot, families::block, numbered, uml};

type Case = (&'static str, (Language, String));

pub fn cases() -> Vec<Case> {
    [
        handwritten_cases(),
        chrome_cases(),
        image_cases(),
        mixed_cases(),
    ]
    .concat()
}

/// The hand jiggles every line in steps of a few pixels.
fn handwritten_cases() -> Vec<Case> {
    let shaky = |body: String| uml(format!("!option handwritten true\n{body}"));
    vec![
        (
            "handwritten classes",
            shaky(numbered(3_000, |n| format!("class A{n}\nA0 --> A{n}"))),
        ),
        (
            "handwritten padding",
            shaky("skinparam padding 99999999\nclass A\nA --> A".into()),
        ),
        (
            "handwritten wide text",
            shaky(format!("class \"{}\" as A", "x".repeat(60_000))),
        ),
        (
            "handwritten circles",
            shaky(format!("usecase \"{}\" as A", "x\\n".repeat(9_000))),
        ),
        (
            "handwritten life lines",
            shaky("A -> B : x\n||90000||\n".repeat(200)),
        ),
        (
            "handwritten messages",
            shaky("A -> B : x\nnote left : y\n".repeat(4_000)),
        ),
        (
            "handwritten clouds",
            shaky(numbered(1_500, |n| {
                format!("cloud C{n} {{\ndatabase D{n}\n}}")
            })),
        ),
        (
            "handwritten activity",
            shaky(format!(
                "start\n{}",
                "if (a) then (b)\n:x;\nendif\n".repeat(1_500)
            )),
        ),
        (
            "handwritten sizes",
            shaky(
                "<style>\nelement { MinimumWidth 1e9\nRoundCorner 1e9\n}\n</style>\nclass A".into(),
            ),
        ),
        (
            "handwritten scale",
            shaky("scale 1e9\nclass A\nA -> A".into()),
        ),
        (
            "handwritten gantt",
            block(
                "gantt",
                format!(
                    "!option handwritten true\n{}",
                    numbered(3_000, |n| format!("[T{n}] requires 300 days"))
                ),
            ),
        ),
    ]
}

fn chrome_cases() -> Vec<Case> {
    let around = |kind: &str, text: String| uml(format!("{kind}\n{text}end {kind}\nclass A"));
    let table = format!("|{}\n", "a|".repeat(200)).repeat(400);
    vec![
        ("long title", around("title", "x\n".repeat(60_000))),
        ("long legend", around("legend", table.clone())),
        ("long header", around("header", table)),
        ("many titles", uml("title x\n".repeat(60_000) + "class A")),
        (
            "title of trees",
            around("title", numbered(9_000, |n| " ".repeat(n % 90) + "|_ x")),
        ),
        (
            "nested titles",
            around("title", "{{\ntitle\n".repeat(9_000)),
        ),
        (
            "wide main frame",
            uml(format!("mainframe {}\nclass A", "x".repeat(60_000))),
        ),
        (
            "title margins",
            uml(
                "<style>\ntitle { Margin 1e300\nPadding 1e300\nLineThickness 1e300\n}\n</style>\ntitle x\nclass A",
            ),
        ),
        (
            "numbers that are none",
            uml(
                "<style>\nelement { Margin NaN\nPadding -1e9\nFontSize -5\nRoundCorner inf\n}\n</style>\ntitle x\nclass A",
            ),
        ),
        (
            "dpi",
            uml("skinparam dpi 99999999\nscale 99999999*99999999\nclass A"),
        ),
    ]
}

fn image_cases() -> Vec<Case> {
    let picture = |kind: &str, data: &str| format!("<img:data:image/{kind};base64,{data}>");
    let shown = |image: String| uml(format!("note as N\n{}end note", (image + "\n").repeat(500)));
    // The heads of files that promise 65535 by 65535 pixels.
    let gif = "R0lGODlh////////AAAALAAAAAD/////AAI=";
    let jpeg = "/9j/wAARCP/////wAwEiAAIRAQMRAf/Z";
    let png = "iVBORw0KGgoAAAANSUhEUgAA//8AAP//CAIAAAA=";
    let svg = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciPjxpbWFnZSBocmVmPSIvZXRjL3Bhc3N3ZCIvPjwvc3ZnPg==";
    vec![
        ("huge gif", shown(picture("gif", gif))),
        ("huge jpeg", shown(picture("jpeg", jpeg))),
        ("huge png", shown(picture("png", png))),
        ("svg with a file", shown(picture("svg+xml", svg))),
        ("image of the wrong kind", shown(picture("png", gif))),
        ("image scales", shown("<img:data:image/gif;base64,R0lGODlhAQABAAAALAAAAAABAAEAAAIBAAA={scale=1e300}>".into())),
        ("image paths", shown("<img:../../../../etc/passwd> <img:/etc/passwd> <img://host/share/a.png> <img:file:///etc/passwd>".into())),
        ("dot image paths", dot(numbered(2_000, |n| format!("a{n} [image=\"../../../../dev/zero\" imagescale=true]")))),
        ("dot images", dot(format!("a [image=\"data:image/png;base64,{png}\"]\nb [label=<<table><tr><td><img src=\"/dev/zero\"/></td></tr></table>>]"))),
        ("dot shape files", dot("a [shape=custom shapefile=\"/dev/zero\"]\nimagepath=\"/dev\"")),
    ]
}

fn mixed_cases() -> Vec<Case> {
    let kinds = [
        "uml", "salt", "json", "yaml", "gantt", "mindmap", "wbs", "ebnf", "regex", "chart", "chen",
        "nwdiag",
    ];
    let started = |body: &str| kinds.map(|kind| block(kind, body));
    let [
        uml_,
        salt,
        json,
        yaml,
        gantt,
        mindmap,
        wbs,
        ebnf,
        regex,
        chart,
        chen,
        nwdiag,
    ] = started("\u{0}\u{feff}\u{202e}\u{1f469}\u{200d}\u{1f467}");
    vec![
        ("odd characters in uml", uml_),
        ("odd characters in salt", salt),
        ("odd characters in json", json),
        ("odd characters in yaml", yaml),
        ("odd characters in gantt", gantt),
        ("odd characters in mindmap", mindmap),
        ("odd characters in wbs", wbs),
        ("odd characters in ebnf", ebnf),
        ("odd characters in regex", regex),
        ("odd characters in chart", chart),
        ("odd characters in chen", chen),
        ("odd characters in nwdiag", nwdiag),
        (
            "old activities",
            uml(numbered(3_000, |n| format!("\"a{n}\" --> \"a{}\"", n + 1))),
        ),
        (
            "old activity questions",
            uml(format!(
                "(*) --> \"a\"\n{}",
                "if \"b\" then\n--> \"c\"\n".repeat(3_000)
            )),
        ),
        (
            "state regions",
            uml(format!("state A {{\n{}}}", "state B\n--\n".repeat(3_000))),
        ),
        (
            "teoz",
            uml(format!(
                "!pragma teoz true\n{}",
                "A -> B : x\n& B -> A : y\n".repeat(4_000)
            )),
        ),
        (
            "teoz delays",
            uml(format!(
                "!pragma teoz true\n{}",
                numbered(3_000, |n| format!(
                    "{{a{n}}} A ->({n}) B\n{{a{n}}} <-> {{a0}} : z"
                ))
            )),
        ),
        (
            "monochrome",
            uml(format!(
                "skinparam monochrome reverse\n{}",
                numbered(3_000, |n| format!("class A{n} #red|green"))
            )),
        ),
        (
            "long style names",
            uml(format!(
                "<style>\n{}\n</style>\nclass A",
                "a{".repeat(60_000)
            )),
        ),
    ]
}
