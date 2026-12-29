//! The preprocessor's own `%` functions. Results follow PlantUML MIT net.sourceforge.plantuml.tim.builtin.
//! Copyright 2009-2024 Arnaud Roques. None of them reads the system: files, dates and variables of the
//! environment give what the host passed in, or the empty answer.
use super::{
    date,
    line::Scope,
    machine::{Called, LINE_BREAK, Machine},
    value::{Json, Value, parse_json},
};
use crate::{
    RenderError, library,
    scene::Color,
    style::color::{self, ColorScheme},
};

const NAMES: [&str; 78] = [
    "and",
    "backslash",
    "boolval",
    "breakline",
    "call_user_func",
    "chr",
    "darken",
    "date",
    "dec2hex",
    "dirpath",
    "dollar",
    "eval",
    "false",
    "feature",
    "file_exists",
    "filedate",
    "filename",
    "filename_no_extension",
    "function_exists",
    "get_all_stdlib",
    "get_all_theme",
    "get_current_theme",
    "get_json_keys",
    "get_json_key",
    "get_json_type",
    "json_type",
    "get_stdlib",
    "get_variable_value",
    "getenv",
    "hex2dec",
    "hsl_color",
    "intval",
    "invoke_procedure",
    "is_dark",
    "is_light",
    "json_add",
    "json_key_exists",
    "json_merge",
    "json_remove",
    "json_set",
    "left_align",
    "lighten",
    "load_json",
    "lower",
    "mod",
    "n",
    "nand",
    "newline",
    "nor",
    "not",
    "now",
    "nxor",
    "or",
    "ord",
    "percent",
    "random",
    "retrieve_procedure",
    "retrieve_procedure_return",
    "reverse_color",
    "reverse_hsluv_color",
    "right_align",
    "set_variable_value",
    "size",
    "splitstr",
    "splitstr_regex",
    "str2json",
    "string",
    "strlen",
    "strpos",
    "substr",
    "tab",
    "true",
    "upper",
    "variable_exists",
    "version",
    "xargs",
    "xor",
    "load_data",
];

/// The PlantUML version whose behaviour the engine follows.
const VERSION: &str = "1.2026.9";

pub(super) fn is_known(name: &str) -> bool {
    name.strip_prefix('%')
        .is_some_and(|name| NAMES.contains(&name.to_ascii_lowercase().as_str()))
}

/// Arguments by position. Missing ones read as empty.
struct Arguments(Vec<Value>);

impl Arguments {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn text(&self, index: usize) -> String {
        self.0.get(index).map_or(String::new(), Value::to_string)
    }

    fn is_true(&self, index: usize) -> bool {
        self.0.get(index).is_some_and(Value::is_true)
    }

    fn json(&self, index: usize) -> Option<Json> {
        match self.0.get(index)? {
            Value::Json(json) => Some(json.clone()),
            _ => None,
        }
    }

    fn into_json(self, index: usize) -> Json {
        self.0
            .into_iter()
            .nth(index)
            .map_or(Json::Null, Value::into_json)
    }
}

