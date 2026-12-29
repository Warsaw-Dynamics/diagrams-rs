//! Generated offside hierarchy, component/size/column and dotted wire statement syntax.
//! Based on PlantUML MIT WireDiagramFactory and others. Copyright 2009-2024 Arnaud Roques.
use super::{
    BodySource, context,
    error::{ParseFailure, diagnose, generated_failure},
    outline,
    ownership::{Kind, Row},
};
use crate::{
    RenderError,
    budget::{Budget, bound},
    style::{
        Color,
        color::{self, ColorScheme},
    },
    wire::{
        Builder, Direction, LinkType, Offset, Orientation, Placement, Position, SpotInput, Style,
        Wire, WireColor,
    },
};
#[derive(Clone, Debug)]
pub(crate) enum Token {
    Star,
    Column,
    Open,
    Close,
    Times,
    Dot,
    Colon,
    Number(usize),
    Name(String),
    Arrow(Style),
    Color(Color),
    Label(String),
    Cursor(Placement),
    Spot(Box<SpotInput>),
    Anchor(Box<Position>),
    End,
    Indent,
    Dedent,
}
type Spanned = (usize, Token, usize);
pub(crate) fn parse(body: BodySource<'_>, budget: &mut Budget) -> Result<Wire, RenderError> {
    parse_body(&body, budget).map_err(|error| diagnose(error, &body, budget))
}
fn parse_body(body: &BodySource<'_>, budget: &mut Budget) -> Result<Wire, ParseFailure> {
    bound(
        "wire lexical retained bytes",
        body.range
            .len()
            .saturating_add(1)
            .saturating_mul(3 * std::mem::size_of::<Spanned>() + 4)
            .saturating_add(body.adapters),
        budget.limits.source_bytes.saturating_mul(256),
    )?;
    let mut level = 0usize;
    let mut tokens = outline::lex(body, budget, |row, base, lexer| {
        row_tokens((row, base), &mut level, lexer)
    })?;
    while level > 0 {
        context::push(
            &mut tokens,
            (body.range.end, Token::Dedent, body.range.end),
            budget,
        )?;
        level -= 1;
    }
    admit((&tokens, tokens.capacity()), body, budget)?;
    let iterator = context::Checked::new(tokens, budget.control.clone());
    let mut builder = Builder::new(budget)?;
    super::generated_wire::WireParser::new()
        .parse(&mut builder, iterator)
        .map_err(|error| {
            generated_failure(
                error,
                body.range.end,
                "invalid or unsupported wire component, indentation, endpoint, arrow or suffix",
            )
        })?;
    builder.finish(body.range.end..body.range.end)
}
fn row_tokens(
    site: (&Row, usize),
    level: &mut usize,
    lexer: &mut outline::Lexer<'_, Token>,
) -> Result<(), ParseFailure> {
    let (row, base) = site;
    let text = &row.text;
    let trimmed = text.trim_matches([' ', '\t']);
    if matches!(row.kind, Kind::Empty | Kind::Trivia | Kind::Definition)
        || trimmed.starts_with('\'')
    {
        return Ok(());
    }
    let leading = text.len() - text.trim_start_matches([' ', '\t']).len();
    let depth = indent(&text[..leading], lexer.budget)?;
    lexer.budget.depth(depth + 1)?;
    if depth > *level + 1 {
        return Err(ParseFailure::unsupported(
            row.span(base, 0..leading),
            "wire indentation skips a missing parent level",
        ));
    }
    if depth > *level {
        lexer.push(Token::Indent, row.span(base, 0..leading))?;
        *level = depth;
    }
    while depth < *level {
        lexer.push(Token::Dedent, row.span(base, 0..leading))?;
        *level -= 1;
    }
    if trimmed.bytes().all(|b| b == b'-') {
        lexer.budget.charge(trimmed.len())?;
        lexer.push(
            Token::Column,
            row.span(base, leading..leading + trimmed.len()),
        )?;
    } else if let Some(command) = read_command(trimmed, lexer.budget.color_scheme()) {
        lexer.copy_label(trimmed)?;
        lexer.push(command, row.span(base, leading..leading + trimmed.len()))?;
    } else {
        scan(row, base, lexer)?;
    }
    lexer.push(Token::End, row.span(base, text.len()..text.len()))
}
fn indent(text: &str, budget: &mut Budget) -> Result<usize, ParseFailure> {
    let mut spaces = 0usize;
    let mut depth = 0usize;
    for byte in text.bytes() {
        budget.charge(1)?;
        if byte == b'\t' {
            depth += spaces / 4 + spaces % 4 + 1;
            spaces = 0;
        } else {
            spaces += 1;
        }
    }
    Ok(depth + spaces / 4 + spaces % 4)
}
fn scan(row: &Row, base: usize, lexer: &mut outline::Lexer<'_, Token>) -> Result<(), ParseFailure> {
    let text = &row.text;
    let mut offset = 0;
    let mut dimensions = false;
    while offset < text.len() {
        lexer.budget.charge(1)?;
        let rest = &text[offset..];
        let ch = rest.chars().next().unwrap();
        if matches!(ch, ' ' | '\t') {
            offset += 1;
            continue;
        }
        if ch == ':' {
            lexer.push(Token::Colon, row.span(base, offset..offset + 1))?;
            let label = rest[1..].trim_start();
            let start = text.len() - label.len();
            let value = lexer.copy_label(label)?;
            lexer.push(Token::Label(value), row.span(base, start..text.len()))?;
            return Ok(());
        }
        let (token, used) = match ch {
            '*' => (Token::Star, 1),
            '[' => {
                dimensions = true;
                (Token::Open, 1)
            }
            ']' => {
                dimensions = false;
                (Token::Close, 1)
            }
            '.' => (Token::Dot, 1),
            'x' if dimensions => (Token::Times, 1),
            '#' => {
                let end = rest
                    .find(|ch: char| ch.is_whitespace() || ch == ':')
                    .unwrap_or(rest.len());
                let color = color::parse(&rest[..end], lexer.budget.color_scheme());
                let color = color.ok_or_else(|| {
                    ParseFailure::unsupported(
                        row.span(base, offset..offset + end),
                        "unknown wire colour",
                    )
                })?;
                (Token::Color(as_rgb(color)), end)
            }
            '(' => {
                let close = rest.find(')').map(|end| end + 1);
                let position = close.and_then(|end| Some((read_position(&rest[..end])?, end)));
                let (position, used) = position.ok_or_else(|| {
                    ParseFailure::unsupported(
                        row.span(base, offset..offset + 1),
                        "a place on a wire block is written as (10,50%+5)",
                    )
                })?;
                (Token::Anchor(Box::new(position)), used)
            }
            '-' | '<' | '=' => {
                let (style, used) = arrow(rest).ok_or_else(|| {
                    ParseFailure::unsupported(
                        row.span(base, offset..offset + ch.len_utf8()),
                        "unsupported wire arrow",
                    )
                })?;
                (Token::Arrow(style), used)
            }
            _ if dimensions && ch.is_ascii_digit() => {
                let mut used = 0;
                for byte in rest.bytes() {
                    if !byte.is_ascii_digit() {
                        break;
                    }
                    lexer.budget.charge(1)?;
                    used += 1;
                    if used > 6 {
                        return Err(ParseFailure::unsupported(
                            row.span(base, offset..offset + used),
                            "wire dimension numeric token exceeds six digits",
                        ));
                    }
                }
                (Token::Number(rest[..used].parse().unwrap()), used)
            }
            _ if ch.is_alphanumeric() || ch == '_' => {
                let mut used = 0;
                for c in rest.chars() {
                    if !(c.is_alphanumeric() || c == '_') {
                        break;
                    }
                    lexer.budget.charge(c.len_utf8())?;
                    used += c.len_utf8();
                }
                (Token::Name(lexer.copy_label(&rest[..used])?), used)
            }
            _ => {
                return Err(ParseFailure::unsupported(
                    row.span(base, offset..offset + ch.len_utf8()),
                    "unsupported wire token, bus, anchor or cursor operation",
                ));
            }
        };
        lexer.push(token, row.span(base, offset..offset + used))?;
        offset += used;
    }
    Ok(())
}
fn arrow(text: &str) -> Option<(Style, usize)> {
    let is_back = text.starts_with('<');
    let shaft = text.strip_prefix('<').unwrap_or(text);
    let line = shaft.chars().next().filter(|ch| matches!(ch, '-' | '='))?;
    let length = shaft.chars().take_while(|ch| *ch == line).take(2).count();
    let is_forward = shaft[length..].starts_with('>');
    let style = Style {
        orientation: if length == 2 {
            Orientation::Vertical
        } else {
            Orientation::Horizontal
        },
        direction: match (is_back, is_forward) {
            (true, true) => Direction::Both,
            (true, false) => Direction::Reverse,
            (false, true) => Direction::Forward,
            (false, false) => Direction::None,
        },
        kind: if line == '=' {
            LinkType::Bus
        } else {
            LinkType::Normal
        },
    };
    Some((
        style,
        usize::from(is_back) + length + usize::from(is_forward),
    ))
}

