//! Evaluates expressions: strings, numbers, JSON, variables, calls and operators.
//! Operators behave as in PlantUML MIT TokenOperator. Copyright 2009-2024 Arnaud Roques.
use super::{
    line::{is_name_char, name_end},
    machine::{COPIED_PER_STEP, Called, Machine},
    value::{Json, Value, parse_json},
};
use crate::{RenderError, budget::invalid};

/// Binary operators, longer ones first, with how strongly they bind.
const OPERATORS: [(&str, u8); 12] = [
    ("||", 1),
    ("&&", 2),
    ("==", 3),
    ("!=", 3),
    ("<=", 4),
    (">=", 4),
    ("<", 4),
    (">", 4),
    ("+", 5),
    ("-", 5),
    ("*", 6),
    ("/", 6),
];

struct Cursor<'t> {
    text: &'t str,
    at: usize,
}

impl<'t> Cursor<'t> {
    fn rest(&self) -> &'t str {
        &self.text[self.at..]
    }

    fn skip_space(&mut self) {
        self.at += self.rest().len() - self.rest().trim_start().len();
    }

    fn operator(&mut self) -> Option<(&'static str, u8)> {
        self.skip_space();
        OPERATORS
            .into_iter()
            .find(|(sign, _)| self.rest().starts_with(sign))
    }
}

/// An operand, or `None` where the text is not an expression.
type Operand = Result<Option<Value>, RenderError>;