impl Machine<'_> {
    pub(super) fn call_builtin(
        &mut self,
        name: &str,
        values: Vec<Value>,
    ) -> Result<Called, RenderError> {
        if !is_known(name) {
            return Ok(Called::Unknown);
        }
        let name = name[1..].to_ascii_lowercase();
        let arguments = Arguments(values);
        match name.as_str() {
            "call_user_func" | "invoke_procedure" => return self.call_by_name(arguments),
            "retrieve_procedure" | "retrieve_procedure_return" => {
                return Ok(match self.call_by_name(arguments)? {
                    Called::Lines(lines) => Called::Value(Value::Text(lines.join("\n"))),
                    other => other,
                });
            }
            _ => {}
        }
        let value = match self.ask_machine(&name, &arguments)? {
            Some(value) => value,
            None => self.compute(&name, arguments)?,
        };
        Ok(Called::Value(value))
    }

    fn call_by_name(&mut self, arguments: Arguments) -> Result<Called, RenderError> {
        let name = arguments.text(0);
        if self.is_callable(&name) {
            let values = arguments.0.into_iter().skip(1).collect();
            return self.call_with(&name, values);
        }
        Err(self.error(format!("no function or procedure is called {name:?}")))
    }

    /// Functions that depend on what the source or the host defined.
    fn ask_machine(
        &mut self,
        name: &str,
        arguments: &Arguments,
    ) -> Result<Option<Value>, RenderError> {
        let first = arguments.text(0);
        Ok(Some(match name {
            "variable_exists" => Value::truth(self.variable(&first).is_some()),
            "function_exists" => Value::truth(self.is_callable(&first)),
            "get_variable_value" => match self.variable(&first) {
                Some(value) => value,
                None => Value::Text(arguments.text(1)),
            },
            "set_variable_value" => {
                let scope = match arguments.text(2).to_ascii_lowercase().as_str() {
                    "local" => Scope::Local,
                    _ => Scope::Global,
                };
                let value = arguments.0.get(1).cloned().unwrap_or(Value::text(""));
                self.check_size(&value)?;
                self.set(scope, &first, value);
                Value::text("")
            }
            "eval" => self.evaluate(&first)?,
            "random" => self.pick_random(arguments)?,
            "now" => Value::Int(self.budget.now().unwrap_or(0)),
            "date" => Value::Text(self.format_date(arguments)),
            "filename" => Value::text(self.file_name()),
            "filename_no_extension" => {
                let name = self.file_name();
                Value::text(
                    name.rsplit_once('.')
                        .map_or(name.as_str(), |(stem, _)| stem),
                )
            }
            "get_current_theme" => {
                let entries = self.theme.iter().map(|name| ("name", name.clone()));
                Value::Json(object(entries))
            }
            "load_json" | "load_data" => self.load_json(arguments)?,
            _ => return Ok(None),
        }))
    }

    fn file_name(&self) -> String {
        let path = self.budget.source_name().unwrap_or("");
        path.rsplit(['/', '\\']).next().unwrap_or("").to_owned()
    }

    fn format_date(&self, arguments: &Arguments) -> String {
        let given = arguments.0.get(1).and_then(Value::to_int);
        let Some(seconds) = given.or(self.budget.now()) else {
            return String::new();
        };
        let pattern = match arguments.len() {
            0 => "EEE MMM dd HH:mm:ss z yyyy".to_owned(),
            _ => arguments.text(0),
        };
        date::format(&pattern, seconds)
    }

    /// Repeatable: the same source always gets the same numbers.
    fn pick_random(&mut self, arguments: &Arguments) -> Result<Value, RenderError> {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        let bound = |index: usize| arguments.0.get(index).and_then(Value::to_int);
        let (low, high) = match arguments.len() {
            0 => (0, 2),
            1 => (0, bound(0).unwrap_or(0)),
            _ => (bound(0).unwrap_or(0), bound(1).unwrap_or(0)),
        };
        if high <= low {
            return Err(self.error(format!("%random needs a range, not {low} to {high}")));
        }
        let span = high.abs_diff(low);
        Ok(Value::Int(low.saturating_add_unsigned(self.random % span)))
    }

    /// Reads through the host's include resolver; without the file, gives the default.
    fn load_json(&mut self, arguments: &Arguments) -> Result<Value, RenderError> {
        let default = || arguments.0.get(1).cloned();
        let Some((_, text)) = self.fetch(&arguments.text(0))? else {
            return Ok(default().unwrap_or(Value::Json(object([]))));
        };
        match parse_json(&text) {
            Ok((json, _)) => Ok(Value::Json(json)),
            Err(_) => Err(self.error(format!("{:?} is not JSON", arguments.text(0)))),
        }
    }

    fn compute(&mut self, name: &str, arguments: Arguments) -> Result<Value, RenderError> {
        let truth = |index| arguments.is_true(index);
        let every = arguments.0.iter().all(Value::is_true);
        let any = arguments.0.iter().any(Value::is_true);
        let odd = arguments.0.iter().filter(|value| value.is_true()).count() % 2 == 1;
        let first = arguments.text(0);
        Ok(match name {
            "true" => Value::truth(true),
            "false" | "file_exists" => Value::truth(false),
            "not" => Value::truth(!truth(0)),
            "and" => Value::truth(every),
            "or" => Value::truth(any),
            "xor" => Value::truth(odd),
            "nand" => Value::truth(!every),
            "nor" => Value::truth(!any),
            "nxor" => Value::truth(!odd),
            "boolval" => Value::truth(matches!(first.to_ascii_lowercase().as_str(), "true" | "1")),
            "feature" => Value::truth(matches!(first.as_str(), "style" | "theme")),
            "backslash" => Value::text("\\"),
            "dollar" => Value::text("$"),
            "percent" => Value::text("%"),
            "tab" => Value::text("\t"),
            "newline" | "n" => Value::text("\n"),
            "left_align" => Value::text("\\l"),
            "right_align" => Value::text("\\r"),
            "breakline" => Value::text(LINE_BREAK),
            "version" => Value::text(VERSION),
            "getenv" | "dirpath" | "filedate" | "xargs" => Value::text(""),
            "get_all_theme" => Value::Json(strings(library::theme_names())),
            "get_all_stdlib" => Value::Json(strings(library::names())),
            "get_stdlib" => Value::Json(object([])),
            "lower" => Value::Text(first.to_lowercase()),
            "upper" => Value::Text(first.to_uppercase()),
            "string" => Value::Text(first),
            "strlen" => count(first.chars().count()),
            "strpos" => find(&first, &arguments.text(1)),
            "chr" => Value::Text(self.read_int(&arguments, 0).and_then(|code| {
                let ch = u32::try_from(code).ok().and_then(char::from_u32);
                ch.map(String::from)
                    .ok_or_else(|| self.error(format!("%chr has no character {code}")))
            })?),
            "ord" => Value::Int(
                first
                    .chars()
                    .next()
                    .map_or(0, |ch| i64::from(u32::from(ch))),
            ),
            "intval" => Value::Int(self.read_int(&arguments, 0)?),
            "dec2hex" => Value::Text(format!("{:x}", self.read_int(&arguments, 0)?)),
            "hex2dec" => Value::Int(i64::from_str_radix(first.trim(), 16).unwrap_or(0)),
            "mod" => {
                let (left, right) = (self.read_int(&arguments, 0)?, self.read_int(&arguments, 1)?);
                let rest = left.checked_rem(right);
                Value::Int(rest.ok_or_else(|| self.error(format!("%mod({left}, {right})")))?)
            }
            "substr" => self.cut(&arguments)?,
            "splitstr" => {
                let marks = arguments.text(1);
                let parts = first.split(|ch| marks.contains(ch));
                Value::Json(strings(parts.filter(|part| !part.is_empty())))
            }
            "splitstr_regex" => self.split_pattern(&first, &arguments.text(1))?,
            _ if name.contains("json") || name == "size" => {
                let value = self.compute_json(name, arguments)?;
                return match value.is_too_deep() {
                    true => Err(self.error(format!("%{name} nests JSON too deeply"))),
                    false => Ok(value),
                };
            }
            _ => return self.compute_color(name, &arguments),
        })
    }

    fn read_int(&self, arguments: &Arguments, index: usize) -> Result<i64, RenderError> {
        let value = arguments.0.get(index).and_then(Value::to_int);
        value.ok_or_else(|| self.error(format!("{:?} is not a number", arguments.text(index))))
    }

    fn cut(&self, arguments: &Arguments) -> Result<Value, RenderError> {
        let start = usize::try_from(self.read_int(arguments, 1)?).unwrap_or(0);
        let length = match arguments.len() {
            0..=2 => usize::MAX,
            _ => usize::try_from(self.read_int(arguments, 2)?).unwrap_or(0),
        };
        let text = arguments.text(0);
        Ok(Value::Text(text.chars().skip(start).take(length).collect()))
    }

    /// Splits on one repeated piece, such as `\s+`, `[,;]` or plain text, or on alternatives of them.
    fn split_pattern(&self, text: &str, pattern: &str) -> Result<Value, RenderError> {
        if let Some(ahead) = pattern
            .strip_prefix("(?=")
            .and_then(|ahead| ahead.strip_suffix(')'))
            && let Some(piece) = Piece::read(ahead)
        {
            return Ok(Value::Json(strings(split_before(text, &piece))));
        }
        let Some(pieces) = read_pattern(pattern) else {
            return Err(self.error(format!(
                "%splitstr_regex cannot read the pattern {pattern:?}"
            )));
        };
        let mut parts = vec![String::new()];
        let mut rest = text;
        while let Some(ch) = rest.chars().next() {
            let lengths = pieces.iter().map(|piece| piece.match_length(rest));
            if let Some(taken) = lengths.into_iter().find(|taken| *taken > 0) {
                parts.push(String::new());
                rest = &rest[taken..];
                continue;
            }
            if let Some(last) = parts.last_mut() {
                last.push(ch);
            }
            rest = &rest[ch.len_utf8()..];
        }
        while parts.len() > 1 && parts.last().is_some_and(String::is_empty) {
            parts.pop();
        }
        Ok(Value::Json(strings(parts)))
    }

    fn compute_json(&self, name: &str, arguments: Arguments) -> Result<Value, RenderError> {
        let key = arguments.text(1);
        if name == "str2json" {
            return match parse_json(&arguments.text(0)) {
                Ok((json, _)) => Ok(Value::Json(json)),
                Err(_) => Err(self.error(format!("{:?} is not JSON", arguments.text(0)))),
            };
        }
        if let "get_json_type" | "json_type" = name {
            return Ok(Value::text(type_name(arguments.0.first())));
        }
        if let ("size", Some(value @ (Value::Text(_) | Value::Int(_)))) =
            (name, arguments.0.first())
        {
            return Ok(match value {
                Value::Text(text) => count(text.chars().count()),
                _ => Value::Int(0),
            });
        }
        let Some(json) = arguments.json(0) else {
            return Err(self.error(format!("%{name} needs JSON, not {:?}", arguments.text(0))));
        };
        Ok(match (name, json) {
            ("size", Json::Array(items)) => count(items.len()),
            ("size", Json::Object(entries)) => count(entries.len()),
            ("size", _) => Value::Int(0),
            ("json_key_exists", json) => Value::truth(json.get(&key).is_some()),
            ("get_json_keys" | "get_json_key", json) => Value::Json(strings(keys(&json))),
            ("json_add", Json::Array(mut items)) => {
                items.push(arguments.into_json(1));
                Value::Json(Json::Array(items))
            }
            ("json_add" | "json_set", json @ Json::Object(_)) => {
                Value::Json(json.with(key, arguments.into_json(2)))
            }
            ("json_set", Json::Array(mut items)) => {
                let index = key.parse::<usize>().ok();
                if let Some(slot) = index.and_then(|index| items.get_mut(index)) {
                    *slot = arguments.into_json(2);
                }
                Value::Json(Json::Array(items))
            }
            ("json_remove", Json::Array(mut items)) => {
                if let Some(index) = key.parse().ok().filter(|index| *index < items.len()) {
                    items.remove(index);
                }
                Value::Json(Json::Array(items))
            }
            ("json_remove", Json::Object(mut entries)) => {
                entries.retain(|(name, _)| *name != key);
                Value::Json(Json::Object(entries))
            }
            ("json_merge", json) => Value::Json(merge(json, arguments.into_json(1))),
            (_, json) => Value::Json(json),
        })
    }

    fn compute_color(&mut self, name: &str, arguments: &Arguments) -> Result<Value, RenderError> {
        if name == "hsl_color" {
            let part = |index| self.read_int(arguments, index).map(|part| part as f64);
            let alpha = arguments.0.get(3).and_then(Value::to_int).unwrap_or(100);
            let opacity = (alpha.clamp(0, 100) as f64 * 2.55).round() as u8;
            let color = color::from_hsl(part(0)?, part(1)? / 100., part(2)? / 100.);
            return Ok(Value::Text(color::print(color.with_alpha(opacity))));
        }
        let text = arguments.text(0);
        let Some(given) = color::parse(&text, ColorScheme::Light) else {
            self.report(&format!("%{name} needs a colour, not {text:?}"));
            return Ok(match name.starts_with("is_") {
                true => Value::truth(false),
                false => Value::Text(text),
            });
        };
        let print = |color: Color| Value::Text(color::print(color));
        Ok(match name {
            "is_dark" => Value::truth(color::is_dark(given)),
            "is_light" => Value::truth(!color::is_dark(given)),
            "lighten" => print(color::change_lightness(given, self.read_int(arguments, 1)?)),
            "darken" => {
                let percent = self.read_int(arguments, 1)?.clamp(-100, 100);
                print(color::change_lightness(given, -percent))
            }
            _ => print(color::reverse(given)),
        })
    }
}

