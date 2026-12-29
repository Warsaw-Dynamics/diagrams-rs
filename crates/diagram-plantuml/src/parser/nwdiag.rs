//! One line of a network diagram.
//! Based on PlantUML MIT CommandNwDiagInit and others. Copyright 2009-2024 Arnaud Roques.
use crate::{
    kit::report::describe,
    network::{
        lexer::{self, Spanned},
        syntax::Statement,
    },
};

type Reading<'i> = Result<Statement<'i>, String>;

/// The statements in `line`, each with its own success or reason of failure.
pub(crate) fn parse(line: &str) -> Result<Vec<Reading<'_>>, String> {
    let statements = lexer::split(line)?.into_iter();
    Ok(statements.map(|tokens| read(line, tokens)).collect())
}

fn read<'i>(line: &'i str, tokens: Vec<Spanned<'i>>) -> Reading<'i> {
    super::generated_nwdiag::StatementParser::new()
        .parse(tokens.into_iter().map(Ok::<_, String>))
        .map_err(|error| describe(line, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::syntax::Key;

    fn read_all(line: &str) -> Vec<Statement<'_>> {
        let statements = parse(line).unwrap_or_else(|error| panic!("{line}: {error}"));
        statements.into_iter().collect::<Result<_, _>>().unwrap()
    }

    #[test]
    fn should_read_every_statement() {
        for (line, expected) in [
            ("nwdiag {", vec![Statement::Diagram]),
            ("network dmz {", vec![Statement::Network(Some("dmz"))]),
            ("network {", vec![Statement::Network(None)]),
            ("group {", vec![Statement::Group(None)]),
            ("}", vec![Statement::Close]),
            ("// a comment { }", vec![]),
            ("web-01.x;", vec![Statement::Server("web-01.x", vec![])]),
            ("network", vec![Statement::Server("network", vec![])]),
            ("a -- b;", vec![Statement::Peers(vec!["a", "b"])]),
            (
                "address = \"10.0.0.0/8; x\"",
                vec![Statement::Property((Key::Address, "10.0.0.0/8; x"))],
            ),
            (
                "color = #red;",
                vec![Statement::Property((Key::Color, "#red"))],
            ),
            (
                "w [address=\"a, b\", shape = cloud ];",
                vec![Statement::Server(
                    "w",
                    vec![(Key::Address, "a, b"), (Key::Shape, "cloud")],
                )],
            ),
            (
                "network n { address = x; a; b }",
                vec![
                    Statement::Network(Some("n")),
                    Statement::Property((Key::Address, "x")),
                    Statement::Server("a", vec![]),
                    Statement::Server("b", vec![]),
                    Statement::Close,
                ],
            ),
        ] {
            // when
            let statements = read_all(line);
            // then
            assert_eq!(statements, expected, "{line}");
        }
    }

    #[test]
    fn should_refuse_a_line_of_prose() {
        // given
        let line = "this is no server";
        // when
        let statements = parse(line).unwrap();
        // then
        assert!(matches!(statements.as_slice(), [Err(_)]), "{statements:?}");
    }
}
