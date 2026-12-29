//! One sentence of a Gantt diagram.
//! Based on PlantUML MIT NaturalGanttCommand, SubjectTask, SubjectGantt and others. Copyright 2009-2025 Arnaud Roques.
use crate::{
    gantt::{lexer, syntax::Command},
    kit::report::describe,
};

/// The command in `line`; the error says what is wrong with it.
pub(crate) fn parse(line: &str) -> Result<Command<'_>, String> {
    let tokens = lexer::split(line)?;
    let parser = super::generated_gantt::CommandParser::new();
    let result = parser.parse(tokens.into_iter().map(Ok::<_, String>));
    result.map_err(|error| describe(line, error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_understand_the_sentences_of_the_guide() {
        for line in [
            "Project starts the 20th of september 2017",
            "Project starts 2020-07-01",
            "[Prototype design] requires 15 days",
            "[Test prototype] lasts 1 week and 4 days",
            "[Prototype design] ends 2020-07-15",
            "[Task1] starts D+0 and ends D+3",
            "[Test prototype] starts at [Prototype design]'s end",
            "[Test] starts 3 days after [Design]'s end",
            "[A] starts 2 working days and 1 week before [B]'s start",
            "then [Test prototype] requires 10 days",
            "[A] -> [B]",
            "[A] -[#blue,dashed]-> [B]",
            "[Test prototype] is colored in Fuchsia/FireBrick",
            "[Task1] as [T1] on {Alice:50%} {Bob} lasts 5 days",
            "[Prototype design] is 60% completed",
            "[foo] is 40% complete and is colored in red",
            "[Maturity] happens at [Test]'s end",
            "[Milestone] happens on 5 days after [A]'s end",
            "[The end] happens at [Last]'s end",
            "saturday are closed",
            "2017/05/01 to 2017/05/04 are colored in salmon",
            "2020-07-07 to 2020-07-16 is named [Vacation]",
            "2020-07-13 to 2020-07-16 are open",
            "monday are open for [Task1]",
            "today is 30 days after start and is colored in #AAF",
            "today is colored in pink",
            "-- Phase One --",
            "separator just at [Task1]'s end",
            "separator just 2 days after [Task1]'s end",
            "separator just before 2020-07-04",
            "{Alice} is off on 2020-06-24 to 2020-06-26",
            "{Bob} is off before 2020-07-01",
            "they are off on Monday",
            "[task1] pauses on 2017/12/13 and pauses on monday",
            "[task1] pauses on 2017/12/13 to [task2]'s end",
            "[T] links to [[http://plantuml.com]]",
            "[task2] displays on same row as [task1]",
            "[A] occurs from [B] to [C]",
            "[A] starts at [B]'s start with blue dotted link",
            "[M] is displayed as <&star> yes",
            "[A] is deleted",
            "printscale weekly",
            "printscale weekly zoom 4",
            "projectscale monthly with calendar date zoom 2",
            "projectscale weekly with week numbering from -7",
            "Print between 2021-01-18 and 2021-03-01",
            "language de",
            "weeks starts on Sunday and must have at least 4 days",
            "Label on first column and left aligned",
            "from 09:00 to 12:30 are working hours",
            "[A] starts 2020-07-01 10:00:00",
            "[A] lasts 2 days, 3 hours and 5 minutes",
            "2020-07-01 and 5 days are colored in lightgreen",
            "then 3 days are named [Freeze]",
            "[A] is colored for completion from white to red",
            "it ends at [B]'s end",
        ] {
            // given
            let sentence = line;
            // when
            let command = parse(sentence);
            // then
            assert!(command.is_ok(), "{line}: {command:?}");
        }
    }

    #[test]
    fn should_name_the_word_that_does_not_fit() {
        // given
        let line = "[A] lasts red days";
        // when
        let error = parse(line).unwrap_err();
        // then
        assert_eq!(error, "\"red\" is not expected there");
    }
}
