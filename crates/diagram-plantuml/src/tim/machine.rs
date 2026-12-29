//! Runs preprocessor statements. Scoping, calls and includes follow PlantUML MIT TContext and TMemory.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    line::{Operator, Repeat, Scope, is_name_char, name_end, split_assignment, strip_comments},
    program::{
        self, Body, Function, Kind, Quoting, Statement, Test, split_arguments, split_signature,
        with_text,
    },
    value::{Json, Value},
};
use crate::{
    RenderError, blocks,
    budget::{Budget, bound},
    library,
    origin::{Line, Place, describe},
};
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

/// Calls, nested expressions and includes on the stack at once.
const DEEPEST_CALLS: usize = 200;
const DEEPEST_INCLUDES: usize = 32;
/// Bytes of a value that cost as much work as a statement; this bounds the memory that values take together.
pub(super) const COPIED_PER_STEP: usize = 16;
/// Bytes read in search of the end of an argument list that cost as much.
const SEARCHED_PER_STEP: usize = 256;
/// Enough to tell what went wrong; the rest is counted.
const MOST_DIAGNOSTICS: usize = 50;

pub(super) enum Called {
    Value(Value),
    /// The lines a procedure or macro wrote.
    Lines(Vec<String>),
    Unknown,
}

enum Flow {
    Next,
    Return(Value),
    Exit,
}

pub(super) struct Machine<'b> {
    pub(super) budget: &'b mut Budget,
    steps: usize,
    depth: usize,
    place: Place,
    globals: HashMap<String, Value>,
    /// Variables of the running calls, innermost last.
    locals: Vec<HashMap<String, Value>>,
    functions: HashMap<String, Vec<Rc<Function>>>,
    subs: HashMap<String, Vec<Body>>,
    output: Vec<Line>,
    output_bytes: usize,
    files: Vec<String>,
    /// The files being read, by index, innermost last.
    reading: Vec<usize>,
    included: HashSet<String>,
    included_bytes: usize,
    pub(super) theme: Option<String>,
    pub(super) random: u64,
    diagnostics: Vec<String>,
}

pub(crate) struct Expanded {
    pub lines: Vec<Line>,
    pub files: Vec<String>,
    pub diagnostics: Vec<String>,
}

/// Runs the lines of one diagram, without its `@start` and `@end` lines.
pub(crate) fn run(lines: Vec<Line>, budget: &mut Budget) -> Result<Expanded, RenderError> {
    let main = budget.source_name().unwrap_or("").to_owned();
    let mut machine = Machine {
        budget,
        steps: 0,
        depth: 0,
        place: Place::default(),
        globals: HashMap::new(),
        locals: Vec::new(),
        functions: HashMap::new(),
        subs: HashMap::new(),
        output: Vec::new(),
        output_bytes: 0,
        files: vec![main],
        reading: vec![0],
        included: HashSet::new(),
        included_bytes: 0,
        theme: None,
        random: 0x9e37_79b9_7f4a_7c15,
        diagnostics: Vec::new(),
    };
    let body = program::parse(&strip_comments(lines));
    machine.execute(&body)?;
    Ok(Expanded {
        lines: machine.output,
        files: machine.files,
        diagnostics: machine.diagnostics,
    })
}

