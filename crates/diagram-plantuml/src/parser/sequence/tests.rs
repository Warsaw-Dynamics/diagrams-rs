use super::{parse_line, syntax::*};
use crate::{RenderOptions, budget::Budget, sequence::model::Body};

fn parse(line: &str) -> Option<Statement> {
    let mut budget = Budget::new(&RenderOptions::default());
    parse_line(line, &mut budget).unwrap()
}

fn parse_message(line: &str) -> MessageText {
    match parse(line) {
        Some(Statement::Message(message)) => *message,
        other => panic!("{line}: {other:?}"),
    }
}

#[test]
fn should_read_names_and_labels_in_both_orders() {
    for (line, code, label) in [
        ("participant Bob", "Bob", None),
        ("actor \"Big Bob\"", "Big Bob", None),
        ("actor \"Big Bob\" as B", "B", Some("Big Bob")),
        ("database B as \"Big Bob\"", "B", Some("Big Bob")),
        ("queue Bob as B #red", "B", Some("Bob")),
        ("entity Łódź.x_1", "Łódź.x_1", None),
    ] {
        // given
        let expected = label.map(str::to_owned);
        // when
        let statement = parse(line);
        // then
        let Some(Statement::Declare { name, .. }) = statement else {
            panic!("{line}: {statement:?}");
        };
        assert_eq!((name.code.as_str(), name.label), (code, expected), "{line}");
    }
}

#[test]
fn should_read_every_shape_of_arrow() {
    for (arrow, body) in [
        ("->", Body::Solid),
        ("-->", Body::Dashed),
        ("<-", Body::Solid),
        ("<->", Body::Solid),
        ("->>", Body::Solid),
        ("-\\", Body::Solid),
        ("//--", Body::Dashed),
        ("->o", Body::Solid),
        ("o\\\\--", Body::Dashed),
        ("->x", Body::Solid),
        ("-[#red]>", Body::Solid),
        ("-[#0000FF]->", Body::Dashed),
    ] {
        // given
        let line = format!("Alice {arrow} Bob : hello");
        // when
        let message = parse_message(&line);
        // then
        assert_eq!(message.arrow.body, body, "{line}");
        assert_eq!(message.to, EndText::Name(Name::plain("Bob".into())));
        assert_eq!(message.text, "hello", "{line}");
    }
}

#[test]
fn should_read_messages_from_and_to_the_outside() {
    for (line, from, to) in [
        ("[-> A", EndText::Left, None),
        (
            "A ->]",
            EndText::Name(Name::plain("A".into())),
            Some(EndText::Right),
        ),
        ("?-> A", EndText::Near, None),
        (
            "A ->?",
            EndText::Name(Name::plain("A".into())),
            Some(EndText::Near),
        ),
    ] {
        // given
        let to = to.unwrap_or(EndText::Name(Name::plain("A".into())));
        // when
        let message = parse_message(line);
        // then
        assert_eq!((message.from, message.to), (from, to), "{line}");
    }
}

#[test]
fn should_read_what_a_message_does_to_life() {
    use Shorthand::*;
    for (line, expected) in [
        ("A -> B ++ : x", &[Activate][..]),
        ("A -> B ++ #gold : x", &[Activate]),
        ("A --> B -- : x", &[Deactivate]),
        ("A -> B --++ : x", &[Deactivate, Activate]),
        ("A -> B ** : x", &[Create]),
        ("A -> B !! : x", &[Destroy]),
    ] {
        // given
        let text = "x";
        // when
        let message = parse_message(line);
        // then
        assert_eq!(message.shorthands, expected, "{line}");
        assert_eq!(message.text, text, "{line}");
    }
}

#[test]
fn should_read_numbering() {
    for (line, expected) in [
        (
            "autonumber 1.1.1 5 \"<b>[000]\"",
            Numbering::Start {
                start: Some("1.1.1".into()),
                step: Some(5),
                format: Some("<b>[000]".into()),
            },
        ),
        ("autonumber stop", Numbering::Stop),
        (
            "autonumber resume 10",
            Numbering::Resume {
                step: Some(10),
                format: None,
            },
        ),
        ("autonumber inc B", Numbering::Raise(Some('B'))),
    ] {
        // given
        let expected = Some(Statement::Number(expected));
        // when
        let statement = parse(line);
        // then
        assert_eq!(statement, expected, "{line}");
    }
}

#[test]
fn should_understand_the_rest_of_the_language() {
    for line in [
        "note left of Alice #aqua: text",
        "hnote over A, B : idle",
        "/ note over B : aligned",
        "note across: all",
        "rnote right",
        "ref over Alice, Bob : init",
        "alt#Gold #LightBlue Successful case",
        "else",
        "par2 thread",
        "partition Work",
        "== Repetition ==",
        "...5 minutes later...",
        "|||",
        "||45||",
        "newpage A title",
        "ignore newpage",
        "box \"Internal\" #LightBlue",
        "end box",
        "{start} Alice -> Bob : go",
        "{start} <-> {end} : some time",
        "return done",
        "activate A #FFBBBB",
        "hide footbox",
        "hide unlinked",
        "url of Alice is [[http://example.org]]",
    ] {
        // given
        let line = line.to_owned();
        // when
        let statement = parse(&line);
        // then
        assert!(statement.is_some(), "{line}");
    }
}

#[test]
fn should_leave_other_lines_alone() {
    for line in [
        "class A",
        "[*] --> Idle",
        "Class01 \"1\" *-- \"many\" Class02",
        ":action;",
        "unknown command",
    ] {
        // given
        let line = line.to_owned();
        // when
        let statement = parse(&line);
        // then
        assert_eq!(statement, None, "{line}");
    }
}