fn object(entries: impl IntoIterator<Item = (&'static str, String)>) -> Json {
    let entries = entries.into_iter();
    Json::Object(
        entries
            .map(|(key, text)| (key.to_owned(), Json::Text(text)))
            .collect(),
    )
}

fn strings<S: Into<String>>(items: impl IntoIterator<Item = S>) -> Json {
    Json::Array(
        items
            .into_iter()
            .map(|item| Json::Text(item.into()))
            .collect(),
    )
}

fn count(number: usize) -> Value {
    Value::Int(i64::try_from(number).unwrap_or(i64::MAX))
}

fn find(text: &str, part: &str) -> Value {
    match text.find(part) {
        Some(byte) => count(text[..byte].chars().count()),
        None => Value::Int(-1),
    }
}

fn type_name(value: Option<&Value>) -> &'static str {
    match value {
        None => "not_json",
        Some(Value::Int(_) | Value::Json(Json::Number(_))) => "number",
        Some(Value::Text(_) | Value::Json(Json::Text(_))) => "string",
        Some(Value::Json(Json::Array(_))) => "array",
        Some(Value::Json(Json::Object(_))) => "object",
        Some(Value::Json(Json::Bool(_))) => "boolean",
        Some(Value::Json(Json::Null)) => "json",
    }
}