impl Machine<'_> {
    /// Counts work, so that every loop and recursion ends.
    pub(super) fn step(&mut self, units: usize) -> Result<(), RenderError> {
        let before = self.steps;
        self.steps = self.steps.saturating_add(units);
        bound(
            "preprocessor work units",
            self.steps,
            self.budget.limits.layout_work,
        )
        .map_err(|error| match error {
            RenderError::Backend(detail) => {
                RenderError::Backend(format!("{detail} at {}", self.describe_place()))
            }
            other => other,
        })?;
        if before / 256 != self.steps / 256 {
            self.budget.checkpoint()?;
        }
        Ok(())
    }

    pub(super) fn enter(&mut self) -> Result<(), RenderError> {
        if self.depth >= DEEPEST_CALLS {
            return Err(self.error(format!("calls are nested deeper than {DEEPEST_CALLS}")));
        }
        self.depth += 1;
        Ok(())
    }

    pub(super) fn leave(&mut self) {
        self.depth -= 1;
    }

    pub(super) fn place(&self) -> Place {
        self.place
    }

    pub(super) fn describe_place(&self) -> String {
        describe(self.place, &self.files)
    }

    pub(super) fn report(&mut self, message: &str) {
        if self.diagnostics.len() < MOST_DIAGNOSTICS {
            let place = self.describe_place();
            self.diagnostics
                .push(format!("PlantUML at {place}: {message}"));
        }
    }

    fn execute(&mut self, body: &Body) -> Result<Flow, RenderError> {
        for statement in body.iter() {
            self.step(1)?;
            match self.perform(statement)? {
                Flow::Next => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Next)
    }

    /// Inside a call, errors and generated lines belong to the line of the call.
    fn stand_at(&mut self, line: &Line) {
        if self.locals.is_empty() {
            self.place = line.place;
        }
    }

    fn perform(&mut self, statement: &Statement) -> Result<Flow, RenderError> {
        match statement {
            Statement::Text(line) => self.write(line)?,
            Statement::Assign(line) => self.assign(line)?,
            Statement::If(branches) => return self.choose(branches),
            Statement::While(test, body) => return self.repeat(test, body),
            Statement::ForEach(header, body) => return self.for_each(header, body),
            Statement::Function(function) => self.define_function(function.clone()),
            Statement::Define(line) => self.define(line)?,
            Statement::Undef(line) => self.undefine(line.text.trim()),
            Statement::Return(line) => {
                self.stand_at(line);
                return self.evaluate(&line.text).map(Flow::Return);
            }
            Statement::Include(repeat, line) => return self.include(*repeat, line),
            Statement::IncludeSub(line) => return self.include_sub(line),
            Statement::Sub(name, body) => {
                let subs = self.subs.entry(name.clone()).or_default();
                subs.push(body.clone());
                return self.execute(body);
            }
            Statement::Theme(line) => return self.apply_theme(line),
            Statement::Assert(line) => self.check(line)?,
            Statement::Exit => return Ok(Flow::Exit),
            Statement::Import(line) => {
                self.stand_at(line);
                self.report(&format!("!import {:?} is not supported", line.text));
            }
            Statement::Stray(line) => {
                self.stand_at(line);
                self.report(&format!("{:?} closes nothing", line.text.trim()));
            }
        }
        Ok(Flow::Next)
    }

    fn choose(&mut self, branches: &[(Test, Body)]) -> Result<Flow, RenderError> {
        for (test, body) in branches {
            if self.holds(test)? {
                return self.execute(body);
            }
        }
        Ok(Flow::Next)
    }

    fn holds(&mut self, test: &Test) -> Result<bool, RenderError> {
        match test {
            Test::Expression(line) => {
                self.stand_at(line);
                let text = line.text.trim().trim_end_matches(" then");
                Ok(self.evaluate(text)?.is_true())
            }
            Test::Defined(line) => {
                self.stand_at(line);
                self.is_defined(&line.text)
            }
            Test::Undefined(line) => {
                self.stand_at(line);
                Ok(!self.is_defined(&line.text)?)
            }
            Test::Always => Ok(true),
        }
    }

    fn repeat(&mut self, test: &Line, body: &Body) -> Result<Flow, RenderError> {
        loop {
            self.stand_at(test);
            if !self.evaluate(&test.text)?.is_true() {
                return Ok(Flow::Next);
            }
            match self.execute(body)? {
                Flow::Next => {}
                other => return Ok(other),
            }
        }
    }

    fn for_each(&mut self, header: &Line, body: &Body) -> Result<Flow, RenderError> {
        self.stand_at(header);
        let text = header.text.trim();
        let text = match text
            .strip_prefix('(')
            .and_then(|text| text.strip_suffix(')'))
        {
            Some(inner) => inner.trim(),
            None => text,
        };
        let end = name_end(text, 0);
        let name = &text[..end];
        let Some(list) = text[end..].trim_start().strip_prefix("in") else {
            return Err(self.error(format!("!foreach needs \"$item in $list\", not {text:?}")));
        };
        let items = match self.evaluate(list)? {
            Value::Json(Json::Array(items)) => items.into_iter().map(Value::from).collect(),
            Value::Json(Json::Object(entries)) => entries
                .into_iter()
                .map(|(key, _)| Value::Text(key))
                .collect(),
            Value::Text(text) if text.is_empty() => Vec::new(),
            other => vec![other],
        };
        for item in items {
            self.step(1)?;
            self.set(Scope::Any, name, item);
            match self.execute(body)? {
                Flow::Next => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Next)
    }

    fn check(&mut self, line: &Line) -> Result<(), RenderError> {
        self.stand_at(line);
        let (test, message) = line.text.rsplit_once(" : ").unwrap_or((&line.text, ""));
        if self.evaluate(test)?.is_true() {
            return Ok(());
        }
        let message = self.evaluate(message)?;
        Err(self.error(format!("!assert {test:?} failed: {message}")))
    }

    // Variables

    pub(super) fn variable(&self, name: &str) -> Option<Value> {
        self.locals
            .last()
            .and_then(|locals| locals.get(name))
            .or_else(|| self.globals.get(name))
            .cloned()
    }

    pub(super) fn set(&mut self, scope: Scope, name: &str, value: Value) {
        let is_global = scope == Scope::Global || self.globals.contains_key(name);
        match self.locals.last_mut() {
            Some(locals) if scope == Scope::Local || locals.contains_key(name) || !is_global => {
                locals.insert(name.to_owned(), value);
            }
            _ => {
                self.globals.insert(name.to_owned(), value);
            }
        }
    }

    fn assign(&mut self, line: &Line) -> Result<(), RenderError> {
        self.stand_at(line);
        let Some(assignment) = split_assignment(&line.text) else {
            return Ok(());
        };
        let current = self.variable(assignment.name);
        let value = match (assignment.operator, current) {
            (Operator::Default, Some(_)) => return Ok(()),
            (Operator::Add, Some(current)) => match (current, self.evaluate(assignment.value)?) {
                (Value::Int(left), Value::Int(right)) => Value::Int(left.saturating_add(right)),
                (left, right) => Value::Text(format!("{left}{right}")),
            },
            _ => self.evaluate(assignment.value)?,
        };
        self.check_size(&value)?;
        self.set(assignment.scope, assignment.name, value);
        Ok(())
    }

    /// Keeps doubling values from filling the memory before the steps run out.
    pub(super) fn check_size(&mut self, value: &Value) -> Result<(), RenderError> {
        let length = match value {
            Value::Int(_) => 0,
            Value::Text(text) => text.len(),
            Value::Json(json) => json.to_string().len(),
        };
        bound(
            "preprocessor value bytes",
            length,
            self.budget.limits.source_bytes,
        )?;
        self.step(value.weigh() / COPIED_PER_STEP)
    }

    /// The argument list at `open` and its end; `None` when it is not closed.
    pub(super) fn arguments<'t>(
        &mut self,
        text: &'t str,
        open: usize,
    ) -> Result<Option<(Vec<&'t str>, usize)>, RenderError> {
        let found = split_arguments(text, open);
        let end = found.as_ref().map_or(text.len(), |(_, end)| *end);
        self.step((end - open) / SEARCHED_PER_STEP)?;
        Ok(found)
    }

    fn undefine(&mut self, name: &str) {
        self.globals.remove(name);
        self.functions.remove(name);
        if let Some(locals) = self.locals.last_mut() {
            locals.remove(name);
        }
    }

    // Functions

    fn define(&mut self, line: &Line) -> Result<(), RenderError> {
        self.stand_at(line);
        let text = line.text.trim();
        let end = name_end(text, 0);
        if text[end..].starts_with('(') {
            let (name, parameters, tail) = split_signature(text);
            self.define_function(Rc::new(Function {
                name,
                parameters,
                kind: Kind::Macro,
                quoting: Quoting::Plain,
                body: Rc::from([Statement::Text(with_text(line, tail.trim()))]),
            }));
            return Ok(());
        }
        let value = self.fill(text[end..].trim())?;
        self.globals
            .insert(text[..end].to_owned(), Value::Text(value));
        Ok(())
    }

    /// Replaces a function of the same name and number of parameters.
    fn define_function(&mut self, function: Rc<Function>) {
        let same = self.functions.entry(function.name.clone()).or_default();
        same.retain(|old| old.parameters.len() != function.parameters.len());
        same.push(function);
    }

    pub(super) fn is_callable(&self, name: &str) -> bool {
        self.functions.contains_key(name) || super::builtin::is_known(name)
    }

    pub(super) fn call(&mut self, name: &str, arguments: &[&str]) -> Result<Called, RenderError> {
        let Some(overloads) = self.functions.get(name) else {
            let values = arguments
                .iter()
                .map(|argument| self.evaluate(argument))
                .collect::<Result<Vec<_>, _>>()?;
            return self.call_builtin(name, values);
        };
        let overloads = overloads.clone();
        let quoting = overloads
            .first()
            .map_or(Quoting::Plain, |first| first.quoting);
        let mut given = Vec::new();
        for argument in arguments {
            let (keyword, text) = split_keyword(argument, &overloads);
            let value = match quoting {
                Quoting::Expressions => self.evaluate(text)?,
                Quoting::Plain => Value::Text(self.fill(unquote(text.trim()))?),
            };
            given.push((keyword.map(str::to_owned), value));
        }
        self.call_overload(&overloads, given)
    }

    /// Calls the user's function `name` with values, as `%call_user_func` does.
    pub(super) fn call_with(
        &mut self,
        name: &str,
        values: Vec<Value>,
    ) -> Result<Called, RenderError> {
        match self.functions.get(name).cloned() {
            Some(overloads) => {
                let given = values.into_iter().map(|value| (None, value)).collect();
                self.call_overload(&overloads, given)
            }
            None => self.call_builtin(name, values),
        }
    }

    fn call_overload(
        &mut self,
        overloads: &[Rc<Function>],
        given: Vec<(Option<String>, Value)>,
    ) -> Result<Called, RenderError> {
        let exact = overloads
            .iter()
            .find(|function| function.parameters.len() == given.len());
        let chosen = exact
            .filter(|function| covers(function, &given))
            .or_else(|| overloads.iter().find(|function| covers(function, &given)));
        match chosen {
            Some(function) => self.invoke(function, given),
            None => Ok(Called::Unknown),
        }
    }

    fn invoke(
        &mut self,
        function: &Rc<Function>,
        given: Vec<(Option<String>, Value)>,
    ) -> Result<Called, RenderError> {
        self.enter()?;
        self.step(1 + given.len())?;
        let (named, positional): (Vec<_>, Vec<_>) = given
            .into_iter()
            .partition(|(keyword, _)| keyword.is_some());
        let mut locals: HashMap<_, _> = named
            .into_iter()
            .filter_map(|(keyword, value)| Some((keyword?, value)))
            .collect();
        let mut positional = positional.into_iter().map(|(_, value)| value);
        self.locals.push(HashMap::new());
        for parameter in &function.parameters {
            if locals.contains_key(&parameter.name) {
                continue;
            }
            let value = match (positional.next(), &parameter.default) {
                (Some(value), _) => value,
                (None, Some(default)) => self.evaluate(default)?,
                (None, None) => Value::text(""),
            };
            locals.insert(parameter.name.clone(), value);
        }
        if let Some(frame) = self.locals.last_mut() {
            *frame = locals;
        }
        let outer = std::mem::take(&mut self.output);
        let flow = self.execute(&function.body)?;
        let lines = std::mem::replace(&mut self.output, outer);
        self.locals.pop();
        self.leave();
        match (function.kind, flow) {
            (Kind::Function, Flow::Return(value)) => Ok(Called::Value(value)),
            (Kind::Function, _) => Err(self.error(format!(
                "function {:?} ended without !return",
                function.name
            ))),
            _ => Ok(Called::Lines(
                lines.into_iter().map(|line| line.text).collect(),
            )),
        }
    }

    // Text

    fn write(&mut self, line: &Line) -> Result<(), RenderError> {
        self.stand_at(line);
        let expanded = self.expand(&line.text)?;
        if let [only] = expanded.as_slice()
            && only.trim().is_empty()
            && !line.text.trim().is_empty()
        {
            return Ok(());
        }
        let is_same = matches!(expanded.as_slice(), [only] if *only == line.text);
        let place = Place {
            changed: self.place.changed || !is_same || !self.locals.is_empty(),
            ..self.place
        };
        for text in expanded {
            self.output_bytes += text.len() + 1;
            bound(
                "preprocessed source bytes",
                self.output_bytes,
                self.budget.limits.source_bytes.saturating_mul(16),
            )?;
            self.output.push(Line { text, place });
        }
        Ok(())
    }

    /// `text` with variables and calls replaced, on one line.
    pub(super) fn fill(&mut self, text: &str) -> Result<String, RenderError> {
        Ok(self.expand(text)?.join("\n"))
    }

    /// `text` with variables and calls replaced; procedures may add lines.
    fn expand(&mut self, text: &str) -> Result<Vec<String>, RenderError> {
        self.step(text.len() + 1)?;
        let mut lines = vec![String::with_capacity(text.len())];
        let mut at = 0;
        while let Some(ch) = text[at..].chars().next() {
            // The n of a written line break is not the start of a name.
            if text[at..].starts_with("\\n") {
                push(&mut lines, "\\n");
                at += 2;
                continue;
            }
            if !is_name_char(ch) && !matches!(ch, '$' | '%') {
                push(&mut lines, ch.encode_utf8(&mut [0; 4]));
                at += ch.len_utf8();
                continue;
            }
            let end = name_end(text, at);
            match self.expand_name(text, (at, end), &mut lines)? {
                Some(next) => at = next,
                // A name can follow the sign without it, as in `<$sprite>`.
                None if ch == '$' && self.variable(&text[at + 1..end]).is_some() => {
                    push(&mut lines, "$");
                    at += 1;
                }
                None => {
                    push(&mut lines, &text[at..end]);
                    at = end;
                }
            }
        }
        Ok(lines)
    }

    /// Replaces the name in `range`; gives the place to go on from, or `None` for a plain word.
    fn expand_name(
        &mut self,
        text: &str,
        range: (usize, usize),
        lines: &mut Vec<String>,
    ) -> Result<Option<usize>, RenderError> {
        let (start, end) = range;
        let name = &text[start..end];
        if text[end..].starts_with('(')
            && self.is_callable(name)
            && let Some((arguments, after)) = self.arguments(text, end)?
        {
            match self.call(name, &arguments)? {
                Called::Unknown => {}
                Called::Value(value) => {
                    let (value, length) = self.follow_path(value, &text[after..])?;
                    self.step(value.weigh() / COPIED_PER_STEP)?;
                    append_value(lines, &value, &text[after + length..]);
                    return Ok(Some(after + length));
                }
                Called::Lines(written) => {
                    append(lines, &written);
                    let is_long = self
                        .functions
                        .get(name)
                        .is_some_and(|same| same[0].kind == Kind::LongMacro);
                    return Ok(Some(if is_long { text.len() } else { after }));
                }
            }
        }
        let Some(value) = self.variable(name) else {
            return Ok(None);
        };
        let (value, length) = self.follow_path(value, &text[end..])?;
        self.step(value.weigh() / COPIED_PER_STEP)?;
        if let Some(last) = lines.last_mut()
            && last.ends_with("##")
        {
            last.truncate(last.len() - 2);
        }
        let next = end + length;
        append_value(lines, &value, &text[next..]);
        let glue = if text[next..].starts_with("##") { 2 } else { 0 };
        Ok(Some(next + glue))
    }

    // Files

    fn include(&mut self, repeat: Repeat, line: &Line) -> Result<Flow, RenderError> {
        self.stand_at(line);
        let target = self.fill(unquote(line.text.trim()))?;
        let target = target.trim();
        // `!include file!part` names a diagram or a part of the file.
        let (path, part) = match target.rsplit_once('!') {
            Some((path, part)) if !path.is_empty() => (path, Some(part.trim())),
            _ => (target, None),
        };
        let Some((name, text)) = self.fetch(path)? else {
            return Ok(Flow::Next);
        };
        let key = format!("{name}!{}", part.unwrap_or(""));
        if self.included.contains(&key) {
            match repeat {
                Repeat::Skip => return Ok(Flow::Next),
                Repeat::Complain => {
                    self.report(&format!("!include_once found {path:?} included already"));
                    return Ok(Flow::Next);
                }
                Repeat::Allow => {}
            }
        }
        self.included.insert(key);
        self.run_file(&name, |file| select_part(&text, part, file))
    }

    fn include_sub(&mut self, line: &Line) -> Result<Flow, RenderError> {
        self.stand_at(line);
        let target = self.fill(unquote(line.text.trim()))?;
        let Some((path, sub)) = target.rsplit_once('!') else {
            return self.run_sub(target.trim());
        };
        let Some((name, text)) = self.fetch(path.trim())? else {
            return Ok(Flow::Next);
        };
        let sub = sub.trim();
        self.run_file(&name, |file| select_sub(&text, sub, file))
    }

    fn run_sub(&mut self, name: &str) -> Result<Flow, RenderError> {
        let Some(bodies) = self.subs.get(name).cloned() else {
            self.report(&format!("no !startsub {name:?} before this line"));
            return Ok(Flow::Next);
        };
        self.enter()?;
        for body in bodies {
            self.execute(&body)?;
        }
        self.leave();
        Ok(Flow::Next)
    }

    /// The name and text behind `path`, or `None` after reporting why there is none.
    pub(super) fn fetch(&mut self, path: &str) -> Result<Option<(String, String)>, RenderError> {
        let from = self.reading.last().map(|&file| self.files[file].clone());
        let from = from.filter(|name| !name.is_empty());
        match self.budget.include(path, from.as_deref()) {
            Ok(source) => {
                self.included_bytes += source.text.len();
                let limit = self.budget.limits.source_bytes.saturating_mul(16);
                bound("included source bytes", self.included_bytes, limit)?;
                Ok(Some((source.name, source.text)))
            }
            Err(RenderError::Cancelled(reason)) => Err(RenderError::Cancelled(reason)),
            Err(error) => {
                let reason = match error {
                    RenderError::ExternalResource(reason) => reason,
                    other => other.to_string(),
                };
                self.report(&format!("left out !include {path:?}: {reason}"));
                Ok(None)
            }
        }
    }

    /// Runs the lines `select` finds in the file `name`; `select` gets the file's index.
    fn run_file(
        &mut self,
        name: &str,
        select: impl FnOnce(usize) -> Option<Vec<Line>>,
    ) -> Result<Flow, RenderError> {
        let known = self.files.iter().skip(1).position(|file| file == name);
        let file = known.map_or(self.files.len(), |index| index + 1);
        if known.is_none() {
            self.files.push(name.to_owned());
        }
        if self.reading.contains(&file) {
            self.report(&format!("left out {name:?}: it includes itself"));
            return Ok(Flow::Next);
        }
        if self.reading.len() >= DEEPEST_INCLUDES {
            self.report(&format!(
                "left out {name:?}: includes are nested too deeply"
            ));
            return Ok(Flow::Next);
        }
        let Some(lines) = select(file) else {
            self.report(&format!("{name:?} has no part of that name"));
            return Ok(Flow::Next);
        };
        self.step(lines.len())?;
        let place = self.place;
        self.reading.push(file);
        self.enter()?;
        let flow = self.execute(&program::parse(&strip_comments(lines)))?;
        self.leave();
        self.reading.pop();
        self.place = place;
        Ok(flow)
    }

    fn apply_theme(&mut self, line: &Line) -> Result<Flow, RenderError> {
        self.stand_at(line);
        let target = self.fill(line.text.trim())?;
        let (name, folder) = match target.split_once(" from ") {
            Some((name, folder)) => (name.trim(), Some(unquote(folder.trim()))),
            None => (target.trim(), None),
        };
        self.theme = Some(name.to_owned());
        let fetched = match folder {
            None => {
                library::find_theme(name).map(|text| (format!("theme {name}"), text.to_owned()))
            }
            Some(folder) => self.fetch(&theme_path(folder, name))?,
        };
        let Some((file, text)) = fetched else {
            if folder.is_none() {
                self.report(&format!("theme {name:?} is not available"));
            }
            return Ok(Flow::Next);
        };
        self.run_file(&file, |file| select_part(&text, None, file))
    }
}

