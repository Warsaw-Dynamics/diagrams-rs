//! Generated slash-component and physical note-block syntax.
use super::{
    BodySource, context,
    error::{ParseFailure, generated_failure},
    outline::{self, Arena, Lexer, Syntax},
    ownership::Row,
};
use crate::{
    RenderError,
    budget::Budget,
    files::{Builder, Files},
};
#[derive(Clone, Debug)]
pub(crate) enum Token {
    Slash,
    Component(String),
    Note,
    EndNote,
    Raw(String),
    Newline,
}
pub(crate) fn parse(body: BodySource<'_>, budget: &mut Budget) -> Result<Files, RenderError> {
    parse_body(&body, budget).map_err(|error| error.into_document(body.document, budget))
}
fn parse_body(body: &BodySource<'_>, budget: &mut Budget) -> Result<Files, ParseFailure> {
    let mut note = false;
    let tokens = outline::lex(body, budget, |row, base, lexer| {
        row_tokens(row, base, lexer, &mut note)
    })?;
    let tokens = close_note(tokens, body.range.end, note);
    let arena = Arena::admit((&tokens, tokens.capacity()), body, budget, Syntax::Files)?;
    let iterator = context::Checked::new(tokens, budget.control.clone());
    let mut builder = Builder::new(budget, arena)?;
    super::generated_files::FilesParser::new()
        .parse(&mut builder, iterator)
        .map_err(|error| {
            generated_failure(
                error,
                body.range.end,
                "invalid or incomplete files path or <note> syntax",
            )
        })?;
    builder.finish(body.range.end..body.range.end)
}
/// Whether a row outside the notes is neither a path nor a note; PlantUML passes over it.
fn is_foreign(row: &str) -> bool {
    !row.trim().is_empty() && !row.starts_with('/') && !row.starts_with("<note>")
}
/// The rows that are left out, by their place among the rows of the body.
pub(crate) fn list_foreign(body: &str) -> Vec<usize> {
    let mut is_note = false;
    let rows = body.lines().enumerate();
    rows.filter(|(_, row)| {
        let was_note = is_note;
        is_note = match was_note {
            true => row.trim() != "</note>",
            false => *row == "<note>",
        };
        !was_note && is_foreign(row)
    })
    .map(|(index, _)| index)
    .collect()
}
/// Ends a note that is still open at the end; as in PlantUML the closing line of the source is its last.
fn close_note(tokens: Vec<Spanned>, end: usize, is_open: bool) -> Vec<Spanned> {
    let last = Token::Raw("@endfiles".into());
    let close = [last, Token::EndNote, Token::Newline].into_iter();
    let close = close.filter(|_| is_open).map(|token| (end, token, end));
    tokens.into_iter().chain(close).collect()
}
type Spanned = (usize, Token, usize);
fn row_tokens(
    row: &Row,
    base: usize,
    lexer: &mut Lexer<'_, Token>,
    note: &mut bool,
) -> Result<(), ParseFailure> {
    let raw = row.text.as_str();
    if *note {
        if raw.trim() == "</note>" {
            *note = false;
            lexer.push(Token::EndNote, row.span(base, 0..raw.len()))?;
        } else {
            let value = lexer.copy_label(raw)?;
            return lexer.push(Token::Raw(value), row.span(base, 0..raw.len()));
        }
    } else if raw.trim().is_empty() {
        return Ok(());
    } else if raw == "<note>" {
        *note = true;
        lexer.push(Token::Note, row.span(base, 0..raw.len()))?;
    } else if raw.starts_with('/') {
        path_tokens(row, base, lexer)?;
    } else {
        return Ok(());
    }
    lexer.push(Token::Newline, row.span(base, raw.len()..raw.len()))
}
fn path_tokens(row: &Row, base: usize, lexer: &mut Lexer<'_, Token>) -> Result<(), ParseFailure> {
    let raw = row.text.as_str();
    let mut components = 1;
    for chunk in raw.as_bytes()[1..].chunks(256) {
        lexer
            .budget
            .charge(chunk.len())
            .map_err(ParseFailure::terminal)?;
        components += chunk.iter().filter(|&&byte| byte == b'/').count();
    }
    components -= usize::from(raw.ends_with('/'));
    lexer
        .budget
        .depth(components)
        .map_err(ParseFailure::terminal)?;
    let mut start = 0;
    for (index, ch) in raw.char_indices() {
        lexer
            .budget
            .charge(ch.len_utf8())
            .map_err(ParseFailure::terminal)?;
        if ch == '/' {
            if index > 0 {
                let value = lexer.copy_label(&raw[start..index])?;
                lexer.push(Token::Component(value), row.span(base, start..index))?;
            }
            lexer.push(Token::Slash, row.span(base, index..index + 1))?;
            start = index + 1;
        }
    }
    if start < raw.len() {
        let value = lexer.copy_label(&raw[start..])?;
        lexer.push(Token::Component(value), row.span(base, start..raw.len()))?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RenderOptions, parser, preprocess};
    #[test]
    fn should_generate_literal_paths_and_raw_sibling_notes() {
        // given
        let mut budget = Budget::new(&RenderOptions::default());
        let document = preprocess::prepare(
            "@startfiles\n/a/../x  \n/a/../x  \n<note>\nraw /' café\n</note>\n/empty/\n@endfiles",
            &mut budget,
        )
        .unwrap();
        let mut prepared = parser::document::parse(&document, &mut budget).unwrap();
        parser::preamble::parse(&mut prepared, &mut budget).unwrap();
        // when
        let model = parse(prepared.body, &mut budget).unwrap();
        // then
        assert_eq!(model.entries[2].name, "..");
        assert_eq!(model.entries[3].name, "x  ");
        assert_eq!(model.entries[4].name, "x  ");
        assert_eq!(model.entries[5].parent, 2);
        assert_eq!(model.entries[5].name, "raw /' café");
    }

    #[test]
    fn should_reject_direct_generated_empty_components_and_unclosed_notes() {
        for tokens in [
            vec![Token::Slash, Token::Slash, Token::Newline],
            vec![Token::Note, Token::Newline, Token::Raw("literal".into())],
            vec![Token::EndNote, Token::Newline],
        ] {
            // given
            let stream = tokens
                .into_iter()
                .enumerate()
                .map(|(index, token)| (index, token, index + 1))
                .collect::<Vec<_>>();
            let mut budget = Budget::new(&RenderOptions::default());
            let arena = Arena::for_stream((&stream, stream.capacity()), &mut budget, Syntax::Files)
                .unwrap();
            let iterator = context::Checked::new(stream, budget.control.clone());
            let mut builder = Builder::new(&mut budget, arena).unwrap();
            // when
            let result =
                super::super::generated_files::FilesParser::new().parse(&mut builder, iterator);
            // then
            assert!(result.is_err());
        }
    }

    #[test]
    fn should_cancel_generated_file_delivery_and_path_actions() {
        for checkpoint in 1..=5 {
            // given
            let stream = vec![
                (0, Token::Slash, 1),
                (1, Token::Component("file".into()), 5),
                (5, Token::Newline, 6),
            ];
            let mut budget = Budget::new(&RenderOptions::default());
            let arena = Arena::for_stream((&stream, stream.capacity()), &mut budget, Syntax::Files)
                .unwrap();
            let iterator = context::Checked::new(stream, budget.control.clone());
            let mut builder = Builder::new(&mut budget, arena).unwrap();
            builder.budget.control.cancel_after_checkpoints(checkpoint);
            // when
            let result =
                super::super::generated_files::FilesParser::new().parse(&mut builder, iterator);
            // then
            assert!(matches!(
                result,
                Err(lalrpop_util::ParseError::User {
                    error: ParseFailure {
                        kind: super::super::error::FailureKind::Terminal(RenderError::Cancelled(_)),
                        ..
                    }
                })
            ));
        }
    }
}
