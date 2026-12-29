//! One line of a Chen diagram.
//! Based on PlantUML MIT ChenEerDiagram and others. Copyright 2009-2024 Arnaud Roques.
use crate::{
    chen::{lexer::read_tokens, syntax::Statement},
    kit::report::describe,
};

pub(crate) fn parse(line: &str) -> Result<Statement<'_>, String> {
    let tokens = read_tokens(line)?.into_iter().map(Ok::<_, String>);
    super::generated_chen::StatementParser::new()
        .parse(line, tokens)
        .map_err(|error| describe(line, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chen::syntax::{
        Declaration, Flow, Kind, Middle, Name, Relation, Target, Tie, Weight,
    };

    fn declare<'i>(kind: Kind, code: &'i str, display: Option<&'i str>) -> Declaration<'i> {
        Declaration {
            kind,
            name: Name { code, display },
            stereotypes: None,
            color: None,
        }
    }

    fn relate<'i>(weight: Weight, middle: Middle<'i>, to: Target<'i>) -> Statement<'i> {
        Statement::Relation(Relation {
            from: "A",
            tie: Tie { weight, middle },
            to,
            color: None,
        })
    }

    #[test]
    fn should_read_every_statement() {
        for (line, expected) in [
            ("left to right direction", Statement::Flow(Flow::Right)),
            (
                "entity \"The A\" as A <<weak>> #red {",
                Statement::Open(Declaration {
                    stereotypes: Some("<<weak>>"),
                    color: Some("#red"),
                    ..declare(Kind::Entity, "A", Some("The A"))
                }),
            ),
            (
                "entity {",
                Statement::Open(declare(Kind::Attribute, "entity", None)),
            ),
            (
                "Born : DATE",
                Statement::Attribute(declare(Kind::Attribute, "Born : DATE", None)),
            ),
            (
                "A -(0,N)- B",
                relate(
                    Weight::Plain,
                    Middle::Cardinality("(0,N)"),
                    Target::One("B"),
                ),
            ),
            (
                "A =>= B",
                relate(Weight::Bold, Middle::Superset, Target::One("B")),
            ),
            (
                "A ->- d { B, C }",
                relate(
                    Weight::Plain,
                    Middle::Superset,
                    Target::Several("d", vec!["B", "C"]),
                ),
            ),
            ("}", Statement::Close),
        ] {
            // when
            let statement = parse(line);
            // then
            assert_eq!(statement, Ok(expected), "{line}");
        }
    }

    #[test]
    fn should_refuse_other_lines() {
        for line in ["A =1- B", "A - 1 - B", "A -- ", "name (first)"] {
            // when
            let statement = parse(line);
            // then
            assert!(statement.is_err(), "{line}: {statement:?}");
        }
    }
}
