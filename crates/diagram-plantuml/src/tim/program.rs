//! Groups lines into nested statements, so that running them needs no jumps.
use super::line::{Assignment, Command, Repeat, classify, name_end, split_assignment};
use crate::origin::Line;
use std::rc::Rc;

pub(super) type Body = Rc<[Statement]>;

#[derive(Debug)]
pub(super) enum Statement {
    Text(Line),
    /// An assignment without its `!`.
    Assign(Line),
    /// The branches in order; the first one whose test holds is run.
    If(Vec<(Test, Body)>),
    While(Line, Body),
    ForEach(Line, Body),
    Function(Rc<Function>),
    /// A macro line: everything after `!define`.
    Define(Line),
    Undef(Line),
    Return(Line),
    Include(Repeat, Line),
    IncludeSub(Line),
    Sub(String, Body),
    Theme(Line),
    Assert(Line),
    Exit,
    Import(Line),
    /// An `!endif` or the like that closes nothing.
    Stray(Line),
}

#[derive(Debug)]
pub(super) enum Test {
    Expression(Line),
    Defined(Line),
    Undefined(Line),
    Always,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Gives a value.
    Function,
    /// Writes lines.
    Procedure,
    /// `!define NAME(...)` and `!definelong`: text with the arguments filled in.
    Macro,
    /// Like `Macro`; the rest of the calling line is dropped.
    LongMacro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Quoting {
    /// Arguments are expressions.
    Expressions,
    /// Arguments are plain text, with optional quotes.
    Plain,
}

#[derive(Debug)]
pub(super) struct Parameter {
    pub name: String,
    /// An expression.
    pub default: Option<String>,
}

#[derive(Debug)]
pub(super) struct Function {
    pub name: String,
    pub parameters: Vec<Parameter>,
    pub kind: Kind,
    pub quoting: Quoting,
    pub body: Body,
}

/// Reads all of `lines`. Blocks that are still open at the end are closed there.
pub(super) fn parse(lines: &[Line]) -> Body {
    let mut reader = Reader { lines, next: 0 };
    let mut statements = Vec::new();
    while reader.next < lines.len() {
        statements.extend(reader.block(&[], 0));
        // Only a closing line that belongs to no block stops the reader early.
        if let Some(line) = reader.take() {
            statements.push(Statement::Stray(line.clone()));
        }
    }
    statements.into()
}

/// Deeper blocks are read flat, which reports their closing lines as stray.
const DEEPEST_BLOCKS: usize = 64;

struct Reader<'l> {
    lines: &'l [Line],
    next: usize,
}

