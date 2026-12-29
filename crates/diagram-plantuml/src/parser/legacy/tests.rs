use super::{parse_line, syntax::*};
use crate::{RenderOptions, budget::Budget, graphs::Side};

fn parse(line: &str) -> Option<Step> {
    let mut budget = Budget::new(&RenderOptions::default());
    parse_line(line, &mut budget).unwrap()
}

fn activity(code: &str, title: &str) -> Place {
    Place::Activity {
        code: code.to_owned(),
        title: title.to_owned(),
    }
}

#[test]
fn should_read_the_ends_of_arrows() {
    for (line, expected) in [
        ("(*) --> \"go on\"", activity("go on", "go on")),
        ("--> \"go on\" as g", activity("g", "go on")),
        ("--> close(file)", activity("close(file)", "close(file)")),
        ("\"a\" --> ===b1===", Place::Bar("b1".to_owned())),
        ("a -right-> (*)", Place::Round(String::new())),
        ("--> \"one\ntwo\"", activity("one\ntwo", "one\ntwo")),
    ] {
        // when
        let step = parse(line);
        // then
        let Some(Step::Link { to, .. }) = step else {
            panic!("{line}: {step:?}");
        };
        assert_eq!(to.place, expected, "{line}");
    }
}

#[test]
fn should_read_arrows_with_labels_and_styles() {
    for (line, shaft, length, direction, label) in [
        ("--> a", Shaft::Solid, 2, None, None),
        (
            "-up->[yes] a",
            Shaft::Solid,
            2,
            Some(Direction::Up),
            Some("yes"),
        ),
        ("-> [ =1] a", Shaft::Solid, 1, None, Some(" =1")),
        ("..> a", Shaft::Dotted, 2, None, None),
    ] {
        // when
        let step = parse(line);
        // then
        let Some(Step::Link { arrow, .. }) = step else {
            panic!("{line}: {step:?}");
        };
        assert_eq!((arrow.shaft, arrow.length), (shaft, length), "{line}");
        assert_eq!(arrow.direction, direction, "{line}");
        assert_eq!(arrow.label.as_deref(), label, "{line}");
    }
}

#[test]
fn should_read_conditions_with_and_without_quotes() {
    for line in ["if \"done?\" then", "if done? then", "if \"done?\""] {
        // when
        let step = parse(line);
        // then
        let Some(Step::If { test, .. }) = step else {
            panic!("{line}: {step:?}");
        };
        assert_eq!(test, "done?", "{line}");
    }
}

#[test]
fn should_read_notes_with_and_without_their_text() {
    for (line, expected) in [("note left: hi", Some("hi")), ("note left", None)] {
        // when
        let step = parse(line);
        // then
        let Some(Step::Note { subject, text, .. }) = step else {
            panic!("{line}: {step:?}");
        };
        assert_eq!(subject, Subject::Last(Side::Left), "{line}");
        assert_eq!(text.as_deref(), expected, "{line}");
    }
}

#[test]
fn should_not_understand_other_lines() {
    for line in ["wobble wobble", ":action;", "class A {"] {
        // when
        let step = parse(line);
        // then
        assert_eq!(step, None, "{line}");
    }
}
