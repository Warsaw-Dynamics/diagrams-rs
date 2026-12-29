use super::{gather, parse_line, syntax::*};
use crate::{RenderOptions, budget::Budget, parser::statements::Row};

fn parse(line: &str) -> Option<Core> {
    let mut budget = Budget::new(&RenderOptions::default());
    parse_line(line, &mut budget).unwrap().map(|line| line.core)
}

fn text(text: &str) -> Option<String> {
    Some(text.to_owned())
}

#[test]
fn should_read_conditions_with_every_label() {
    for (line, value, then) in [
        ("if (a?) then (yes)", None, text("yes")),
        ("if (a?) then", None, None),
        ("if (a?) is (b) then (yes)", text("b"), text("yes")),
        ("if (a?) equals (b) then", text("b"), None),
    ] {
        // given
        let asked = Asked {
            test: text("a?"),
            value,
            then,
        };
        // when
        let core = parse(line);
        // then
        assert_eq!(core, Some(Core::If(asked)), "{line}");
    }
}

#[test]
fn should_read_colours_before_actions_and_conditions() {
    // given
    let mut budget = Budget::new(&RenderOptions::default());
    for line in ["#red:act;", "#red:if (a?) then (yes)"] {
        // when
        let read = parse_line(line, &mut budget).unwrap().unwrap();
        // then
        assert!(matches!(read.lead[..], [Extra::Color(_)]), "{line}");
    }
}

#[test]
fn should_read_words_with_and_without_a_gap() {
    for (line, expected) in [
        ("end if", Core::EndIf),
        ("endif", Core::EndIf),
        ("fork again", Core::ForkAgain),
        ("end split", Core::EndSplit),
        ("detach", Core::Kill),
        ("(A)", Core::Spot("A".to_owned())),
        ("goto there", Core::Goto("there".to_owned())),
    ] {
        // when
        let core = parse(line);
        // then
        assert_eq!(core, Some(expected), "{line}");
    }
}

#[test]
fn should_not_understand_other_lines() {
    for line in ["wobble wobble", "A -> B : hi", "class A"] {
        // when
        let core = parse(line);
        // then
        assert_eq!(core, None, "{line}");
    }
}

#[test]
fn should_gather_the_lines_of_one_statement() {
    for (lines, expected) in [
        (&[":one", "two;", "stop"][..], 2),
        (&["if (one", "two) then (yes)", "stop"], 2),
        (&[":never closed", "stop"], 1),
        (&["stop", ":one;"], 1),
    ] {
        // given
        let rows: Vec<_> = lines.iter().map(|text| row(text)).collect();
        // when
        let (_, used) = gather(&rows);
        // then
        assert_eq!(used, expected, "{lines:?}");
    }
}

#[test]
fn should_keep_the_blanks_inside_conditions() {
    // given
    let blank = |text: &str, indent: &str, tail: &str| Row {
        indent: indent.into(),
        tail: tail.into(),
        ..row(text)
    };
    let rows = [
        blank("if (one", "  ", " "),
        blank("two) then (yes)", "   ", ""),
    ];
    // when
    let (text, _) = gather(&rows);
    // then
    assert_eq!(text, "if (one \n   two) then (yes)");
}

fn row(text: &str) -> Row {
    Row {
        tail: String::new(),
        text: text.to_owned(),
        indent: String::new(),
        span: 0..text.len(),
    }
}