fn theme_path(folder: &str, name: &str) -> String {
    let file = format!("puml-theme-{name}.puml");
    match folder.strip_suffix('>') {
        Some(library) => format!("{library}/{file}>"),
        None => format!("{}/{file}", folder.trim_end_matches('/')),
    }
}

/// The lines of an included file: one of its diagrams when it holds any, else the whole of it.
fn select_part(text: &str, part: Option<&str>, file: usize) -> Option<Vec<Line>> {
    let source = blocks::split(text, file);
    match part {
        None if source.blocks.is_empty() => Some(source.outside),
        None => source.blocks.into_iter().next().map(|block| block.lines),
        Some(part) => {
            let index = part.parse::<usize>().ok();
            let found = source
                .blocks
                .into_iter()
                .enumerate()
                .find(|(at, block)| Some(*at) == index || block.name.as_deref() == Some(part));
            found
                .map(|(_, block)| block.lines)
                .or_else(|| select_sub(text, part, file))
        }
    }
}

/// The lines between `!startsub name` and `!endsub`, wherever they stand.
fn select_sub(text: &str, name: &str, file: usize) -> Option<Vec<Line>> {
    let mut inside = false;
    let mut lines = Vec::new();
    for line in blocks::read_lines(text, file) {
        let trimmed = line.text.trim();
        if let Some(started) = trimmed.strip_prefix("!startsub") {
            inside |= started.trim() == name;
        } else if trimmed.starts_with("!endsub") {
            inside = false;
        } else if inside {
            lines.push(line);
        }
    }
    (!lines.is_empty()).then_some(lines)
}