impl Machine<'_> {
    /// The value of `text`. Text that is no expression stands for itself, variables filled in.
    pub(super) fn evaluate(&mut self, text: &str) -> Result<Value, RenderError> {
        let text = text.trim();
        let mut cursor = Cursor { text, at: 0 };
        if let Some(value) = self.operation(&mut cursor, 0)? {
            cursor.skip_space();
            if cursor.rest().is_empty() {
                return Ok(value);
            }
        }
        self.fill(text).map(Value::Text)
    }

    fn operation(&mut self, cursor: &mut Cursor<'_>, least: u8) -> Operand {
        self.enter()?;
        let result = self.climb(cursor, least);
        self.leave();
        result
    }

    /// Precedence climbing: takes operators that bind at least as strongly as `least`.
    fn climb(&mut self, cursor: &mut Cursor<'_>, least: u8) -> Operand {
        let Some(mut left) = self.operand(cursor)? else {
            return Ok(None);
        };
        while let Some((sign, strength)) = cursor.operator().filter(|(_, own)| *own >= least) {
            self.step(1)?;
            cursor.at += sign.len();
            let Some(right) = self.operation(cursor, strength + 1)? else {
                return Ok(None);
            };
            left = self.combine(left, sign, right)?;
        }
        Ok(Some(left))
    }

    fn operand(&mut self, cursor: &mut Cursor<'_>) -> Operand {
        self.step(1)?;
        cursor.skip_space();
        let rest = cursor.rest();
        let Some(first) = rest.chars().next() else {
            return Ok(None);
        };
        match first {
            '"' | '\'' => Ok(read_string(cursor, first)),
            '(' => self.group(cursor),
            '{' | '[' => Ok(match parse_json(rest) {
                Ok((json, length)) => {
                    cursor.at += length;
                    Some(Value::Json(json))
                }
                Err(_) => None,
            }),
            '-' => {
                // all signs at once: a call for each would let a long row of them exhaust the stack
                let signed = rest.trim_start_matches(|ch: char| ch == '-' || ch.is_whitespace());
                let signs = &rest[..rest.len() - signed.len()];
                cursor.at += signs.len();
                let is_negative = signs.matches('-').count() % 2 == 1;
                let number = self.operand(cursor)?.and_then(|value| value.to_int());
                Ok(number.map(|number| match is_negative {
                    true => Value::Int(number.saturating_neg()),
                    false => Value::Int(number),
                }))
            }
            ch if is_name_char(ch) || matches!(ch, '$' | '%' | '.') => self.word(cursor),
            _ => Ok(None),
        }
    }

    fn group(&mut self, cursor: &mut Cursor<'_>) -> Operand {
        cursor.at += 1;
        let value = self.operation(cursor, 0)?;
        cursor.skip_space();
        if cursor.rest().starts_with(')') {
            cursor.at += 1;
            return Ok(value);
        }
        Ok(None)
    }

    /// A call, a variable, a number, or a bare word that stands for itself.
    fn word(&mut self, cursor: &mut Cursor<'_>) -> Operand {
        let (text, start) = (cursor.text, cursor.at);
        let end = name_end(text, start);
        let name = &text[start..end];
        if text[end..].starts_with('(')
            && self.is_callable(name)
            && let Some((arguments, after)) = self.arguments(text, end)?
        {
            cursor.at = after;
            let value = match self.call(name, &arguments)? {
                Called::Value(value) => value,
                Called::Lines(lines) => Value::Text(lines.join("\n")),
                Called::Unknown => return Ok(None),
            };
            return self.access(value, cursor).map(Some);
        }
        if text[end..].starts_with('(') && name.starts_with(['%', '$']) {
            self.report(&format!("{name:?} is an unknown function"));
        }
        if let Some(value) = self.variable(name) {
            self.step(value.weigh() / COPIED_PER_STEP)?;
            cursor.at = end;
            return self.access(value, cursor).map(Some);
        }
        let length = text[start..]
            .find(|ch: char| !is_name_char(ch) && !matches!(ch, '.' | '$' | '%'))
            .unwrap_or(text.len() - start);
        cursor.at += length;
        let word = &text[start..start + length];
        Ok(Some(match word.parse() {
            Ok(number) => Value::Int(number),
            Err(_) => Value::text(word),
        }))
    }

    fn access(&mut self, value: Value, cursor: &mut Cursor<'_>) -> Result<Value, RenderError> {
        let (value, length) = self.follow_path(value, cursor.rest())?;
        cursor.at += length;
        Ok(value)
    }

    /// Follows `.field` and `[index]` after a JSON value; also tells how much of `path` that took.
    pub(super) fn follow_path(
        &mut self,
        value: Value,
        path: &str,
    ) -> Result<(Value, usize), RenderError> {
        let mut value = value;
        let mut at = 0;
        while let Value::Json(json) = &value {
            self.step(1)?;
            let rest = &path[at..];
            let (key, length) = if let Some(field) = rest.strip_prefix('.') {
                let end = name_end(field, 0);
                if end == 0 {
                    break;
                }
                (Value::text(&field[..end]), end + 1)
            } else if rest.starts_with('[') {
                let Some(length) = matching_bracket(rest) else {
                    break;
                };
                (self.evaluate(&rest[1..length - 1])?, length)
            } else {
                break;
            };
            let Some(found) = look_up(json, &key) else {
                return Err(self.error(format!("no {key:?} in the JSON value {}", clip(json))));
            };
            value = found.into();
            at += length;
        }
        Ok((value, at))
    }

    fn combine(&mut self, left: Value, sign: &str, right: Value) -> Result<Value, RenderError> {
        if let (Value::Int(left), Value::Int(right)) = (&left, &right) {
            return self.combine_numbers(*left, sign, *right);
        }
        let truth = match sign {
            "||" => left.is_true() || right.is_true(),
            "&&" => left.is_true() && right.is_true(),
            "==" => left.to_string() == right.to_string(),
            "!=" => left.to_string() != right.to_string(),
            "<" => left.to_string() < right.to_string(),
            ">" => left.to_string() > right.to_string(),
            "<=" => left.to_string() <= right.to_string(),
            ">=" => left.to_string() >= right.to_string(),
            _ => {
                let sign = if sign == "+" { "" } else { sign };
                let joined = Value::Text(format!("{left}{sign}{right}"));
                self.check_size(&joined)?;
                return Ok(joined);
            }
        };
        Ok(Value::truth(truth))
    }

    fn combine_numbers(&self, left: i64, sign: &str, right: i64) -> Result<Value, RenderError> {
        Ok(match sign {
            "+" => Value::Int(left.saturating_add(right)),
            "-" => Value::Int(left.saturating_sub(right)),
            "*" => Value::Int(left.saturating_mul(right)),
            "/" => {
                let quotient = left.checked_div(right);
                Value::Int(
                    quotient.ok_or_else(|| self.error(format!("{left} divided by {right}")))?,
                )
            }
            "||" => Value::truth(left != 0 || right != 0),
            "&&" => Value::truth(left != 0 && right != 0),
            "==" => Value::truth(left == right),
            "!=" => Value::truth(left != right),
            "<" => Value::truth(left < right),
            ">" => Value::truth(left > right),
            "<=" => Value::truth(left <= right),
            _ => Value::truth(left >= right),
        })
    }

    /// The test of `!ifdef`: names joined by `!`, `&&`, `||` and parentheses.
    pub(super) fn is_defined(&mut self, test: &str) -> Result<bool, RenderError> {
        let mut cursor = Cursor { text: test, at: 0 };
        self.any_defined(&mut cursor)
    }

    fn any_defined(&mut self, cursor: &mut Cursor<'_>) -> Result<bool, RenderError> {
        self.enter()?;
        let mut any = false;
        loop {
            let mut all = self.one_defined(cursor)?;
            while self.take_sign(cursor, '&') {
                all &= self.one_defined(cursor)?;
            }
            any |= all;
            if !self.take_sign(cursor, '|') {
                self.leave();
                return Ok(any);
            }
        }
    }

    fn one_defined(&mut self, cursor: &mut Cursor<'_>) -> Result<bool, RenderError> {
        self.step(1)?;
        let mut negated = false;
        while self.take_sign(cursor, '!') {
            negated = !negated;
        }
        if self.take_sign(cursor, '(') {
            let inner = self.any_defined(cursor)?;
            self.take_sign(cursor, ')');
            return Ok(inner != negated);
        }
        let end = name_end(cursor.text, cursor.at);
        let name = &cursor.text[cursor.at..end];
        cursor.at = end;
        let defined = self.variable(name).is_some() || self.is_callable(name);
        Ok(defined != negated)
    }

    /// Takes `sign`, however often it is repeated.
    fn take_sign(&self, cursor: &mut Cursor<'_>, sign: char) -> bool {
        cursor.skip_space();
        let rest = cursor.rest();
        let single = matches!(sign, '!' | '(' | ')');
        let taken = if single {
            usize::from(rest.starts_with(sign))
        } else {
            rest.len() - rest.trim_start_matches(sign).len()
        };
        cursor.at += taken;
        taken > 0
    }

    pub(super) fn error(&self, message: String) -> RenderError {
        let located = invalid(self.place().line, message);
        match (located, self.place().file) {
            (RenderError::InvalidSource(text), 1..) => {
                let line = self.place().line;
                let place = self.describe_place();
                RenderError::InvalidSource(text.replacen(&format!("line {line}"), &place, 1))
            }
            (error, _) => error,
        }
    }
}

fn read_string(cursor: &mut Cursor<'_>, quote: char) -> Option<Value> {
    let body = &cursor.rest()[1..];
    let end = body.find(quote)?;
    cursor.at += end + 2;
    Some(Value::text(&body[..end]))
}

fn matching_bracket(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (index, ch) in text.char_indices() {
        match ch {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(index + 1);
        }
    }
    None
}

fn look_up(json: &Json, key: &Value) -> Option<Json> {
    match json {
        Json::Array(items) => {
            let index = usize::try_from(key.to_int()?).ok()?;
            items.get(index).cloned()
        }
        _ => json.get(&key.to_string()).cloned(),
    }
}

fn clip(json: &Json) -> String {
    json.to_string().chars().take(60).collect()
}
