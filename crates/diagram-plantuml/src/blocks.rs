//! Finds the diagrams in a file: text outside them, several of them, missing ends, odd spacing.
//! Follows PlantUML MIT BlockUmlBuilder and ReadLineReader. Copyright 2009-2024 Arnaud Roques.
use super::{
    origin::{Line, Place},
    source::Wrapper,
};

/// One diagram as written, before preprocessing.
#[derive(Debug)]
pub(super) struct Block {
    /// The word after `@start`, in lower case.
    pub kind: String,
    /// The name or `id` given on the `@start` line.
    pub name: Option<String>,
    /// All that follows the `@start` word.
    pub options: String,
    pub start: Place,
    pub end: Place,
    pub lines: Vec<Line>,
}

#[derive(Debug, Default)]
pub(super) struct Source {
    pub blocks: Vec<Block>,
    /// Lines that belong to no diagram.
    pub outside: Vec<Line>,
}

/// The lines of a file without byte order mark, front matter and line continuations.
pub(super) fn read_lines(text: &str, file: usize) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut joins = false;
    let mut is_drawing = false;
    let text = text.trim_start_matches('\u{feff}');
    let mut rows = text
        .lines()
        .enumerate()
        .skip(front_matter(text, file))
        .peekable();
    while let Some((index, raw)) = rows.next() {
        let clean = raw
            .trim_end_matches(['\r', '\u{c}'])
            .replace('\u{2013}', "-")
            .replace(['\u{a0}', '\u{202f}'], " ");
        let before_end = rows
            .peek()
            .is_none_or(|(_, next)| next.trim_start().starts_with('@'));
        // `|\` at the end of a line draws a branch in a Git diagram.
        // In ditaa it draws a corner.
        is_drawing = match clean.trim_start() {
            text if text.starts_with("@startditaa") => true,
            text if text.starts_with("@end") => false,
            _ => is_drawing,
        };
        let continues = !before_end
            && !is_drawing
            && clean.ends_with('\\')
            && !clean.ends_with("\\\\")
            && !clean.ends_with("|\\");
        let part = clean[..clean.len() - usize::from(continues)].to_owned();
        match lines.last_mut().filter(|_| joins) {
            Some(last) => {
                last.text.push_str(&part);
                last.place.changed = true;
            }
            None => lines.push(Line {
                text: part,
                place: Place {
                    file,
                    line: index + 1,
                    changed: false,
                },
            }),
        }
        joins = continues;
    }
    lines
}

/// How many lines the YAML header of an included file takes.
fn front_matter(text: &str, file: usize) -> usize {
    if file == 0 || !text.starts_with("---") {
        return 0;
    }
    text.lines()
        .skip(1)
        .position(|line| line.trim_end() == "---")
        .map_or(0, |end| end + 2)
}

pub(super) fn split(text: &str, file: usize) -> Source {
    let mut source = Source::default();
    let mut open: Option<(Block, String)> = None;
    let mut comment = false;
    let mut paused = false;
    for line in read_lines(text, file) {
        let trimmed = line.text.trim();
        if comment || (trimmed.starts_with("/'") && !trimmed.contains("'/")) {
            comment = !trimmed.ends_with("'/") || trimmed == "/'";
        } else if let Some((prefix, kind, rest)) =
            read_start(&line.text).filter(|(_, kind, _)| open.is_none() || is_diagram(kind))
        {
            // As in PlantUML, a start line drops a diagram that has no end.
            let block = Block {
                kind,
                name: read_name(rest),
                options: rest.trim().to_owned(),
                start: line.place,
                end: line.place,
                lines: Vec::new(),
            };
            open = Some((block, prefix.to_owned()));
            continue;
        }
        let Some((block, prefix)) = &mut open else {
            source.outside.push(line);
            continue;
        };
        let text = strip_prefix(&line.text, prefix).to_owned();
        let command = text.trim_start();
        if !comment && is_end(command) {
            block.end = line.place;
            source.blocks.extend(open.take().map(|(block, _)| block));
            continue;
        }
        paused = match command.split_whitespace().next() {
            Some("@pause") => true,
            Some("@unpause") => false,
            _ => {
                block.end = line.place;
                if !paused {
                    block.lines.push(Line { text, ..line });
                }
                paused
            }
        };
    }
    source.blocks.extend(open.map(|(block, _)| block));
    source
}

/// Splits `# @startuml name` into what precedes the command, its kind and the rest.
fn read_start(text: &str) -> Option<(&str, String, &str)> {
    let at = text.find(['@', '\\'])?;
    let prefix = &text[..at];
    if prefix.len() > 8 || prefix.chars().any(char::is_alphanumeric) || prefix.contains('"') {
        return None;
    }
    let command = &text[at + 1..];
    let word = command.get(..5)?;
    if !word.eq_ignore_ascii_case("start") {
        return None;
    }
    let rest = &command[5..];
    let end = rest
        .find(|ch: char| !ch.is_ascii_alphanumeric())
        .unwrap_or(rest.len());
    let kind = rest[..end].to_ascii_lowercase();
    if kind.is_empty() {
        return None;
    }
    Some((prefix, kind, &rest[end..]))
}

fn is_end(command: &str) -> bool {
    command
        .strip_prefix(['@', '\\'])
        .and_then(|command| command.get(..3))
        .is_some_and(|word| word.eq_ignore_ascii_case("end"))
}

/// Diagrams kept in comments of other languages repeat the comment's mark on every line.
fn strip_prefix<'t>(text: &'t str, prefix: &str) -> &'t str {
    if prefix.trim().is_empty() {
        return text;
    }
    text.strip_prefix(prefix)
        .or_else(|| text.trim_start().strip_prefix(prefix.trim()))
        .unwrap_or(text)
}