/// Reads `goto (10,20)`, `move (-5,0)`, `print ("text")` and `spot a.b(50%,3) #red`.
fn read_command(text: &str, scheme: ColorScheme) -> Option<Token> {
    if let Some(rest) = text.strip_prefix("goto") {
        let (x, y) = read_pair(rest)?;
        return (x >= 0. && y >= 0.).then_some(Token::Cursor(Placement::Goto(x, y)));
    }
    if let Some(rest) = text.strip_prefix("move") {
        let (x, y) = read_pair(rest)?;
        return Some(Token::Cursor(Placement::Move(x, y)));
    }
    if let Some(rest) = text.strip_prefix("print") {
        let inside = rest.trim_start().strip_prefix('(')?.strip_suffix(')')?;
        let quoted = inside.trim().strip_prefix('"')?.strip_suffix('"')?;
        return Some(Token::Cursor(Placement::Print(
            quoted.trim_start().to_owned(),
        )));
    }
    let rest = text.strip_prefix("spot")?;
    let spot = rest.starts_with([' ', '\t']).then(|| rest.trim_start())?;
    read_spot(spot, scheme).map(|spot| Token::Spot(Box::new(spot)))
}

fn read_spot(text: &str, scheme: ColorScheme) -> Option<SpotInput> {
    let is_of_name = |ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '.');
    let (name, rest) = text.split_at(text.find(|ch| !is_of_name(ch)).unwrap_or(text.len()));
    let (at, rest) = match rest.find(')').filter(|_| rest.starts_with('(')) {
        Some(end) => (Some(read_position(&rest[..=end])?), rest[end + 1..].trim()),
        None => (None, rest.trim()),
    };
    let color = match rest {
        "" => WireColor::Default,
        name if name.starts_with('#') => WireColor::Rgb(as_rgb(color::parse(name, scheme)?)),
        _ => return None,
    };
    let path: Vec<_> = name.split('.').map(str::to_owned).collect();
    path.iter()
        .all(|part| !part.is_empty())
        .then_some(SpotInput { path, at, color })
}

