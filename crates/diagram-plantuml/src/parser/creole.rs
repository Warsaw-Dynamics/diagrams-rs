//! Reads rich text: a line splitter and tokenizer that always balance, and the generated grammar over them.
//! Behaviour follows MIT klimt/creole. Copyright 2009-2024 Arnaud Roques.
mod blocks;
pub(crate) use blocks::is_table;
mod markup;

use super::{context, error::generated_failure};
use crate::{
    RenderError,
    budget::{Budget, bound},
    creole::{Atom, Block, CellKind, Change, LineKind, Tint},
    style::Alignment,
};

#[derive(Clone, Debug)]
pub(crate) enum Token {
    Table,
    TableEnd,
    Row(Tint),
    RowEnd,
    Cell(CellKind),
    CellEnd,
    Line(LineKind),
    LineEnd,
    Text(String),
    Atom(Atom),
    Open(Change),
    Close,
}
type Spanned = (usize, Token, usize);

/// Which parts of the syntax a label understands.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(crate) enum Syntax {
    /// Everything, with `\\n` as a line break.
    Full,
    /// No lists or trees: a member of a class, for example.
    Inline,
    /// Everything except backslash escapes.
    Raw,
}

pub(crate) struct Document {
    pub blocks: Vec<Block>,
    /// Chosen by `\\l` or `\\r` line breaks.
    pub side: Option<Alignment>,
    /// What is drawn differently from PlantUML.
    pub remarks: Vec<String>,
}

/// Markup that makes no sense is kept as text, so only limits can fail.
pub(crate) fn parse(
    text: &str,
    syntax: Syntax,
    budget: &mut Budget,
) -> Result<Document, RenderError> {
    let (lines, side) = blocks::split_lines(text, syntax);
    let mut writer = Writer {
        tokens: Vec::new(),
        remarks: Vec::new(),
        budget,
    };
    blocks::write(&lines, syntax, &mut writer)?;
    let Writer {
        tokens, remarks, ..
    } = writer;
    let tokens = context::Checked::new(tokens, budget.control.clone());
    let blocks = super::generated_creole::DocumentParser::new()
        .parse(tokens)
        .map_err(|error| generated_failure(error, text.len(), "unbalanced rich text"))
        .map_err(|failure| failure.into_document(&crate::origin::EMPTY, budget))?;
    Ok(Document {
        blocks,
        side,
        remarks,
    })
}

