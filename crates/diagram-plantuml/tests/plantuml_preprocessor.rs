//! PlantUML's preprocessor seen from outside: what a diagram shows after variables, macros and includes.
use diagram_plantuml::{
    BundledLibraries, IncludeRequest, IncludeResolver, IncludedSource, Includes, RenderError,
    RenderOptions, RenderedScene, list_diagrams, render_scene, scene::Shape,
};
use std::sync::Arc;

fn options() -> RenderOptions {
    RenderOptions::default()
}

fn draw(body: &str) -> Result<RenderedScene, RenderError> {
    render_scene(&format!("@startuml\n{body}\n@enduml"), &options())
}

/// The labels of the messages, in order.
fn messages(scene: &RenderedScene) -> Vec<String> {
    let elements = scene.scene.elements.iter();
    elements
        .filter(|element| element.kind == "message")
        .map(|element| {
            let runs = element.shapes.iter().filter_map(|shape| match shape {
                Shape::Text(run) => Some(run.text.as_str()),
                _ => None,
            });
            runs.collect()
        })
        .collect()
}

/// What each `A -> B : …` line of `body` says.
fn say(body: &str) -> Vec<String> {
    messages(&draw(body).unwrap_or_else(|error| panic!("{body}: {error}")))
}

struct Files(&'static [(&'static str, &'static str)]);

impl IncludeResolver for Files {
    fn resolve(&self, request: &IncludeRequest<'_>) -> Result<IncludedSource, String> {
        let found = self.0.iter().find(|(name, _)| *name == request.path);
        found
            .map(|(name, text)| IncludedSource {
                name: (*name).into(),
                text: (*text).into(),
            })
            .ok_or_else(|| "no such file".into())
    }
}

fn draw_with(files: &'static [(&'static str, &'static str)], body: &str) -> RenderedScene {
    let options = RenderOptions {
        includes: Includes::Host(Arc::new(Files(files))),
        ..options()
    };
    render_scene(&format!("@startuml\n{body}\n@enduml"), &options)
        .unwrap_or_else(|error| panic!("{body}: {error}"))
}

fn has_diagnostic(scene: &RenderedScene, parts: &[&str]) -> bool {
    let mut texts = scene.diagnostics.iter();
    texts.any(|text| parts.iter().all(|part| text.contains(part)))
}

#[test]
fn should_compute_variables_and_expressions() {
    for (body, expected) in [
        ("!$a = 1 + 2 * 3\nA -> B : $a", "7"),
        ("!$a = \"x\" + 1\nA -> B : $a", "x1"),
        ("!$a = 1\n!$a ?= 2\n!$b ?= 3\nA -> B : $a$b", "13"),
        ("!$a = 1\n!$a += 2\nA -> B : $a", "3"),
        ("!$a = (1 + 2) * 3 - 4 / 2\nA -> B : $a", "7"),
        ("!a = 5\nA -> B : a", "5"),
        ("!$a = 1 < 2 && 3 >= 3\nA -> B : $a", "1"),
        ("!global $a = \"g\"\nA -> B : $a", "g"),
        (
            "!$a = {\"n\": [1, {\"k\": \"v\"}]}\nA -> B : $a.n[1].k",
            "v",
        ),
        ("!$a = \"b\"\nA -> B : x$a##y", "xby"),
        ("A -> B : %upper(\"up\")", "UP"),
    ] {
        // when
        let said = say(body);
        // then
        assert_eq!(said, [expected], "{body}");
    }
}

#[test]
fn should_follow_conditions() {
    for (body, expected) in [
        (
            "!if 1 == 2\nA -> B : a\n!elseif 2 == 2\nA -> B : b\n!else\nA -> B : c\n!endif",
            "b",
        ),
        (
            "!define F\n!ifdef F\nA -> B : yes\n!else\nA -> B : no\n!endif",
            "yes",
        ),
        ("!ifndef F\nA -> B : yes\n!endif", "yes"),
        (
            "!define F\n!undef F\n!ifdef F\nA -> B : a\n!else\nA -> B : b\n!endif",
            "b",
        ),
        (
            "!if (1 == 1) && !(2 == 3)\n!if 0\nA -> B : a\n!else\nA -> B : b\n!endif\n!endif",
            "b",
        ),
        (
            "!$v = \"x\"\n!if $v == \"x\"\nA -> B : same\n!endif",
            "same",
        ),
        ("!if %not(%false())\nA -> B : t\n!endif", "t"),
    ] {
        // when
        let said = say(body);
        // then
        assert_eq!(said, [expected], "{body}");
    }
}

#[test]
fn should_repeat_lines_in_loops() {
    // given
    let counted = "!$i = 0\n!while $i < 3\nA -> B : $i\n!$i = $i + 1\n!endwhile";
    let listed = "!foreach $x in [\"p\", \"q\"]\nA -> B : $x\n!endfor";
    // when
    let said = [say(counted), say(listed)];
    // then
    assert_eq!(said[0], ["0", "1", "2"]);
    assert_eq!(said[1], ["p", "q"]);
}

#[test]
fn should_bring_lines_with_a_value_that_is_all_of_its_line() {
    // given
    let value = "!$a = {\"k\": \"A -> B : one\\nA -> B : two\"}";
    // when
    let said = say(&format!("{value}\n$a.k"));
    // then
    assert_eq!(said, ["one", "two"]);
}

#[test]
fn should_call_functions_and_procedures() {
    for (body, expected) in [
        (
            "!function $twice($n) !return $n + $n\nA -> B : $twice(4)",
            "8",
        ),
        (
            "!function $max($a, $b = 5)\n!if $a > $b\n!return $a\n!endif\n!return $b\n!endfunction\nA -> B : $max(3) $max(9, 2)",
            "5 9",
        ),
        (
            "!procedure $msg($from, $text = \"none\", $to = \"B\")\n$from -> $to : $text\n!endprocedure\n$msg(A, $to = \"C\", $text = \"kw\")",
            "kw",
        ),
        (
            "!unquoted procedure SAY($t)\nA -> B : $t\n!endprocedure\nSAY(plain words)",
            "plain words",
        ),
        (
            "!define GREET(who) hello who\nA -> B : GREET(Bob)",
            "hello Bob",
        ),
        (
            "!definelong MSG(x)\nA -> B : x\n!enddefinelong\nMSG(long)",
            "long",
        ),
        (
            "!function $f($x) !return \"<\" + $x + \">\"\nA -> B : %call_user_func(\"$f\", \"q\")",
            "<q>",
        ),
        (
            "!procedure $p($x)\nA -> B : $x\n!endprocedure\n%invoke_procedure(\"$p\", \"named\")",
            "named",
        ),
        (
            "!$v = \"out\"\n!function $f()\n!local $v = \"in\"\n!return $v\n!endfunction\nA -> B : $f() $v",
            "in out",
        ),
        (
            "!function $fact($n)\n!if $n <= 1\n!return 1\n!endif\n!return $n * $fact($n - 1)\n!endfunction\nA -> B : $fact(5)",
            "120",
        ),
    ] {
        // when
        let said = say(body);
        // then
        assert_eq!(said, [expected], "{body}");
    }
}

#[test]
fn should_set_variables_of_the_whole_diagram_from_a_function() {
    // given
    let body = "!function $mark($name)\n%set_variable_value(\"$\" + $name, \"on\")\n!return \"\"\n\
        !endfunction\n!$seen = \"off\"\n$mark(\"seen\")\nA -> B : $seen";
    // when
    let said = say(body);
    // then
    assert_eq!(said, ["on"]);
}

#[test]
fn should_answer_built_in_functions_without_asking_the_system() {
    for (call, expected) in [
        ("%strlen(\"four\")", "4"),
        ("%substr(\"abcdef\", 2, 3)", "cde"),
        ("%strpos(\"abc\", \"c\")", "2"),
        ("%lower(\"AB\")", "ab"),
        ("%intval(\"12\") + 1", "13"),
        ("%string(5)", "5"),
        ("%chr(65)", "A"),
        ("%dec2hex(255)", "ff"),
        ("%hex2dec(\"ff\")", "255"),
        ("%mod(7, 4)", "3"),
        ("%boolval(\"true\")", "1"),
        ("%size([1, 2, 3])", "3"),
        ("%splitstr(\"a~b\", \"~\")[1]", "b"),
        ("%splitstr_regex(\"1.2beta3\", \"((\\.|beta))\")[2]", "3"),
        ("%splitstr_regex(\"AbcDefGhi\", \"(?=[A-Z])\")[1]", "Def"),
        ("%darken(\"#808080\", 50)", "#404040"),
        ("%is_dark(\"#000000\")", "1"),
        ("%lighten(\"red\", 0)", "#FF0000"),
        ("%darken(\"NOT_DEFINED\", 10)", "NOT_DEFINED"),
        ("%get_json_type([1])", "array"),
        ("%feature(\"theme\")", "1"),
        ("%date(\"yyyy-MM-dd\") + \"none\"", "none"),
        ("%getenv(\"HOME\") + \"none\"", "none"),
        ("%file_exists(\"/etc/passwd\")", "0"),
        ("%filename() + \"none\"", "none"),
    ] {
        // when
        // At the start of a line '#' would begin a list.
        let escape = if expected.starts_with('#') { "~" } else { "" };
        let said = say(&format!("!$v = {call}\nA -> B : {escape}$v"));
        // then
        assert_eq!(said, [expected], "{call}");
    }
}

#[test]
fn should_take_the_date_from_the_options() {
    // given
    let options = RenderOptions {
        now: Some(1_700_000_000),
        ..options()
    };
    let source = "@startuml\n!$d = %date(\"yyyy-MM-dd HH:mm\")\nA -> B : $d\n@enduml";
    // when
    let scene = render_scene(source, &options).unwrap();
    // then
    assert_eq!(messages(&scene), ["2023-11-14 22:13"]);
}

#[test]
fn should_skip_comments_logs_and_text_after_exit() {
    // given
    let body = "' comment\n/' block\nA -> B : hidden\n'/\n!log hello\n!dump_memory\n!assert 1 == 1 : \"fine\"\nA -> B : on\\\ne\n!exit\nA -> B : two";
    // when
    let said = say(body);
    // then
    assert_eq!(said, ["one"]);
}

#[test]
fn should_fail_at_the_line_that_is_wrong() {
    for (body, parts) in [
        (
            "A -> B\n!assert 1 == 2 : \"numbers\"",
            ["line 3", "numbers"],
        ),
        ("!foreach $x of 3\nA -> B", ["line 2", "foreach"]),
        (
            "!while 1 == 1\n!$i = 1\n!endwhile\nA -> B",
            ["line ", "work units"],
        ),
        (
            "!function $f($n)\n!return $f($n)\n!endfunction\n!$x = $f(1)\nA -> B",
            ["line ", "deep"],
        ),
    ] {
        // when
        let error = draw(body).unwrap_err().to_string();
        // then
        for part in parts {
            assert!(error.contains(part), "{body}: {error}");
        }
    }
}

#[test]
fn should_include_files_and_parts_of_them() {
    // given
    let files = &[
        ("all.puml", "@startuml\n!$from = \"all\"\n@enduml"),
        (
            "many.puml",
            "@startuml\n!$n = 0\n@enduml\n@startuml(id=second)\n!$n = 2\n@enduml",
        ),
        (
            "subs.puml",
            "!$no = 1\n!startsub ONE\n!$one = \"sub\"\n!endsub\n",
        ),
        ("say.puml", "A -> B : said"),
    ];
    for (body, expected) in [
        ("!include all.puml\nA -> B : $from", vec!["all"]),
        ("!include many.puml!1\nA -> B : $n", vec!["2"]),
        ("!include many.puml!second\nA -> B : $n", vec!["2"]),
        ("!includesub subs.puml!ONE\nA -> B : $one", vec!["sub"]),
        (
            "!include_many say.puml\n!include_many say.puml",
            vec!["said", "said"],
        ),
        ("!include say.puml", vec!["said"]),
    ] {
        // when
        let scene = draw_with(files, body);
        // then
        assert_eq!(messages(&scene), expected, "{body}");
    }
}

#[test]
fn should_go_on_without_missing_files_and_cycles() {
    // given
    let files = &[
        ("a.puml", "!include b.puml\nA -> B : a"),
        ("b.puml", "!include a.puml\nA -> B : b"),
    ];
    // when
    let missing = draw_with(files, "!include gone.puml\nMacro(x)\nA -> B : here");
    let cycle = draw_with(files, "!include a.puml");
    // then
    assert_eq!(messages(&missing), ["here"]);
    assert!(has_diagnostic(
        &missing,
        &["line 2", "gone.puml", "no such file"]
    ));
    assert!(has_diagnostic(&missing, &["line 3", "Macro(x)"]));
    assert_eq!(messages(&cycle), ["b", "a"]);
    let unknown = draw("!$a = %unheard()\nA -> B").unwrap();
    assert!(has_diagnostic(&unknown, &["line 2", "%unheard"]));
}

#[test]
fn should_name_the_included_file_in_errors() {
    // given
    let options = RenderOptions {
        includes: Includes::Host(Arc::new(Files(&[(
            "lib/part.puml",
            "A -> B : fine\n!assert 1 == 2",
        )]))),
        ..options()
    };
    // when
    let error = render_scene("@startuml\n!include lib/part.puml\n@enduml", &options).unwrap_err();
    // then
    let error = error.to_string();
    assert!(error.contains("line 2 of lib/part.puml"), "{error}");
}

#[test]
fn should_read_the_bundled_c4_library() {
    // given
    let options = RenderOptions {
        includes: Includes::Host(Arc::new(BundledLibraries::default())),
        ..options()
    };
    for path in [
        "<C4/C4_Context>",
        "https://raw.githubusercontent.com/plantuml-stdlib/C4-PlantUML/master/C4_Context.puml",
        "../lib/C4_Context.puml",
    ] {
        let source = format!(
            "@startuml\n!include {path}\n!$has = %function_exists(\"Person\")\nA -> B : $has\n@enduml"
        );
        // when
        let scene = render_scene(&source, &options).unwrap();
        // then
        assert_eq!(messages(&scene), ["1"], "{path}");
    }
}

#[test]
fn should_choose_and_list_the_diagrams_of_a_file() {
    // given
    let source = "\u{feff}notes\r\n@startuml first\r\nA -> B : 1\r\n@enduml\r\ntext\r\n  @startuml(id=second)\r\nA -> B : 2";
    // when
    let listed = list_diagrams(source);
    let scenes = [0, 1].map(|diagram| {
        let options = RenderOptions {
            diagram,
            ..options()
        };
        messages(&render_scene(source, &options).unwrap())
    });
    // then
    let names: Vec<_> = listed
        .iter()
        .map(|info| (info.name.as_deref(), info.kind.as_str(), info.line))
        .collect();
    assert_eq!(
        names,
        [(Some("first"), "uml", 2), (Some("second"), "uml", 6)]
    );
    assert_eq!(scenes, [["1"], ["2"]]);
}

#[test]
fn should_survive_hostile_nesting_and_growth() {
    // given
    let deep = |open: &str, close: &str| format!("{}{}", open.repeat(20_000), close.repeat(20_000));
    let doubling = "!$x = \"abcdefgh\"\n!while 1\n!$x = $x + $x\n!endwhile\n";
    let sources = [
        format!("!$a = {}\nA -> B", deep("(", ")")),
        format!("!$a = {}\nA -> B", deep("[", "]")),
        format!("!$a = {}1\nA -> B", "!".repeat(20_000)),
        format!("{}A -> B", deep("!if 1\n", "!endif\n")),
        format!("<style>\n{}</style>\nA -> B", deep("a {\n", "}\n")),
        format!("skinparam a {{\n{}}}\nA -> B", deep("b {\n", "}\n")),
        "!define A A A\n!define B A B\nA -> B : B".to_owned(),
        "!procedure $p()\n$p()\n$p()\n!endprocedure\n$p()\nA -> B".to_owned(),
        format!("{doubling}A -> B"),
    ];
    for source in sources {
        // when
        let result = draw(&source);
        // then
        if let Err(error) = result {
            assert!(!error.to_string().is_empty());
        }
    }
}

#[test]
fn should_set_variables_by_name_for_the_whole_document() {
    // given
    let body = "!procedure $keep($name, $value)\n%set_variable_value(\"$\" + $name, $value)\n!endprocedure\n$keep(\"kept\", \"later\")\nA -> B : $kept";
    // when
    let said = say(body);
    // then
    assert_eq!(said, ["later"]);
}

/// What an error or the diagnostics of a source say about a line nobody understands.
fn complain(source: &str, options: &RenderOptions) -> String {
    match render_scene(source, options) {
        Ok(drawn) => drawn.diagnostics.join("\n"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn should_name_the_written_line_with_and_without_a_start_line() {
    for good in [
        "a -> b",
        "a -> b\na -> b\na -> b",
        "class A\nclass B",
        "[*] --> S\nS --> T",
        "start\n:one;\n:two;\nstop",
        "(*) --> one\n--> two\n--> three\n--> four\n--> five\n--> (*)",
        "robust A\n@0\nA is x",
        "title first\n\nskinparam monochrome true\na -> b\na -> b",
    ] {
        // given
        let body = format!("{good}\nthis is no diagram {{{{{{");
        let line = body.lines().count();
        for (before, source) in [
            (0, body.clone()),
            (1, format!("@startuml\n{body}\n@enduml")),
        ] {
            // when
            let complaint = complain(&source, &options());
            // then
            let expected = format!("PlantUML at line {}", line + before);
            assert!(complaint.contains(&expected), "{source}\n{complaint}");
        }
    }
}

#[test]
fn should_name_the_line_of_an_included_file_once() {
    for good in ["a -> b", "a -> b\na -> b\na -> b", "class A\nclass B"] {
        // given
        let text: &'static str = format!("{good}\nthis is no diagram {{{{{{").leak();
        let files: &'static [(&str, &str)] = vec![("part.puml", text)].leak();
        let options = RenderOptions {
            includes: Includes::Host(Arc::new(Files(files))),
            ..options()
        };
        let expected = format!("PlantUML at line {} of part.puml", text.lines().count());
        // when
        let complaint = complain("!$a = 1\n!$b = 2\n!include part.puml", &options);
        // then
        assert!(complaint.contains(&expected), "{good}\n{complaint}");
    }
}