/// The keys of an object, or of all the objects in an array.
fn keys(json: &Json) -> Vec<String> {
    match json {
        Json::Object(entries) => entries.iter().map(|(key, _)| key.clone()).collect(),
        Json::Array(items) => items
            .iter()
            .filter(|item| matches!(item, Json::Object(_)))
            .flat_map(keys)
            .collect(),
        _ => Vec::new(),
    }
}

fn merge(left: Json, right: Json) -> Json {
    match (left, right) {
        (Json::Array(mut items), Json::Array(more)) => {
            items.extend(more);
            Json::Array(items)
        }
        (left @ Json::Object(_), Json::Object(entries)) => entries
            .into_iter()
            .fold(left, |merged, (key, value)| merged.with(key, value)),
        (left, _) => left,
    }
}

/// The alternatives of a pattern such as `((\.|beta))`.
fn read_pattern(pattern: &str) -> Option<Vec<Piece>> {
    let mut body = pattern;
    while let Some(inside) = body
        .strip_prefix('(')
        .and_then(|body| body.strip_suffix(')'))
    {
        body = inside;
    }
    body.split('|').map(Piece::read).collect()
}

/// Splits before every place where `piece` matches, except the start.
fn split_before(text: &str, piece: &Piece) -> Vec<String> {
    let places = text
        .char_indices()
        .map(|(place, _)| place)
        .filter(|place| *place > 0);
    let starts = places.filter(|place| piece.match_length(&text[*place..]) > 0);
    let edges: Vec<_> = [0].into_iter().chain(starts).chain([text.len()]).collect();
    edges
        .windows(2)
        .map(|edge| text[edge[0]..edge[1]].to_owned())
        .collect()
}

