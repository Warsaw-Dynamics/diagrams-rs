//! What one line means to the preprocessor. Follows PlantUML MIT TLineType.
//! Copyright 2009-2024 Arnaud Roques.
use crate::origin::{Line, Place};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Text,
    Define,
    DefineLong,
    Undef,
    Assign,
    If,
    IfDefined,
    IfUndefined,
    ElseIf,
    Else,
    EndIf,
    While,
    EndWhile,
    ForEach,
    EndForEach,
    Function,
    Procedure,
    EndFunction,
    Return,
    Include(Repeat),
    IncludeSub,
    StartSub,
    EndSub,
    Theme,
    Assert,
    Exit,
    /// Directives without an effect here, such as `!log`.
    Ignored,
    Import,
}

/// What to do about a file that was included before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Repeat {
    Skip,
    Complain,
    Allow,
}

/// Words that open a directive.
const WORDS: [(&str, Command); 35] = [
    ("definelong", Command::DefineLong),
    ("define", Command::Define),
    ("undef", Command::Undef),
    ("ifdef", Command::IfDefined),
    ("ifndef", Command::IfUndefined),
    ("if", Command::If),
    ("elseif", Command::ElseIf),
    ("elif", Command::ElseIf),
    ("else", Command::Else),
    ("endif", Command::EndIf),
    ("while", Command::While),
    ("endwhile", Command::EndWhile),
    ("foreach", Command::ForEach),
    ("endforeach", Command::EndForEach),
    ("endfor", Command::EndForEach),
    ("function", Command::Function),
    ("procedure", Command::Procedure),
    ("endfunction", Command::EndFunction),
    ("endprocedure", Command::EndFunction),
    ("enddefinelong", Command::EndFunction),
    ("return", Command::Return),
    ("include_many", Command::Include(Repeat::Allow)),
    ("include_once", Command::Include(Repeat::Complain)),
    ("includeurl", Command::Include(Repeat::Skip)),
    ("includedef", Command::Include(Repeat::Skip)),
    ("includesub", Command::IncludeSub),
    ("include", Command::Include(Repeat::Skip)),
    ("import", Command::Import),
    ("startsub", Command::StartSub),
    ("endsub", Command::EndSub),
    ("theme", Command::Theme),
    ("assert", Command::Assert),
    ("exit", Command::Exit),
    ("log", Command::Ignored),
    ("dump_memory", Command::Ignored),
];

/// The command of a line and what follows its first word.
pub(super) fn classify(text: &str) -> (Command, &str) {
    let trimmed = text.trim();
    let Some(body) = trimmed.strip_prefix('!').map(str::trim_start) else {
        return (Command::Text, trimmed);
    };
    if split_assignment(body).is_some() {
        return (Command::Assign, body);
    }
    if let Some(command) = classify_function(body) {
        return (command, body);
    }
    let end = name_end(body, 0);
    let (word, rest) = body.split_at(end);
    let word = word.to_ascii_lowercase();
    let known = WORDS.iter().find(|(name, _)| *name == word);
    match known {
        Some((_, command)) => (*command, rest.trim()),
        None if word == "end" && is_function_word(rest.trim()) => (Command::EndFunction, ""),
        None => (Command::Text, trimmed),
    }
}

/// The second word of `!end function` and the like.
fn is_function_word(text: &str) -> bool {
    ["function", "procedure", "definelong"]
        .iter()
        .any(|word| text.eq_ignore_ascii_case(word))
}

