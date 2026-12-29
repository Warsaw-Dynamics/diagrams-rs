//! One line of a timing diagram.
//! Based on PlantUML MIT TimingDiagramFactory and others. Copyright 2009-2024 Arnaud Roques.
use crate::{
    kit::report::describe,
    timing::{lexer, syntax::Command},
};

/// The command in `line`; the error says what is wrong with it.
pub(crate) fn parse(line: &str) -> Result<Command<'_>, String> {
    let tokens = lexer::split(line)?;
    super::generated_timing::CommandParser::new()
        .parse(tokens.into_iter().map(Ok::<_, String>))
        .map_err(|error| describe(line, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timing::syntax::{Edge, Kind, Spacing, Stamp, State};

    fn read(line: &str) -> Command<'_> {
        parse(line).unwrap_or_else(|error| panic!("{line}: {error}"))
    }

    #[test]
    fn should_understand_the_lines_of_the_guide() {
        for line in [
            "robust \"Web Browser\" as WB",
            "concise \"Web User\" as WU <<user>> #red",
            "compact robust \"Web Browser\" as WB",
            "clock clk with period 1",
            "clock \"x\" as C1 with period 50 pulse 15 offset 10 <<fast>>",
            "binary \"Enable\" as EN",
            "analog \"Vcore\" as VDD",
            "analog \"Vcore\" between -4.5 and 6.5 as VDD",
            "VDD ticks num on multiple 3",
            "VDD is 200 pixels height",
            "rectangle \"R\" as R",
            "@WB",
            "@+100",
            "@clk*3",
            "@0 as :start",
            "@:start+5.5 as :end",
            "@2019/07/02",
            "@1:15:00",
            "WB is Processing",
            "WB is {hidden}",
            "WB is {-} #gray : idle",
            "WB is {low,high} #Gold;line:red: both",
            "EN is 5: comment",
            "0 is 0x12",
            "+200 is \"Wait: here\"",
            "clk*2 is high",
            "WB has 0,1,wait-state",
            "WB has \"Not here\" as gone",
            "WU -> WB : URL",
            "WU@0 -[#red,dashed]-> WB@+5",
            "WB@0 <-> @50 : {50 ms lag}",
            "@200 <-[#green]-> @+150:x",
            "@:a <-> @:b",
            "highlight 200 to 450 #Gold;line:DimGrey : This is my caption",
            "highlight :a to :b #Gold:x",
            "highlight 200 to 450",
            "hide time-axis",
            "manual time axis",
            "scale 100 as 50 pixels",
            "scale 1 h as 50 pixels",
            "use date format \"YY-MM-dd\"",
            "note top of WB : first\\nsecond",
            "note bottom of WB <<x>>\nfirst\nsecond",
        ] {
            read(line);
        }
    }

    #[test]
    fn should_take_known_words_for_names_where_a_name_stands() {
        for (line, player) in [
            ("clock is high", "clock"),
            ("robust is note", "robust"),
            ("top has on,to", "top"),
        ] {
            // when
            let command = read(line);
            // then
            let (Command::Set(name, _) | Command::Order(name, _)) = command else {
                panic!("{line}: {command:?}");
            };
            assert_eq!(name, player);
        }
    }

    #[test]
    fn should_read_the_parts_of_declarations_states_and_notes() {
        // given
        let lines = [
            "compact concise \"A b\" as clock",
            "5 is \"a,b\" #red;line:blue : why: x",
            "note top of A <<s>>\none\ntwo",
        ];
        // when
        let commands = lines.map(read);
        // then
        let Command::Declare(player) = &commands[0] else {
            panic!("{commands:?}");
        };
        assert_eq!(
            (player.kind, player.spacing),
            (Kind::Concise, Spacing::Compact)
        );
        assert_eq!(
            (player.name.code, player.name.title),
            ("clock", Some("A b"))
        );
        let Command::SetAt(Stamp::At(_), state) = &commands[1] else {
            panic!("{commands:?}");
        };
        let expected = State {
            name: "a,b",
            other: None,
            color: Some("#red;line:blue"),
            comment: Some("why: x"),
        };
        assert_eq!(*state, expected);
        let expected = Command::Note {
            edge: Edge::Top,
            player: "A",
            stereotype: Some("s"),
            text: "one\ntwo",
        };
        assert_eq!(commands[2], expected);
    }

    #[test]
    fn should_say_what_is_wrong() {
        for (line, reason) in [
            ("WB is", "not finished"),
            ("nonsense here", "\"here\" is not expected"),
            ("scale 0 as 5 pixels", "not a scale"),
            ("A is 0 pixels height", "between 1 and 10000"),
            ("A ! B", "unexpected '!' at column 3"),
        ] {
            // when
            let error = parse(line).unwrap_err();
            // then
            assert!(error.contains(reason), "{line}: {error}");
        }
    }
}