/// All characters of a class such as `A-Z_`.
fn list_members(class: &str) -> String {
    const MOST: usize = 1024;
    let chars: Vec<char> = class.chars().collect();
    let is_range = |place: usize| chars.get(place + 1) == Some(&'-') && place + 2 < chars.len();
    let mut members = String::new();
    let mut place = 0;
    while let Some(&ch) = chars.get(place) {
        if is_range(place) {
            members.extend((ch..=chars[place + 2]).take(MOST));
            place += 3;
            continue;
        }
        members.push(ch);
        place += 1;
    }
    members
}

/// The only regular expressions `%splitstr_regex` reads.
struct Piece {
    accepts: Accepts,
    repeats: bool,
}

enum Accepts {
    Literal(String),
    Class { members: String, negated: bool },
}

impl Piece {
    fn read(pattern: &str) -> Option<Self> {
        let (body, repeats) = match pattern.strip_suffix('+') {
            Some(body) if !body.ends_with('\\') => (body, true),
            _ => (pattern, false),
        };
        if let Some(inside) = body
            .strip_prefix('[')
            .and_then(|body| body.strip_suffix(']'))
        {
            let members = inside.trim_start_matches('^');
            return Some(Self {
                accepts: Accepts::Class {
                    members: list_members(&members.replace("\\s", " \t").replace('\\', "")),
                    negated: inside.starts_with('^'),
                },
                repeats,
            });
        }
        if body == "\\s" {
            return Some(Self {
                accepts: Accepts::Class {
                    members: " \t".into(),
                    negated: false,
                },
                repeats,
            });
        }
        let mut literal = String::new();
        let mut chars = body.chars();
        while let Some(ch) = chars.next() {
            match ch {
                '\\' => literal.push(chars.next().filter(|ch| !ch.is_alphanumeric())?),
                '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '^' | '$' => {
                    return None;
                }
                ch => literal.push(ch),
            }
        }
        let is_usable = !literal.is_empty() && (!repeats || literal.chars().count() == 1);
        is_usable.then_some(Self {
            accepts: Accepts::Literal(literal),
            repeats,
        })
    }

    /// How many bytes of `text` the piece takes from its start; 0 when it does not match.
    fn match_length(&self, text: &str) -> usize {
        let once = |rest: &str| match &self.accepts {
            Accepts::Literal(literal) if rest.starts_with(literal.as_str()) => literal.len(),
            Accepts::Literal(_) => 0,
            Accepts::Class { members, negated } => rest
                .chars()
                .next()
                .filter(|ch| members.contains(*ch) != *negated)
                .map_or(0, char::len_utf8),
        };
        let mut length = once(text);
        while self.repeats && length > 0 {
            match once(&text[length..]) {
                0 => break,
                more => length += more,
            }
        }
        length
    }
}
