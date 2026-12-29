//! Lines that belong to the text of a note, an action or a member list, whatever they look like.

/// How many of the following lines a line owns.
pub(super) enum RawBlock {
    None,
    /// The closing line included.
    Lines(usize),
}

const MEMBER_LISTS: [&str; 19] = [
    "class",
    "interface",
    "enum",
    "annotation",
    "abstract",
    "object",
    "map",
    "json",
    "struct",
    "protocol",
    "exception",
    "metaclass",
    "stereotype",
    "dataclass",
    "record",
    "entity",
    "relationship",
    "static",
    "final",
];

const NOTES: [&str; 3] = ["note", "hnote", "rnote"];

/// The lines after `text` that it owns. A block that never closes owns nothing.
pub(super) fn find_raw_block<'t>(
    text: &str,
    following: impl Iterator<Item = &'t str> + Clone,
) -> RawBlock {
    let lower = text.to_ascii_lowercase();
    let mut words = lower.split_whitespace();
    let first = words.next().unwrap_or("");
    let first = if matches!(first, "floating" | "/") {
        words.next().unwrap_or("")
    } else {
        first
    };
    let found = if NOTES.contains(&first) && !has_colon(text) && !is_quoted_note(&lower) {
        match text.ends_with('{') {
            true => find(following, |line| line == "}"),
            false => find(following, |line| is_end(line, &NOTES)),
        }
    } else if first == "ref" && !has_colon(text) {
        find(following, |line| is_end(line, &["ref"]))
    } else if MEMBER_LISTS.contains(&first) && text.ends_with('{') {
        find_closing_brace(following)
    } else if text.starts_with(':') && !text[1..].contains(':') && !is_action_end(text) {
        find(following, is_action_end)
    } else if text.ends_with('[') {
        find(following, |line| line.ends_with(']'))
    } else if text.contains("{{") && !text.contains("}}") {
        find(following, |line| line.contains("}}"))
    } else {
        None
    };
    found.map_or(RawBlock::None, RawBlock::Lines)
}

fn find<'t>(
    mut following: impl Iterator<Item = &'t str>,
    is_last: impl Fn(&str) -> bool,
) -> Option<usize> {
    following.position(is_last).map(|index| index + 1)
}

fn find_closing_brace<'t>(following: impl Iterator<Item = &'t str>) -> Option<usize> {
    let mut depth = 1usize;
    for (index, line) in following.enumerate() {
        depth += usize::from(line.ends_with('{'));
        depth -= usize::from(line.starts_with('}'));
        if depth == 0 {
            return Some(index + 1);
        }
    }
    None
}

/// `note "text" as N` is complete on its own.
fn is_quoted_note(lower: &str) -> bool {
    lower
        .split_once("note")
        .is_some_and(|(_, rest)| rest.trim_start().starts_with('"'))
}

/// A colon that starts text: outside quotes and links, and not the `::` of a member.
fn has_colon(text: &str) -> bool {
    let mut is_quoted = false;
    let bytes = text.as_bytes();
    let link = text.find("[[").unwrap_or(text.len());
    (0..link).any(|index| {
        is_quoted ^= bytes[index] == b'"';
        let is_double =
            bytes.get(index + 1) == Some(&b':') || index > 0 && bytes[index - 1] == b':';
        !is_quoted && bytes[index] == b':' && !is_double
    })
}

fn is_end(line: &str, names: &[&str]) -> bool {
    let lower = line.to_ascii_lowercase();
    lower
        .strip_prefix("end")
        .is_some_and(|rest| names.contains(&rest.trim()))
}

fn is_action_end(line: &str) -> bool {
    line.ends_with([';', '|', '<', '>', '/', '\\', ']', '}'])
}