fn as_rgb(color: crate::scene::Color) -> Color {
    Color(u32::from_be_bytes([0, color.red, color.green, color.blue]))
}

/// The farthest a place can be from its origin.
const FARTHEST: f64 = 100_000.;

fn read_number(text: &str) -> Option<f64> {
    let digits = text.trim_start_matches(['-', '+']);
    let is_number = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    let value: f64 = is_number.then(|| text.parse().ok())??;
    (value.abs() <= FARTHEST).then_some(value)
}

fn split_pair(text: &str) -> Option<(&str, &str)> {
    let inside = text.trim().strip_prefix('(')?.strip_suffix(')')?;
    let (x, y) = inside.split_once(',')?;
    Some((x.trim(), y.trim()))
}

fn read_pair(text: &str) -> Option<(f64, f64)> {
    let (x, y) = split_pair(text)?;
    Some((read_number(x)?, read_number(y)?))
}

fn read_position(text: &str) -> Option<Position> {
    let (x, y) = split_pair(text)?;
    Some(Position {
        x: read_offset(x)?,
        y: read_offset(y)?,
    })
}

/// Reads `12`, `50%` and `50%-3`.
fn read_offset(text: &str) -> Option<Offset> {
    let Some((share, shift)) = text.split_once('%') else {
        return Some(Offset {
            share: 0.,
            shift: read_number(text)?,
        });
    };
    let shift = if shift.is_empty() {
        0.
    } else {
        read_number(shift)?
    };
    Some(Offset {
        share: read_number(share)? / 100.,
        shift,
    })
}
fn admit(
    input: (&[Spanned], usize),
    body: &BodySource<'_>,
    budget: &mut Budget,
) -> Result<(), ParseFailure> {
    let (tokens, capacity) = input;
    let mut depth = 0usize;
    let mut current = 0usize;
    for (_, token, _) in tokens {
        budget.charge(1)?;
        match token {
            Token::Indent => {
                current += 1;
                depth = depth.max(current);
            }
            Token::Dedent => current = current.saturating_sub(1),
            _ => {}
        }
    }
    // Actual-table witness:4d+9 live states,6 reductions and5 expected terminals.
    let live = 4 * depth + 12;
    let slots = live.next_power_of_two().max(8) * 3 / 2;
    let symbols = std::mem::size_of::<Token>()
        + std::mem::size_of::<crate::wire::Size>()
        + std::mem::size_of::<crate::wire::Scope>()
        + 4 * std::mem::size_of::<usize>();
    let models = budget
        .limits
        .model_items
        .saturating_add(4)
        .saturating_mul(3)
        .saturating_mul(
            std::mem::size_of::<crate::wire::Block>()
                + std::mem::size_of::<crate::wire::Link>()
                + std::mem::size_of::<crate::wire::LinkInput>()
                + 512,
        );
    let bytes = capacity
        .saturating_mul(std::mem::size_of::<Spanned>())
        .saturating_add(body.adapters)
        .saturating_add(budget.limits.source_bytes.saturating_mul(64))
        .saturating_add(models)
        .saturating_add(
            slots * (symbols + 8)
                + 3 * (live + 1) * 8
                + 24 * std::mem::size_of::<String>()
                + 15 * 32,
        );
    bound(
        "wire parser retained bytes",
        bytes,
        budget
            .limits
            .source_bytes
            .saturating_mul(256)
            .saturating_add(models),
    )?;
    bound(
        "wire parser stack slots",
        slots * 2 + 3 * (live + 1) + 24,
        budget.limits.layout_work,
    )?;
    budget.charge(tokens.len().saturating_mul(8) + 15 * (live + 8) + slots * 2 + 24)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        RenderOptions,
        wire::{Direction, Size},
    };
    fn model(text: &str) -> Wire {
        super::super::test_support::body(
            (text, "wire"),
            &mut Budget::new(&RenderOptions::default()),
            parse,
        )
        .unwrap()
    }
    #[test]
    fn should_keep_scoped_identity_four_space_tab_and_remaining_space_levels() {
        // given
        let model = model(
            "* Parent\n    * Same [100x50]\n    ---\n    * Next\n* Other\n\t* Same\n* One\n * Child",
        );
        // when
        let keys = model
            .blocks
            .iter()
            .skip(1)
            .map(|b| b.key.as_str())
            .collect::<Vec<_>>();
        // then
        assert_eq!(
            keys,
            [
                "Parent",
                "Parent.Same",
                "Parent.Next",
                "Other",
                "Other.Same",
                "One",
                "One.Child"
            ]
        );
        assert_eq!(model.blocks[2].parent, 1);
        assert!(matches!(model.blocks[2].size, Size::Forced(100, 50)));
        assert!(matches!(
            model.blocks[1].placements[1],
            crate::wire::Placement::Column
        ));
        for text in [
            "    * Orphan",
            "* A\n        * Skipped",
            "* A\n---\n    * No_parent",
            "* A\n    * B\n    * B",
        ] {
            assert!(
                super::super::test_support::body(
                    (text, "wire"),
                    &mut Budget::new(&RenderOptions::default()),
                    parse
                )
                .is_err(),
                "{text}"
            );
        }
    }
    #[test]
    fn should_resolve_global_dotted_endpoints() {
        // given
        let body = "A -> B\nA --> C\nA <- B\nA(50%-3,7) <== C\n* A\n* C\n---\n* B";
        // when
        let model = model(body);
        // then
        assert_eq!(model.links[2].style.direction, Direction::Reverse);
        assert_eq!((model.links[0].from, model.links[0].to), (1, 3));
        assert_eq!(model.links[0].anchor, None);
        let x = Offset {
            share: 0.5,
            shift: -3.,
        };
        let y = Offset {
            share: 0.,
            shift: 7.,
        };
        assert_eq!(model.links[3].anchor, Some(Position { x, y }));
        assert!(matches!(model.links[3].style.kind, LinkType::Bus));
    }
    #[test]
    fn should_read_commands_that_move_the_cursor_print_and_mark() {
        // given
        let body =
            "* A\n    goto (20, 30)\n    move(-5,4)\n    print (\"hello\")\nspot A(100%,0) #red";
        // when
        let model = model(body);
        // then
        let placements = &model.blocks[1].placements;
        assert!(matches!(placements[0], Placement::Goto(20., 30.)));
        assert!(matches!(placements[1], Placement::Move(-5., 4.)));
        assert!(matches!(&placements[2], Placement::Print(text) if text == "hello"));
        assert_eq!((model.spots[0].block, model.spots[0].at.x.share), (1, 1.));
    }
    #[test]
    fn should_admit_depth64_reject65_and_bound_sizes_before_label_retention() {
        // given
        let nested = (0..64)
            .map(|depth| format!("{}* B{depth}", "    ".repeat(depth)))
            .collect::<Vec<_>>()
            .join("\n");
        // when
        let model = model(&nested);
        // then
        assert_eq!(model.blocks.last().unwrap().depth, 64);
        let excessive = format!("{nested}\n{}* B64", "    ".repeat(64));
        assert!(
            super::super::test_support::body(
                (&excessive, "wire"),
                &mut Budget::new(&RenderOptions::default()),
                parse
            )
            .is_err()
        );
        for text in [
            "* A [1234567x1]",
            "* A [100001x1]",
            "* A [0x1]",
            "* A [1x1] junk",
            "* A [1x1",
            "* A [1x1] #nocolour",
        ] {
            assert!(
                super::super::test_support::body(
                    (text, "wire"),
                    &mut Budget::new(&RenderOptions::default()),
                    parse
                )
                .is_err(),
                "{text}"
            );
        }
    }
    #[test]
    fn should_reject_direct_generated_dangling_scopes_suffixes_and_cancel_actions() {
        // given
        for tokens in [
            vec![(0, Token::Star, 1), (1, Token::Name("A".into()), 2)],
            vec![(0, Token::Dedent, 1)],
            vec![
                (0, Token::Column, 1),
                (1, Token::End, 1),
                (1, Token::Indent, 2),
            ],
        ] {
            let mut budget = Budget::new(&RenderOptions::default());
            let mut builder = Builder::new(&mut budget).unwrap();
            // when
            let result = super::super::generated_wire::WireParser::new()
                .parse(&mut builder, tokens.into_iter().map(Ok));
            // then
            assert!(result.is_err());
        }
        for checkpoint in 1..=6 {
            let mut budget = Budget::new(&RenderOptions::default());
            let tokens = vec![
                (0, Token::Star, 1),
                (1, Token::Name("A".into()), 2),
                (2, Token::End, 2),
            ];
            let mut builder = Builder::new(&mut budget).unwrap();
            builder.budget.control.cancel_after_checkpoints(checkpoint);
            let iterator = context::Checked::new(tokens, builder.budget.control.clone());
            // when
            let result =
                super::super::generated_wire::WireParser::new().parse(&mut builder, iterator);
            // then
            assert!(
                matches!(
                    result,
                    Err(lalrpop_util::ParseError::User {
                        error: ParseFailure {
                            kind: super::super::error::FailureKind::Terminal(
                                RenderError::Cancelled(_)
                            ),
                            ..
                        }
                    })
                ),
                "{checkpoint}"
            );
        }
    }

    #[test]
    fn should_cancel_long_literal_scans_and_bound_generated_entry_retention() {
        // given
        let source = format!(
            "@startwire\n* A\n---\n* B\nA -> B : {}\n@endwire",
            "x".repeat(8000)
        );
        let mut budget = Budget::new(&RenderOptions::default());
        let document = super::super::test_support::document(&source, &mut budget).unwrap();
        let mut prepared = super::super::document::parse(&document, &mut budget).unwrap();
        super::super::preamble::parse(&mut prepared, &mut budget).unwrap();
        budget.control.cancel_after_checkpoints(30);
        // when
        let result = parse_body(&prepared.body, &mut budget);
        // then
        assert!(matches!(
            result,
            Err(ParseFailure {
                kind: super::super::error::FailureKind::Terminal(RenderError::Cancelled(_)),
                ..
            })
        ));
        let mut budget = Budget::new(&RenderOptions::default());
        budget.limits.source_bytes = 1;
        assert!(admit((&[(0, Token::Star, 1)], 1), &prepared.body, &mut budget).is_err());
        let exact = "@startwire\n* A\n@endwire";
        let mut budget = Budget::new(&RenderOptions::default());
        budget.limits.source_bytes = exact.len();
        budget.limits.nesting_depth = 1;
        assert!(super::super::test_support::parse(exact, &mut budget, parse).is_ok());
    }
}