fn read_name(rest: &str) -> Option<String> {
    let rest = rest.trim();
    let inner = rest.strip_prefix(['(', '{']).map(|rest| {
        let end = rest.find([')', '}']).unwrap_or(rest.len());
        &rest[..end]
    });
    let name = match inner {
        Some(options) => options
            .split(',')
            .find_map(|option| option.trim().strip_prefix("id="))?,
        None => rest,
    };
    let name = name.trim().trim_matches('"').trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// The family of a `@start` word. As in PlantUML, anything may follow a known word.
pub(super) fn find_wrapper(kind: &str) -> Option<Wrapper> {
    WRAPPERS
        .iter()
        .find(|(name, _, _)| kind.starts_with(name))
        .map(|(_, _, wrapper)| *wrapper)
}

/// `@startPlayer` inside a timing diagram names a participant.
fn is_diagram(kind: &str) -> bool {
    find_wrapper(kind).is_some() || OTHERS.iter().any(|name| kind.starts_with(name))
}

/// Kinds PlantUML knows and the engine does not draw.
const OTHERS: [&str; 4] = ["chronology", "jcckit", "def", "gitlog"];

/// The one spelling the parsers expect after `@start` and `@end`.
pub(super) fn canonical_kind(wrapper: Wrapper) -> &'static str {
    WRAPPERS
        .iter()
        .find(|(_, _, other)| *other == wrapper)
        .map_or("uml", |(_, name, _)| name)
}

const WRAPPERS: [(&str, &str, Wrapper); 28] = [
    ("uml", "uml", Wrapper::Uml),
    ("mindmap", "mindmap", Wrapper::Mindmap),
    ("wbs", "wbs", Wrapper::Wbs),
    ("json", "json", Wrapper::Json),
    ("yaml", "yaml", Wrapper::Yaml),
    ("gantt", "gantt", Wrapper::Gantt),
    ("project", "gantt", Wrapper::Gantt),
    ("salt", "salt", Wrapper::Salt),
    ("nwdiag", "nwdiag", Wrapper::Nwdiag),
    ("packetdiag", "packetdiag", Wrapper::Packet),
    ("packet", "packetdiag", Wrapper::Packet),
    ("files", "files", Wrapper::Files),
    ("board", "board", Wrapper::Board),
    ("bpm", "bpm", Wrapper::Bpm),
    ("chart", "chart", Wrapper::Chart),
    ("chen", "chen", Wrapper::Chen),
    ("creole", "creole", Wrapper::Creole),
    ("ebnf", "ebnf", Wrapper::Ebnf),
    ("flow", "flow", Wrapper::Flow),
    ("git", "git", Wrapper::Git),
    ("hcl", "hcl", Wrapper::Hcl),
    ("regex", "regex", Wrapper::Regex),
    ("wire", "wire", Wrapper::Wire),
    ("ditaa", "ditaa", Wrapper::Ditaa),
    ("dot", "dot", Wrapper::Dot),
    ("math", "math", Wrapper::Math),
    ("latex", "latex", Wrapper::Latex),
    ("sequence", "uml", Wrapper::Uml),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(lines: &[Line]) -> Vec<&str> {
        lines.iter().map(|line| line.text.as_str()).collect()
    }

    #[test]
    fn should_find_several_diagrams_among_other_text() {
        // given
        let text = "\u{feff}notes\r\n@startuml first\r\nA -> B\r\n@enduml\r\nmore\r\n  @startjson(id=second)\r\n{}\r\n@endjson\r\n";
        // when
        let source = split(text, 0);
        // then
        let found: Vec<_> = source
            .blocks
            .iter()
            .map(|block| (block.kind.as_str(), block.name.as_deref(), block.start.line))
            .collect();
        assert_eq!(
            found,
            [("uml", Some("first"), 2), ("json", Some("second"), 6)]
        );
        assert_eq!(texts(&source.blocks[0].lines), ["A -> B"]);
        assert_eq!(texts(&source.outside), ["notes", "more"]);
    }

    #[test]
    fn should_keep_the_last_diagram_without_an_end() {
        // given
        let text = "@startuml\nA -> B\n@startuml\nC -> D";
        // when
        let source = split(text, 0);
        // then
        assert_eq!(source.blocks.len(), 1);
        assert_eq!(texts(&source.blocks[0].lines), ["C -> D"]);
        assert_eq!(source.blocks[0].end.line, 4);
    }

    #[test]
    fn should_drop_the_mark_of_a_surrounding_comment() {
        // given
        let text = " * @startuml\n * A -> B\n *\n * @enduml\n */";
        // when
        let source = split(text, 0);
        // then
        assert_eq!(texts(&source.blocks[0].lines), ["A -> B", ""]);
    }

    #[test]
    fn should_ignore_commands_inside_block_comments_and_pauses() {
        // given
        let text = "@startuml\n/'\n@enduml\n'/\nA\n@pause\nB\n@unpause\nC\n@enduml";
        // when
        let source = split(text, 0);
        // then
        assert_eq!(source.blocks.len(), 1);
        assert_eq!(
            texts(&source.blocks[0].lines),
            ["/'", "@enduml", "'/", "A", "C"]
        );
    }

    #[test]
    fn should_join_continued_lines_at_the_first_one() {
        // given
        let text = "A -> B : one \\\ntwo\nC \\\\\nD";
        // when
        let lines = read_lines(text, 0);
        // then
        assert_eq!(texts(&lines), ["A -> B : one two", "C \\\\", "D"]);
        assert_eq!(lines[1].place.line, 3);
    }
}