/// `!unquoted final function $f` and `!function $f`.
fn classify_function(body: &str) -> Option<Command> {
    body.split_whitespace()
        .find(|word| !matches!(*word, "unquoted" | "final"))
        .and_then(|word| match word {
            "function" => Some(Command::Function),
            "procedure" => Some(Command::Procedure),
            _ => None,
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    /// Decided by what exists already.
    Any,
    Local,
    Global,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operator {
    Set,
    /// `?=`: only when the variable does not exist.
    Default,
    /// `+=`
    Add,
}

pub(super) struct Assignment<'t> {
    pub scope: Scope,
    pub name: &'t str,
    pub operator: Operator,
    pub value: &'t str,
}

/// Splits `local $name ?= value`, without its `!`.
pub(super) fn split_assignment(body: &str) -> Option<Assignment<'_>> {
    let (scope, body) = match body.split_once(char::is_whitespace) {
        Some(("local", rest)) => (Scope::Local, rest.trim_start()),
        Some(("global", rest)) => (Scope::Global, rest.trim_start()),
        _ => (Scope::Any, body),
    };
    let end = name_end(body, 0);
    let name = &body[..end];
    if name.trim_start_matches('$').is_empty() {
        return None;
    }
    let rest = body[end..].trim_start();
    let (operator, value) = if let Some(value) = rest.strip_prefix("?=") {
        (Operator::Default, value)
    } else if let Some(value) = rest.strip_prefix("+=") {
        (Operator::Add, value)
    } else {
        (Operator::Set, rest.strip_prefix('=')?)
    };
    if value.starts_with('=') {
        return None;
    }
    Some(Assignment {
        scope,
        name,
        operator,
        value: value.trim(),
    })
}

/// The end of the name at `start`: an optional `$` or `%`, then letters, digits and `_`.
pub(super) fn name_end(text: &str, start: usize) -> usize {
    let rest = &text[start..];
    let sigil = usize::from(rest.starts_with(['$', '%']));
    rest[sigil..]
        .find(|ch: char| !is_name_char(ch))
        .map_or(text.len(), |length| start + sigil + length)
}

pub(super) fn is_name_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// Drops comments: `'` lines and `/' ... '/` blocks at the start or the end of a line.
pub(super) fn strip_comments(lines: Vec<Line>) -> Vec<Line> {
    let mut inside = false;
    let mut kept = Vec::with_capacity(lines.len());
    for line in lines {
        let trimmed = line.text.trim();
        if inside {
            inside = !trimmed.ends_with("'/");
            continue;
        }
        if trimmed.starts_with('\'') {
            continue;
        }
        if let Some(comment) = trimmed.strip_prefix("/'") {
            match comment.find("'/") {
                None => inside = true,
                Some(end) if comment[end + 2..].trim().is_empty() => {}
                Some(end) => kept.push(rewrite(&line, &comment[end + 2..])),
            }
            continue;
        }
        match trimmed.rfind("/'") {
            Some(start) if trimmed.ends_with("'/") => {
                let indent = line.text.len() - line.text.trim_start().len();
                kept.push(rewrite(&line, line.text[..indent + start].trim_end()));
            }
            _ => kept.push(line),
        }
    }
    kept
}

fn rewrite(line: &Line, text: &str) -> Line {
    Line {
        text: text.to_owned(),
        place: Place {
            changed: true,
            ..line.place
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_recognise_directives_in_their_spellings() {
        for (text, expected) in [
            ("  !define X 1", Command::Define),
            ("! definelong X(a)", Command::DefineLong),
            ("!$x = 3", Command::Assign),
            ("!local $x ?= 3", Command::Assign),
            ("!global x += 3", Command::Assign),
            ("!if ($x == 3)", Command::If),
            ("!ifdef X", Command::IfDefined),
            ("!unquoted procedure $p($a)", Command::Procedure),
            ("!final unquoted function f()", Command::Function),
            ("!end procedure", Command::EndFunction),
            ("!include_many a", Command::Include(Repeat::Allow)),
            ("!pragma teoz true", Command::Text),
            ("A -> B : !if", Command::Text),
        ] {
            // given
            let text = text.to_owned();
            // when
            let (command, _) = classify(&text);
            // then
            assert_eq!(command, expected, "{text}");
        }
    }

    #[test]
    fn should_drop_comments_and_keep_the_text_beside_them() {
        // given
        let source = [
            "a",
            "' b",
            "/' c",
            "d",
            "e '/",
            "/' f '/ g",
            "h /' i '/",
            "it's /* fine */",
        ];
        let lines = source.map(Line::first).to_vec();
        // when
        let kept: Vec<_> = strip_comments(lines)
            .into_iter()
            .map(|line| line.text)
            .collect();
        // then
        assert_eq!(kept, ["a", " g", "h", "it's /* fine */"]);
    }
}
