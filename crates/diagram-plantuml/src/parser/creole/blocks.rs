//! Splits a label into lines and decides what each line is.
//! Based on PlantUML MIT CreoleContext, CreoleHorizontalLine, Parser and others. Copyright 2009-2024 Arnaud Roques.
use super::{Syntax, Token, Writer, markup};
use crate::{
    RenderError,
    creole::{CellKind, Lead, LineKind, Rule, Tint},
    style::{
        Alignment, Color,
        color::{self, ColorScheme},
    },
};

const DEEPEST_LIST: usize = 16;

pub(super) fn split_lines(text: &str, syntax: Syntax) -> (Vec<String>, Option<Alignment>) {
    let mut lines = vec![String::new()];
    let mut side = None;
    // Addresses and formulas keep their backslashes.
    let mut raw_until: Option<&str> = None;
    // A text of a single line is broken before anything looks for tables.
    let has_rows = text.contains('\n') && text.contains('|');
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        if let Some(end) = raw_until.filter(|end| rest.starts_with(end)) {
            raw_until = None;
            lines.last_mut().unwrap().push_str(end);
            rest = &rest[end.len()..];
            continue;
        }
        if raw_until.is_none()
            && syntax != Syntax::Raw
            && let Some((links, used)) = break_link(rest)
        {
            let mut links = links.into_iter();
            lines.last_mut().unwrap().extend(links.next());
            lines.extend(links);
            rest = &rest[used..];
            continue;
        }
        raw_until = raw_until.or_else(|| find_raw(rest));
        let escapes = raw_until.is_none() && syntax != Syntax::Raw;
        let in_cell =
            has_rows && rest.starts_with("\\n") && is_within_row(text, text.len() - rest.len());
        let (piece, used) = match read_escape(rest).filter(|_| escapes && !in_cell) {
            Some(escape) => escape,
            None => match read_break(rest) {
                Some(used) => (Escape::Break(None), used),
                None => (Escape::Char(ch), ch.len_utf8()),
            },
        };
        match piece {
            Escape::Char(ch) => push_char(lines.last_mut().unwrap(), ch),
            Escape::Break(chosen) => {
                side = chosen.or(side);
                lines.push(String::new());
            }
        }
        rest = &rest[used..];
    }
    (lines, side)
}

/// A link for each line of a label with breaks, and the length of the link they stand for.
fn break_link(rest: &str) -> Option<(Vec<String>, usize)> {
    let content = rest.strip_prefix("[[")?;
    let content = &content[..content.find("]]")?];
    let start = content
        .find('}')
        .map(|end| end + 1)
        .or_else(|| content.find(' '))?;
    let (address, label) = content.split_at(start);
    let is_broken = label.contains("\\n");
    let links = label
        .split("\\n")
        .map(|line| format!("[[{address} {}]]", line.trim_start()));
    is_broken.then(|| (links.collect(), content.len() + 4))
}

enum Escape {
    Char(char),
    Break(Option<Alignment>),
}

fn find_raw(rest: &str) -> Option<&'static str> {
    [("[[", "]]"), ("<math>", "</math>"), ("<latex>", "</latex>")]
        .into_iter()
        .find(|(start, end)| rest.starts_with(start) && rest.contains(end))
        .map(|(_, end)| end)
}

fn read_escape(rest: &str) -> Option<(Escape, usize)> {
    let escape = match rest.strip_prefix('\\')?.chars().next()? {
        'n' => Escape::Break(None),
        'l' => Escape::Break(Some(Alignment::Left)),
        'r' => Escape::Break(Some(Alignment::Right)),
        't' => Escape::Char('\t'),
        '\\' => Escape::Char('\\'),
        _ => return None,
    };
    Some((escape, 2))
}

fn read_break(rest: &str) -> Option<usize> {
    if rest.starts_with('\n') {
        return Some(1);
    }
    ["<br>", "<br/>", "<br />"].into_iter().find_map(|tag| {
        rest.get(..tag.len())
            .filter(|start| start.eq_ignore_ascii_case(tag))
            .map(str::len)
    })
}

fn push_char(line: &mut String, ch: char) {
    match ch {
        ch if ch.is_control() && ch != '\t' => {}
        ch => line.push(ch),
    }
}

enum Fence {
    Code,
    Embedded(usize),
}