impl<'l> Reader<'l> {
    fn take(&mut self) -> Option<&'l Line> {
        let line = self.lines.get(self.next)?;
        self.next += 1;
        Some(line)
    }

    /// Statements up to a line whose command is in `ends`, which is left unread.
    fn block(&mut self, ends: &[Command], depth: usize) -> Vec<Statement> {
        let mut statements = Vec::new();
        while let Some(line) = self.lines.get(self.next) {
            let (command, rest) = classify(&line.text);
            if ends.contains(&command) || is_closing(command) {
                return statements;
            }
            self.next += 1;
            let rest = with_text(line, rest);
            statements.extend(self.statement(command, (line, rest), depth));
        }
        statements
    }

    fn body(&mut self, ends: &[Command], depth: usize) -> Body {
        self.body_and_end(ends, depth).0
    }

    /// The block and the line that closed it. A closing line of another kind ends the block too,
    /// as if its own had been there, and stays unread.
    fn body_and_end(&mut self, ends: &[Command], depth: usize) -> (Body, Option<&'l Line>) {
        if depth >= DEEPEST_BLOCKS {
            return (Rc::from([]), None);
        }
        let body = self.block(ends, depth + 1);
        let end = self
            .lines
            .get(self.next)
            .filter(|line| ends.contains(&classify(&line.text).0));
        self.next += usize::from(end.is_some());
        (body.into(), end)
    }

    fn statement(
        &mut self,
        command: Command,
        (line, rest): (&Line, Line),
        depth: usize,
    ) -> Option<Statement> {
        Some(match command {
            Command::Text => Statement::Text(line.clone()),
            Command::Assign => Statement::Assign(self.assignment(rest)),
            Command::If => self.conditional(Test::Expression(rest), depth),
            Command::IfDefined => self.conditional(Test::Defined(rest), depth),
            Command::IfUndefined => self.conditional(Test::Undefined(rest), depth),
            Command::While => Statement::While(rest, self.body(&[Command::EndWhile], depth)),
            Command::ForEach => Statement::ForEach(rest, self.body(&[Command::EndForEach], depth)),
            Command::Function | Command::Procedure => self.function(command, rest, depth),
            Command::DefineLong => self.long_macro(rest, depth),
            Command::Define => Statement::Define(rest),
            Command::Undef => Statement::Undef(rest),
            Command::Return => Statement::Return(rest),
            Command::Include(repeat) => Statement::Include(repeat, rest),
            Command::IncludeSub => Statement::IncludeSub(rest),
            Command::StartSub => {
                let body = self.body(&[Command::EndSub], depth);
                Statement::Sub(rest.text, body)
            }
            Command::Theme => Statement::Theme(rest),
            Command::Assert => Statement::Assert(rest),
            Command::Exit => Statement::Exit,
            Command::Import => Statement::Import(rest),
            _ => return None,
        })
    }

    /// Joins the following lines while the value is JSON that has not ended yet.
    fn assignment(&mut self, line: Line) -> Line {
        let is_json = |assignment: Assignment<'_>| assignment.value.starts_with(['{', '[']);
        if !split_assignment(&line.text).is_some_and(is_json) {
            return line;
        }
        let mut outline = JsonOutline::default();
        outline.read(split_assignment(&line.text).map_or("", |assignment| assignment.value));
        let mut next = self.next;
        while outline.state == JsonState::Open
            && let Some(more) = self.lines.get(next)
        {
            outline.read("\n");
            outline.read(&more.text);
            next += 1;
        }
        if next == self.next || outline.state != JsonState::Closed {
            return line;
        }
        let texts = self.lines[self.next..next]
            .iter()
            .map(|more| more.text.as_str());
        let text = std::iter::once(line.text.as_str())
            .chain(texts)
            .collect::<Vec<_>>()
            .join("\n");
        self.next = next;
        with_text(&line, &text)
    }

    fn conditional(&mut self, first: Test, depth: usize) -> Statement {
        let ends = [Command::ElseIf, Command::Else, Command::EndIf];
        let mut branches = Vec::new();
        let mut test = first;
        loop {
            let (body, end) = self.body_and_end(&ends, depth);
            branches.push((test, body));
            let Some(end) = end else {
                return Statement::If(branches);
            };
            let (command, rest) = classify(&end.text);
            test = match command {
                Command::ElseIf => Test::Expression(with_text(end, rest)),
                Command::Else => Test::Always,
                _ => return Statement::If(branches),
            };
        }
    }

    fn function(&mut self, command: Command, header: Line, depth: usize) -> Statement {
        let kind = match command {
            Command::Function => Kind::Function,
            _ => Kind::Procedure,
        };
        let word = if kind == Kind::Function {
            "function"
        } else {
            "procedure"
        };
        let (modifiers, signature) = header.text.split_once(word).unwrap_or(("", ""));
        let quoting = if modifiers.contains("unquoted") {
            Quoting::Plain
        } else {
            Quoting::Expressions
        };
        let (name, parameters, tail) = split_signature(signature);
        let tail = tail.trim().trim_start_matches('!');
        let body = match tail.strip_prefix("return") {
            Some(value) => Rc::from([Statement::Return(with_text(&header, value.trim()))]),
            None => self.body(&[Command::EndFunction], depth),
        };
        Statement::Function(Rc::new(Function {
            name,
            parameters,
            kind,
            quoting,
            body,
        }))
    }

    fn long_macro(&mut self, header: Line, depth: usize) -> Statement {
        let (name, parameters, _) = split_signature(&header.text);
        Statement::Function(Rc::new(Function {
            name,
            parameters,
            kind: Kind::LongMacro,
            quoting: Quoting::Plain,
            body: self.body(&[Command::EndFunction], depth),
        }))
    }
}

fn is_closing(command: Command) -> bool {
    matches!(
        command,
        Command::ElseIf
            | Command::Else
            | Command::EndIf
            | Command::EndWhile
            | Command::EndForEach
            | Command::EndFunction
            | Command::EndSub
    )
}

pub(super) fn with_text(line: &Line, text: &str) -> Line {
    Line {
        text: text.to_owned(),
        place: line.place,
    }
}

/// Finds the end of a JSON value given piece by piece, reading each piece once.
#[derive(Default)]
struct JsonOutline {
    state: JsonState,
    depth: usize,
    is_quoted: bool,
    is_escaped: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum JsonState {
    #[default]
    Open,
    Closed,
    /// Holds something that JSON cannot.
    Broken,
}

impl JsonOutline {
    fn read(&mut self, text: &str) {
        for ch in text.chars() {
            if self.state != JsonState::Open {
                return;
            }
            self.read_char(ch);
        }
    }

    fn read_char(&mut self, ch: char) {
        if self.is_quoted {
            self.is_quoted = ch != '"' || self.is_escaped;
            self.is_escaped = ch == '\\' && !self.is_escaped;
            return;
        }
        match ch {
            '"' => self.is_quoted = true,
            '{' | '[' => self.depth += 1,
            '}' | ']' => {
                self.depth = self.depth.saturating_sub(1);
                if self.depth == 0 {
                    self.state = JsonState::Closed;
                }
            }
            ch if ch.is_whitespace() || ch.is_ascii_alphanumeric() => {}
            ',' | ':' | '.' | '+' | '-' => {}
            _ => self.state = JsonState::Broken,
        }
    }
}

/// `$name($a, $b = 1) tail`; a missing parameter list is an empty one.
pub(super) fn split_signature(text: &str) -> (String, Vec<Parameter>, &str) {
    let text = text.trim();
    let end = name_end(text, 0);
    let name = text[..end].to_owned();
    let rest = text[end..].trim_start();
    if !rest.starts_with('(') {
        return (name, Vec::new(), rest);
    }
    let Some((parameters, after)) = split_arguments(rest, 0) else {
        return (name, Vec::new(), "");
    };
    let parameters = parameters
        .into_iter()
        .map(|parameter| match parameter.split_once('=') {
            Some((name, default)) => Parameter {
                name: name.trim().to_owned(),
                default: Some(default.trim().to_owned()),
            },
            None => Parameter {
                name: parameter.trim().to_owned(),
                default: None,
            },
        })
        .collect();
    (name, parameters, &rest[after..])
}

/// Splits the parenthesised list at `open` on its outer commas; also gives the end of the list.
/// `None` when the list is not closed on this line.
pub(super) fn split_arguments(text: &str, open: usize) -> Option<(Vec<&str>, usize)> {
    let mut parts = Vec::new();
    let mut start = open + 1;
    let mut brackets = Vec::new();
    let mut quote = None;
    for (index, ch) in text[start..].char_indices() {
        let at = open + 1 + index;
        if let Some(open_quote) = quote {
            if ch == open_quote {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' if opens_quote(&text[start..at], &text[at + 1..], ch) => quote = Some(ch),
            '(' | '[' | '{' => brackets.push(ch),
            ')' if !brackets.contains(&'(') => {
                let last = &text[start..at];
                if !parts.is_empty() || !last.trim().is_empty() {
                    parts.push(last);
                }
                return Some((parts, at + 1));
            }
            ')' | ']' | '}' => {
                let partner = match ch {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                if let Some(index) = brackets.iter().rposition(|&open| open == partner) {
                    brackets.truncate(index);
                }
            }
            ',' if brackets.is_empty() => {
                parts.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    None
}

/// A quote counts at the start of an argument or after an operator, and only when it is closed.
fn opens_quote(before: &str, after: &str, quote: char) -> bool {
    let starts = match before.trim_end().chars().next_back() {
        None => true,
        Some(ch) => quote == '"' || "=+(,[{<>&|:".contains(ch),
    };
    starts && after.contains(quote)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(source: &str) -> Body {
        let lines: Vec<_> = source.lines().map(Line::first).collect();
        parse(&lines)
    }

    #[test]
    fn should_nest_blocks_and_branches() {
        // given
        let source = "!if a
!while b
x
!endwhile
!elseif c
y
!else
z
!endif
last";
        // when
        let body = program(source);
        // then
        let [Statement::If(branches), Statement::Text(last)] = &body[..] else {
            panic!("{body:?}");
        };
        assert_eq!(branches.len(), 3);
        assert!(matches!(&branches[0].1[..], [Statement::While(_, inner)] if inner.len() == 1));
        assert!(matches!(branches[2].0, Test::Always));
        assert_eq!(last.text, "last");
    }

    #[test]
    fn should_keep_stray_ends_and_close_open_blocks() {
        // given
        let source = "!endif\na\n!foreach $x in $y\nb";
        // when
        let body = program(source);
        // then
        assert!(matches!(
            &body[..],
            [Statement::Stray(_), Statement::Text(_), Statement::ForEach(_, inner)] if inner.len() == 1
        ));
    }

    #[test]
    fn should_read_signatures_and_one_line_functions() {
        // given
        let source = "!unquoted function $f($a, $b=\"x, y\") !return $a + $b\nnext";
        // when
        let body = program(source);
        // then
        let [Statement::Function(function), Statement::Text(_)] = &body[..] else {
            panic!("{body:?}");
        };
        assert_eq!(function.quoting, Quoting::Plain);
        assert_eq!(function.parameters[1].default.as_deref(), Some("\"x, y\""));
        assert!(matches!(&function.body[..], [Statement::Return(line)] if line.text == "$a + $b"));
    }

    #[test]
    fn should_join_json_over_several_lines() {
        // given
        let source = "!$x = {\n\"a\": 1\n}\nnext";
        // when
        let body = program(source);
        // then
        assert_eq!(body.len(), 2);
        assert!(matches!(&body[0], Statement::Assign(line) if line.text.ends_with('}')));
    }

    #[test]
    fn should_split_arguments_outside_quotes_and_brackets() {
        // given
        let text = "(a, \"b, c\", f(d, e), [1, 2], it's) tail";
        // when
        let (parts, end) = split_arguments(text, 0).unwrap();
        // then
        assert_eq!(parts, ["a", " \"b, c\"", " f(d, e)", " [1, 2]", " it's"]);
        assert_eq!(&text[end..], " tail");
        assert_eq!(split_arguments("(a, b", 0), None);
    }
}