struct Writer<'b> {
    tokens: Vec<Spanned>,
    remarks: Vec<String>,
    budget: &'b mut Budget,
}
impl Writer<'_> {
    fn push(&mut self, token: Token) -> Result<(), RenderError> {
        bound("label tokens", self.tokens.len() + 1, 65_536)?;
        self.budget.charge(1)?;
        let place = self.tokens.len();
        self.tokens.push((place, token, place));
        Ok(())
    }

    fn text(&mut self, text: &str) -> Result<(), RenderError> {
        if let Some((_, Token::Text(last), _)) = self.tokens.last_mut() {
            last.push_str(text);
            return Ok(());
        }
        self.push(Token::Text(text.to_owned()))
    }

    fn remark(&mut self, remark: String) {
        self.remarks.push(remark);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        RenderOptions,
        creole::{self, Lead, Piece, Rule, RunStyle, Script},
        style::{Color, Font},
    };

    fn read(text: &str) -> Document {
        parse(
            text,
            Syntax::Full,
            &mut Budget::new(&RenderOptions::default()),
        )
        .unwrap()
    }

    fn pieces(text: &str) -> Vec<Piece> {
        let base = RunStyle::plain(Font::default());
        let [Block::Line(line)] = &read(text).blocks[..] else {
            panic!("{text:?} is not one line")
        };
        creole::pieces(line, &base)
    }

    fn runs(text: &str) -> Vec<(String, RunStyle)> {
        pieces(text)
            .into_iter()
            .filter_map(|piece| match piece {
                Piece::Text(run) => Some((run.text, run.style)),
                Piece::Atom(..) => None,
            })
            .collect()
    }

    fn plain(text: &str) -> String {
        runs(text).into_iter().map(|(text, _)| text).collect()
    }

    fn leads(text: &str) -> Vec<Lead> {
        read(text)
            .blocks
            .iter()
            .map(|block| match block {
                Block::Line(line) => line.kind.lead,
                Block::Table(_) => panic!("table"),
            })
            .collect()
    }

    #[test]
    fn should_nest_styles_and_restore_the_outer_one() {
        // given
        let text = "a **b //c// d** <color:red><size:20>e</size> f</color> g";
        // when
        let runs = runs(text);
        // then
        let texts: Vec<_> = runs.iter().map(|(text, _)| text.as_str()).collect();
        assert_eq!(texts, ["a ", "b ", "c", " d", " ", "e", " f", " g"]);
        assert_eq!(runs[2].1.font.weight, 700);
        assert!(runs[2].1.font.italic);
        assert!(!runs[3].1.font.italic);
        assert_eq!(runs[5].1.font.size, 20);
        assert_eq!(runs[6].1.font.color, Color(0xff0000));
        assert_eq!(runs[7].1, runs[0].1);
    }

    #[test]
    fn should_read_every_text_tag() {
        // given
        type Check = fn(&RunStyle) -> bool;
        let checks: [(&str, Check); 16] = [
            ("<b>x</b>", |style| style.font.weight == 700),
            ("<I>x</I>", |style| style.font.italic),
            ("<u:#0000ff>x</u>", |style| {
                style.underline && style.line_color == Some(Color(0x0000ff))
            }),
            ("<s>x</s>", |style| style.strike),
            ("<del>x</del>", |style| style.strike),
            ("<strike>x</strike>", |style| style.strike),
            ("<w:red>x</w>", |style| {
                style.wave && style.line_color == Some(Color(0xff0000))
            }),
            ("<back:yellow>x</back>", |style| {
                style.highlight == Some(Color(0xffff00))
            }),
            ("<font color=\"red\" size=18>x</font>", |style| {
                style.font.size == 18 && style.font.color == Color(0xff0000)
            }),
            ("<font:courier>x</font>", |style| {
                style.font.family.contains("Mono")
            }),
            ("<sup>x</sup>", |style| style.script == Script::Raised),
            ("<sub>x</sub>", |style| style.script == Script::Lowered),
            ("\"\"x\"\"", |style| style.font.family.contains("Mono")),
            ("--x-- ", |style| style.strike),
            ("~~x~~", |style| style.wave),
            ("[[http://a.b{tip} x]]", |style| {
                style.link.as_deref() == Some("http://a.b")
            }),
        ];
        for (text, check) in checks {
            // when
            let runs = runs(text);
            // then
            assert_eq!(runs[0].0, "x", "{text}");
            assert!(check(&runs[0].1), "{text}: {:?}", runs[0].1);
        }
    }

    #[test]
    fn should_keep_markup_that_makes_no_sense_as_text() {
        // given
        for (text, expected) in [
            ("left -- right", "left -- right"),
            ("a ** b __ c", "a ** b __ c"),
            ("a < b > c </b>", "a < b > c </b>"),
            ("<unknown>x</unknown>", "<unknown>x</unknown>"),
            ("https://host.test//path//x", "https://host.test//path//x"),
            ("~**a~** ~<b>", "**a** <b>"),
            ("**a//b**c//", "a//bc//"),
            ("&#8734; <U+221E> &amp;", "∞ ∞ &amp;"),
            ("<<call>>", "«call»"),
            ("[[http://a.b]]", "http://a.b"),
            ("<:nothing:>", "¿nothing?"),
        ] {
            // when
            let actual = plain(text);
            // then
            assert_eq!(actual, expected, "{text}");
        }
    }

    #[test]
    fn should_run_unclosed_tags_to_the_end_of_their_line() {
        // given
        let text = "a <b>b <i>c\\nd";
        // when
        let document = read(text);
        // then
        assert_eq!(document.blocks.len(), 2);
        let first = runs("a <b>b <i>c");
        assert_eq!(first[1].1.font.weight, 700);
        assert!(first[2].1.font.italic);
    }

    #[test]
    fn should_tell_line_kinds_apart() {
        // given
        let text = "* a\n** b\n# c\n# d\n## e\n# f\n= g\n=== h\n----\n====\n..title..\n|_ i\n  |_ j\n<code>\n* k\n</code>\nplain";
        // when
        let leads = leads(text);
        // then
        let number = |level, number| Lead::Number { level, number };
        assert_eq!(
            leads,
            [
                Lead::Bullet(0),
                Lead::Bullet(1),
                number(0, 1),
                number(0, 2),
                number(1, 1),
                number(0, 3),
                Lead::Heading(0),
                Lead::Heading(2),
                Lead::Rule(Rule::Single),
                Lead::Rule(Rule::Double),
                Lead::Rule(Rule::Dotted),
                Lead::Tree(1),
                Lead::Tree(2),
                Lead::Code,
                Lead::Plain,
            ]
        );
    }

    #[test]
    fn should_read_tables_with_headers_colours_and_breaks() {
        // given
        let text = "<#lightblue,red>|= a |= b |\n| c\\nd |<#yellow><r> e |\nafter";
        // when
        let blocks = read(text).blocks;
        // then
        let Block::Table(rows) = &blocks[0] else {
            panic!("{blocks:?}")
        };
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].tint.background, Some(Color(0xadd8e6)));
        assert_eq!(rows[0].tint.line, Some(Color(0xff0000)));
        assert!(matches!(rows[0].cells[1].kind, CellKind::Header(_)));
        assert_eq!(rows[1].cells[0].lines.len(), 2);
        assert_eq!(rows[1].cells[1].lines[0].kind.side, Some(Alignment::Right));
        assert!(matches!(rows[1].cells[1].kind, CellKind::Body(tint) if tint.background.is_some()));
        assert_eq!(blocks.len(), 2);
    }

    #[test]
    fn should_turn_pictures_into_atoms_and_formulas_into_text() {
        // given
        let text = "<&key> <&key*2,color=red> <$aws{scale=0.5}> <img:a/b.png{scale=2}> <space:20> <math>x^2</math>";
        // when
        let document = read(text);
        // then
        let atoms = pieces(text)
            .into_iter()
            .filter(|piece| matches!(piece, Piece::Atom(..)))
            .count();
        assert_eq!(atoms, 5);
        assert_eq!(document.remarks.len(), 1, "{:?}", document.remarks);
        assert!(plain(text).ends_with("x^2"));
    }

    #[test]
    fn should_align_by_the_last_directed_break_and_expand_escapes() {
        // given
        let text = "a\\tb\\rlonger\\\\n \\q";
        // when
        let document = read(text);
        // then
        assert_eq!(document.side, Some(Alignment::Right));
        assert_eq!(document.blocks.len(), 2);
        assert_eq!(plain("longer\\\\n \\q"), "longer\\n \\q");
        assert_eq!(plain("a\\tb"), "a\tb");
    }

    #[test]
    fn should_leave_out_cells_without_a_blank_in_them() {
        // given
        let text = "|a||b| |";
        // when
        let blocks = read(text).blocks;
        // then
        assert!(
            matches!(&blocks[0], Block::Table(rows) if rows[0].cells.len() == 3),
            "{blocks:?}"
        );
    }

    #[test]
    fn should_read_colours_of_marks_by_name_or_six_digits() {
        for (text, expected) in [
            ("<back:blue>x</back>", "x"),
            ("<back:#Blue>x</back>", "<back:#Blue>x</back>"),
            ("<u:#00f>x</u>", "<u:#00f>x</u>"),
        ] {
            // when
            let actual = plain(text);
            // then
            assert_eq!(actual, expected, "{text}");
        }
    }

    #[test]
    fn should_repeat_a_link_for_each_line_of_its_label() {
        // given
        let text = "a [[http://b.c one\\ntwo]]";
        // when
        let lines = read(text).blocks;
        // then
        assert_eq!(lines.len(), 2);
        assert_eq!(
            (plain("a [[http://b.c one]]"), plain("[[http://b.c two]]")),
            ("a one".into(), "two".into())
        );
    }

    #[test]
    fn should_keep_the_backslash_of_a_quote_and_see_hidden_marks_at_the_start() {
        for (text, expected) in [("a \\\"b\\\"", "a \\\"b\\\""), ("\"\"~\"\"a\"\"", "\"\"a")] {
            // when
            let actual = plain(text);
            // then
            assert_eq!(actual, expected, "{text}");
        }
    }

    #[test]
    fn should_stop_nesting_before_the_stack_does() {
        // given
        let text = "<b>".repeat(500);
        // when
        let runs = runs(&text);
        // then
        assert_eq!(runs.last().unwrap().0.len(), (500 - creole::DEEPEST) * 3);
    }

    #[test]
    fn should_stop_when_work_runs_out_or_the_job_is_cancelled() {
        // given
        let text = "<b><i>x</i></b> **y** ".repeat(50);
        let mut small = Budget::new(&RenderOptions::default());
        small.limits.layout_work = 60;
        let mut cancelled = Budget::new(&RenderOptions::default());
        cancelled.control.cancel_after_checkpoints(15);
        // when
        let work = parse(&text, Syntax::Full, &mut small);
        let cancel = parse(&text, Syntax::Full, &mut cancelled);
        // then
        assert!(matches!(work, Err(RenderError::Backend(_))));
        assert!(matches!(cancel, Err(RenderError::Cancelled(_))));
    }
}