pub(super) fn write(
    lines: &[String],
    syntax: Syntax,
    writer: &mut Writer<'_>,
) -> Result<(), RenderError> {
    let mut numbers = [0; DEEPEST_LIST];
    let mut fence = None;
    let mut index = 0;
    while let Some(line) = lines.get(index) {
        writer.budget.charge(line.len() + 1)?;
        index += 1;
        if fence.is_some() {
            fence = write_fenced(line, fence, writer)?;
            continue;
        }
        if let Some(opened) = open_fence(line, writer) {
            fence = Some(opened);
            continue;
        }
        if is_table(line) {
            let rows = lines[index..].iter().take_while(|line| is_table(line));
            let end = index + rows.count();
            write_table(&lines[index - 1..end], writer)?;
            index = end;
            continue;
        }
        let (lead, content) = classify(line, syntax);
        write_line(number(lead, &mut numbers), content, writer)?;
    }
    Ok(())
}

fn open_fence(line: &str, writer: &mut Writer<'_>) -> Option<Fence> {
    let line = line.trim();
    if line == "<code>" || line == "<latex>" {
        return Some(Fence::Code);
    }
    let name = line.strip_prefix("{{")?;
    if name.contains('}') {
        return None;
    }
    writer.remark("a diagram inside a text is shown as its source".to_owned());
    Some(Fence::Embedded(1))
}

fn write_fenced(
    line: &str,
    fence: Option<Fence>,
    writer: &mut Writer<'_>,
) -> Result<Option<Fence>, RenderError> {
    let trimmed = line.trim();
    let fence = match fence {
        Some(Fence::Embedded(1)) if trimmed == "}}" => return Ok(None),
        Some(Fence::Embedded(depth)) if trimmed == "}}" => Some(Fence::Embedded(depth - 1)),
        Some(Fence::Embedded(depth)) if trimmed.starts_with("{{") => {
            Some(Fence::Embedded(depth + 1))
        }
        Some(Fence::Code) if trimmed == "</code>" || trimmed == "</latex>" => return Ok(None),
        fence => fence,
    };
    let kind = LineKind {
        lead: Lead::Code,
        side: None,
    };
    writer.push(Token::Line(kind))?;
    writer.text(line)?;
    writer.push(Token::LineEnd)?;
    Ok(fence)
}

fn number(lead: Lead, numbers: &mut [usize; DEEPEST_LIST]) -> Lead {
    let Lead::Number { level, .. } = lead else {
        return lead;
    };
    numbers[level + 1..].fill(0);
    numbers[level] += 1;
    Lead::Number {
        level,
        number: numbers[level],
    }
}

fn classify(line: &str, syntax: Syntax) -> (Lead, &str) {
    if let Some((rule, title)) = read_rule(line) {
        return (Lead::Rule(rule), title);
    }
    if syntax == Syntax::Inline {
        return read_heading(line).unwrap_or((Lead::Plain, line));
    }
    read_list(line)
        .or_else(|| read_heading(line))
        .or_else(|| read_tree(line))
        .unwrap_or((Lead::Plain, line))
}

fn read_rule(line: &str) -> Option<(Rule, &str)> {
    if line.len() > 2 && line.bytes().all(|byte| byte == b'=') {
        return Some((Rule::Double, ""));
    }
    [
        ("--", Rule::Single),
        ("==", Rule::Double),
        ("..", Rule::Dotted),
    ]
    .into_iter()
    .find_map(|(mark, rule)| {
        let title = line.strip_prefix(mark)?.strip_suffix(mark)?;
        (!title.contains(&mark[..1])).then_some((rule, title))
    })
}

fn read_list(line: &str) -> Option<(Lead, &str)> {
    let first = line.chars().next().filter(|ch| matches!(ch, '*' | '#'))?;
    let content = line.trim_start_matches(first);
    let level = (line.len() - content.len() - 1).min(DEEPEST_LIST - 1);
    let is_item = match first {
        '*' => content.starts_with([' ', '\u{a0}']) || !content.contains('*'),
        _ => true,
    };
    if content.trim().is_empty() || !is_item {
        return None;
    }
    let lead = match first {
        '*' => Lead::Bullet(level),
        _ => Lead::Number { level, number: 0 },
    };
    Some((lead, content.trim()))
}