fn covers(function: &Function, given: &[(Option<String>, Value)]) -> bool {
    let named: HashSet<&str> = given.iter().filter_map(|(key, _)| key.as_deref()).collect();
    let positional = given.iter().filter(|(key, _)| key.is_none()).count();
    let open = function
        .parameters
        .iter()
        .filter(|parameter| !named.contains(parameter.name.as_str()));
    open.clone().count() >= positional
        && open
            .skip(positional)
            .all(|parameter| parameter.default.is_some())
}

/// `$name = value` as a keyword argument, when some overload has that parameter.
fn split_keyword<'t>(argument: &'t str, overloads: &[Rc<Function>]) -> (Option<&'t str>, &'t str) {
    let trimmed = argument.trim();
    let end = name_end(trimmed, 0);
    let name = &trimmed[..end];
    let value = trimmed[end..].trim_start().strip_prefix('=');
    let is_parameter = overloads
        .iter()
        .flat_map(|function| &function.parameters)
        .any(|parameter| parameter.name == name);
    match value {
        Some(value) if is_parameter && !value.starts_with('=') => (Some(name), value),
        _ => (None, argument),
    }
}

fn unquote(text: &str) -> &str {
    ['"', '\'']
        .into_iter()
        .find_map(|quote| {
            let inner = text.strip_prefix(quote)?.strip_suffix(quote)?;
            (!inner.contains(quote)).then_some(inner)
        })
        .unwrap_or(text)
}

fn push(lines: &mut [String], text: &str) {
    if let Some(last) = lines.last_mut() {
        last.push_str(text);
    }
}

/// What `%breakline` gives: the only character in a value that starts a new line of source.
pub(super) const LINE_BREAK: char = '\u{e103}';
const LINE_BREAK_TEXT: &str = "\u{e103}";

/// Adds a value before `rest`. A value that is all of its line brings lines of its own;
/// elsewhere its line breaks become written ones, which labels understand.
fn append_value(lines: &mut Vec<String>, value: &Value, rest: &str) {
    let is_alone = rest.trim().is_empty() && lines.iter().all(|line| line.trim().is_empty());
    let text = value
        .to_string()
        .replace('\n', if is_alone { LINE_BREAK_TEXT } else { "\\n" });
    let added: Vec<_> = text.split(LINE_BREAK).map(str::to_owned).collect();
    append(lines, &added);
}

/// Adds lines of source; the first goes on from the last one of `lines`.
fn append(lines: &mut Vec<String>, added: &[String]) {
    for (index, line) in added.iter().enumerate() {
        if index > 0 {
            lines.push(String::new());
        }
        push(lines, line);
    }
}
