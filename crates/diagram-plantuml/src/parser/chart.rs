//! One line of a chart.
//! Based on PlantUML MIT ChartDiagramFactory, ChartDiagram, ChartAxis and others. Copyright 2009-2024 Arnaud Roques.
use crate::{
    chart::{lexer::read_tokens, syntax::Statement},
    kit::report::describe,
};

pub(crate) fn parse(line: &str) -> Result<Statement<'_>, String> {
    let tokens = read_tokens(line)?.into_iter().map(Ok::<_, String>);
    super::generated_chart::StatementParser::new()
        .parse(tokens)
        .map_err(|error| describe(line, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        chart::syntax::{
            AxisName, AxisPart, Data, Kind, Place, Pointer, SeriesLine, SeriesPart, Side,
        },
        style::setting::MarkerShape,
    };

    #[test]
    fn should_read_axes() {
        for (line, title, parts) in [
            (
                "h-axis [Q1, Product (A), \"x, y\", 2020]",
                None,
                vec![AxisPart::Labels(vec!["Q1", "Product (A)", "x, y", "2020"])],
            ),
            (
                "x-axis \"t\" -10 --> 10 spacing 2 label-right",
                Some("t"),
                vec![
                    AxisPart::Range(-10., 10.),
                    AxisPart::Spacing(2.),
                    AxisPart::TitleAtEnd,
                ],
            ),
            (
                "h-axis 0->1 ticks [0:\"Low\", 1 : \"High\"] grid",
                None,
                vec![
                    AxisPart::Range(0., 1.),
                    AxisPart::Ticks(vec![(0., "Low"), (1., "High")]),
                    AxisPart::Grid,
                ],
            ),
        ] {
            // when
            let statement = parse(line);
            // then
            let expected = Statement::Axis(AxisName::Horizontal, title, parts);
            assert_eq!(statement, Ok(expected), "{line}");
        }
    }

    #[test]
    fn should_read_series() {
        // given
        let lines = [
            "bar [1, -2.5, 3e2] #red labels",
            "scatter <<hot>> \"S\" [(1,2), (-3, 4)] #3498db v2 <<square>>",
        ];
        // when
        let statements = lines.map(parse);
        // then
        let bars = SeriesLine {
            kind: Kind::Bar,
            stereotypes: vec![],
            name: None,
            data: Data::Values(vec![1., -2.5, 300.]),
            parts: vec![SeriesPart::Color("red"), SeriesPart::Labels],
        };
        let points = SeriesLine {
            kind: Kind::Scatter,
            stereotypes: vec!["hot"],
            name: Some("S"),
            data: Data::Points(vec![(1., 2.), (-3., 4.)]),
            parts: vec![
                SeriesPart::Color("3498db"),
                SeriesPart::OnSecondAxis,
                SeriesPart::Marker(MarkerShape::Square),
            ],
        };
        assert_eq!(
            statements,
            [Ok(Statement::Series(bars)), Ok(Statement::Series(points))]
        );
    }

    #[test]
    fn should_read_what_stands_around_the_series() {
        for (line, expected) in [
            ("legend right", Statement::Legend(Side::Right)),
            (
                "annotation \"Peak\" at (Q5, 83) <<arrow>>",
                Statement::Annotation("Peak", (Place::Category("Q5"), 83.), Pointer::Arrow),
            ),
        ] {
            // when
            let statement = parse(line);
            // then
            assert_eq!(statement, Ok(expected), "{line}");
        }
    }

    #[test]
    fn should_refuse_other_lines() {
        for line in [
            "bar [NaN, 2]",
            "bar [1, 2] junk",
            "bar [(1,2), 3]",
            "stackMode upside",
            "scatter [1] <<star>>",
            "pie [1]",
        ] {
            // when
            let statement = parse(line);
            // then
            assert!(statement.is_err(), "{line}: {statement:?}");
        }
    }
}