fn read_heading(line: &str) -> Option<(Lead, &str)> {
    let content = line.trim_start_matches('=');
    let level = (line.len() - content.len()).checked_sub(1)?;
    (!content.is_empty()).then_some((Lead::Heading(level), content.trim()))
}

fn read_tree(line: &str) -> Option<(Lead, &str)> {
    let start = line.trim_start();
    let content = start.strip_prefix("|_")?;
    let level = 1 + (line.len() - start.len()) / 2;
    Some((Lead::Tree(level.min(DEEPEST_LIST)), content))
}

fn write_line(lead: Lead, content: &str, writer: &mut Writer<'_>) -> Result<(), RenderError> {
    let (side, content) = read_side(content);
    writer.push(Token::Line(LineKind { lead, side }))?;
    markup::write(content, writer)?;
    writer.push(Token::LineEnd)
}

fn read_side(content: &str) -> (Option<Alignment>, &str) {
    [
        ("<left>", Alignment::Left),
        ("<l>", Alignment::Left),
        ("<center>", Alignment::Center),
        ("<c>", Alignment::Center),
        ("<right>", Alignment::Right),
        ("<r>", Alignment::Right),
    ]
    .into_iter()
    .find_map(|(tag, side)| Some((Some(side), content.strip_prefix(tag)?)))
    .unwrap_or((None, content))
}

/// A row of cells between bars.
pub(crate) fn is_table(line: &str) -> bool {
    let (_, cells) = read_tint(line.trim());
    cells.len() > 1 && cells.starts_with('|') && cells.ends_with('|') && !cells.starts_with("|_")
}

/// Whether the line of `text` around `place` is a table row: breaks belong to its cells.
fn is_within_row(text: &str, place: usize) -> bool {
    let start = text[..place].rfind('\n').map_or(0, |end| end + 1);
    let end = text[place..]
        .find('\n')
        .map_or(text.len(), |length| place + length);
    is_table(&text[start..end])
}

/// A leading `<#background,line>`.
fn read_tint(text: &str) -> (Tint, &str) {
    let tint = || {
        let (colors, rest) = text.strip_prefix("<#")?.split_once('>')?;
        let mut colors = colors.split(',').map(read_color);
        let background = colors.next()??;
        let line = colors.next().flatten();
        let background = Some(background);
        Some((Tint { background, line }, rest))
    };
    tint().unwrap_or((Tint::default(), text))
}

fn read_color(name: &str) -> Option<Color> {
    color::parse(name, ColorScheme::Light).map(Color::from)
}

fn write_table(lines: &[String], writer: &mut Writer<'_>) -> Result<(), RenderError> {
    writer.push(Token::Table)?;
    for line in lines {
        let (tint, cells) = read_tint(line.trim());
        writer.push(Token::Row(tint))?;
        for cell in split_cells(cells).iter().filter(|cell| !cell.is_empty()) {
            write_cell(cell, writer)?;
        }
        writer.push(Token::RowEnd)?;
    }
    writer.push(Token::TableEnd)
}

/// Bars inside links and escaped bars do not split.
fn split_cells(row: &str) -> Vec<String> {
    let mut cells = vec![String::new()];
    let mut rest = &row[1..row.len() - 1];
    while let Some(ch) = rest.chars().next() {
        let link = rest
            .strip_prefix("[[")
            .and_then(|link| link.find("]]"))
            .map(|end| end + 4);
        let used = if let Some(used) = link {
            cells.last_mut().unwrap().push_str(&rest[..used]);
            used
        } else if rest.starts_with("\\|") {
            cells.last_mut().unwrap().push('|');
            2
        } else if ch == '|' {
            cells.push(String::new());
            1
        } else {
            cells.last_mut().unwrap().push(ch);
            ch.len_utf8()
        };
        rest = &rest[used..];
    }
    cells
}

fn write_cell(cell: &str, writer: &mut Writer<'_>) -> Result<(), RenderError> {
    let (header, cell) = match cell.strip_prefix('=') {
        Some(cell) => (true, cell),
        None => (false, cell),
    };
    let (tint, cell) = read_tint(if cell.trim_start().starts_with("<#") {
        cell.trim_start()
    } else {
        cell
    });
    writer.push(Token::Cell(match header {
        true => CellKind::Header(tint),
        false => CellKind::Body(tint),
    }))?;
    for line in cell.split("\\n") {
        write_line(Lead::Plain, line, writer)?;
    }
    writer.push(Token::CellEnd)
}
