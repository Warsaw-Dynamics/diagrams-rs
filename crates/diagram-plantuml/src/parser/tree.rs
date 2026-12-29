//! One statement of a mind map or a work breakdown structure.
//! Based on PlantUML MIT CommandMindMapPlus and others. Copyright 2009-2024 Arnaud Roques.
use crate::{
    kit::report::describe,
    tree::{
        lexer,
        syntax::{Family, Line},
    },
};

/// The node, link or direction in `statement`; the error says what is wrong with it.
pub(crate) fn parse(statement: &str, family: Family) -> Result<Line<'_>, String> {
    let tokens = lexer::split(statement, family);
    super::generated_tree::LineParser::new()
        .parse(tokens.into_iter().map(Ok::<_, String>))
        .map_err(|error| describe(statement, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::syntax::{Axis, Link, Node, Shape, Side};

    fn node(statement: &str) -> Node<'_> {
        match parse(statement, Family::Wbs) {
            Ok(Line::Node(node)) => node,
            other => panic!("{statement}: {other:?}"),
        }
    }

    #[test]
    fn should_read_every_form_of_a_node() {
        for (statement, marker, label, shape) in [
            ("* Root", "*", "Root", Shape::Box),
            ("  **_ Bare", "  **", "Bare", Shape::Bare),
            ("***_", "***", "", Shape::Pseudo),
            ("-- Left", "--", "Left", Shape::Box),
            ("0 Middle", "0", "Middle", Shape::Box),
            ("**<b>Bold</b>", "**", "<b>Bold</b>", Shape::Box),
            ("**:one\ntwo;", "**", "one\ntwo", Shape::Box),
            ("**:\none\ntwo;\n;", "**", "\none\ntwo;\n", Shape::Box),
            ("* a:b;", "*", "a:b;", Shape::Box),
        ] {
            // when
            let node = node(statement);
            // then
            let read = (node.marker, node.label.as_str(), node.shape);
            assert_eq!(read, (marker, label, shape), "{statement}");
        }
    }

    #[test]
    fn should_read_marks_in_any_order_and_stereotypes_after_the_text() {
        for (statement, label) in [
            ("**_<[#red](k) A <<x>> << y z >>", "A "),
            ("**(k)[#red]<_ A <<x>> << y z >>", "A "),
            ("**_<[#red] \"A\" as k <<x>><<y z>>", "A"),
        ] {
            // when
            let node = node(statement);
            // then
            assert_eq!(node.label, label, "{statement}");
            assert_eq!(node.shape, Shape::Bare);
            assert_eq!(node.side, Some(Side::Left));
            assert_eq!((node.color, node.code), (Some("#red"), Some("k")));
            assert_eq!(node.stereotypes, ["x", "y z"]);
        }
    }

    #[test]
    fn should_keep_unknown_marks_of_mind_maps_in_the_text() {
        for (statement, label, shape) in [
            ("**[#red]_ A", "A", Shape::Bare),
            ("**_[#red] A", "[#red] A", Shape::Bare),
            ("**< A", "< A", Shape::Box),
            ("**(k) A", "(k) A", Shape::Box),
        ] {
            // when
            let line = parse(statement, Family::Mindmap);
            // then
            let Ok(Line::Node(node)) = line else {
                panic!("{statement}: {line:?}")
            };
            assert_eq!(
                (node.label.as_str(), node.shape),
                (label, shape),
                "{statement}"
            );
        }
    }

    #[test]
    fn should_show_the_new_order_of_marks() {
        for (statement, order) in [
            ("**[#red](k)_> A", Some("'**_>[#red](k)'")),
            ("**_>[#red](k) A", None),
        ] {
            // when
            let warning = node(statement).warning;
            // then
            assert_eq!(warning.is_some(), order.is_some(), "{statement}");
            assert!(
                order.is_none_or(|order| warning.is_some_and(|text| text.ends_with(order))),
                "{statement}"
            );
        }
    }

    #[test]
    fn should_read_links_and_directions() {
        for (statement, expected) in [
            ("top to bottom direction", Line::Grow(Axis::Down)),
            ("left to right direction", Line::Grow(Axis::Across)),
            ("right to left direction", Line::Turn(Side::Left)),
            ("left side", Line::Turn(Side::Left)),
            ("the right side please", Line::Turn(Side::Right)),
            (
                "a ..> b_2 #blue <<x>> : text",
                Line::Link(Link {
                    from: "a",
                    to: "b_2",
                    color: Some("#blue"),
                    stereotypes: vec!["x"],
                }),
            ),
            (
                "a->b",
                Line::Link(Link {
                    from: "a",
                    to: "b",
                    color: None,
                    stereotypes: vec![],
                }),
            ),
        ] {
            // when
            let line = parse(statement, Family::Wbs);
            // then
            assert_eq!(line, Ok(expected), "{statement}");
        }
    }

    #[test]
    fn should_say_what_is_wrong() {
        for (statement, reason) in [
            ("some words", "not finished"),
            ("a -> ", "not finished"),
            ("this side", "no side"),
            ("a b -> c", "\"->\" is not expected"),
        ] {
            // when
            let error = parse(statement, Family::Wbs).unwrap_err();
            // then
            assert!(error.contains(reason), "{statement}: {error}");
        }
    }
}
