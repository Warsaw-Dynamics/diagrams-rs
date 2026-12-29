//! Preprocessor values. Conversions follow PlantUML MIT TValue; JSON keeps the order of its keys.
//! Copyright 2009-2024 Arnaud Roques.
use std::fmt;

const DEEPEST_JSON: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Value {
    Int(i64),
    Text(String),
    Json(Json),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Json {
    Null,
    Bool(bool),
    /// As written.
    Number(String),
    Text(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

/// Why a text is not JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum JsonError {
    /// The text ends too early; more lines may complete it.
    Unfinished,
    Invalid,
}

impl Value {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    pub fn truth(truth: bool) -> Self {
        Self::Int(truth.into())
    }

    pub fn is_true(&self) -> bool {
        match self {
            Self::Int(number) => *number != 0,
            Self::Text(text) => !text.is_empty(),
            Self::Json(Json::Bool(truth)) => *truth,
            Self::Json(json) => !json.to_string().is_empty(),
        }
    }

    pub fn to_int(&self) -> Option<i64> {
        match self {
            Self::Int(number) => Some(*number),
            _ => self.to_string().trim().parse().ok(),
        }
    }

    /// Roughly the bytes it takes.
    pub fn weigh(&self) -> usize {
        match self {
            Self::Int(_) => 0,
            Self::Text(text) => text.len(),
            Self::Json(json) => json.weigh(),
        }
    }

    /// Whether it is JSON deeper than any that is read. Every value is checked where it is made, so that walking one
    /// never exhausts the stack.
    pub fn is_too_deep(&self) -> bool {
        matches!(self, Self::Json(json) if json.depth() > DEEPEST_JSON + 1)
    }

    pub fn into_json(self) -> Json {
        match self {
            Self::Int(number) => Json::Number(number.to_string()),
            Self::Text(text) => Json::Text(text),
            Self::Json(json) => json,
        }
    }
}

impl From<Json> for Value {
    /// Strings and whole numbers become plain values.
    fn from(json: Json) -> Self {
        match json {
            Json::Text(text) => Self::Text(text),
            Json::Number(digits) => match digits.parse() {
                Ok(number) => Self::Int(number),
                Err(_) => Self::Json(Json::Number(digits)),
            },
            other => Self::Json(other),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(number) => number.fmt(f),
            Self::Text(text) | Self::Json(Json::Text(text)) => f.write_str(text),
            Self::Json(json) => json.fmt(f),
        }
    }
}

impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => f.write_str("null"),
            Self::Bool(truth) => truth.fmt(f),
            Self::Number(digits) => f.write_str(digits),
            Self::Text(text) => write_quoted(f, text),
            Self::Array(items) => {
                f.write_str("[")?;
                for (index, item) in items.iter().enumerate() {
                    f.write_str(if index == 0 { "" } else { "," })?;
                    item.fmt(f)?;
                }
                f.write_str("]")
            }
            Self::Object(entries) => {
                f.write_str("{")?;
                for (index, (key, value)) in entries.iter().enumerate() {
                    f.write_str(if index == 0 { "" } else { "," })?;
                    write_quoted(f, key)?;
                    f.write_str(":")?;
                    value.fmt(f)?;
                }
                f.write_str("}")
            }
        }
    }
}

fn write_quoted(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
    f.write_str("\"")?;
    for ch in text.chars() {
        match ch {
            '"' => f.write_str("\\\"")?,
            '\\' => f.write_str("\\\\")?,
            '\n' => f.write_str("\\n")?,
            '\r' => f.write_str("\\r")?,
            '\t' => f.write_str("\\t")?,
            other => write!(f, "{other}")?,
        }
    }
    f.write_str("\"")
}

impl Json {
    fn weigh(&self) -> usize {
        let inside = match self {
            Self::Null | Self::Bool(_) => 0,
            Self::Number(text) | Self::Text(text) => text.len(),
            Self::Array(items) => items.iter().map(Self::weigh).sum(),
            Self::Object(entries) => {
                let weigh = |(key, value): &(String, Self)| key.len() + value.weigh();
                entries.iter().map(weigh).sum()
            }
        };
        std::mem::size_of::<Self>() + inside
    }

    /// The levels of arrays and objects.
    fn depth(&self) -> usize {
        let deepest = match self {
            Self::Array(items) => items.iter().map(Self::depth).max(),
            Self::Object(entries) => entries.iter().map(|(_, value)| value.depth()).max(),
            _ => return 0,
        };
        1 + deepest.unwrap_or(0)
    }

    pub fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    /// This object with `key` set, keeping the place of an existing key.
    pub fn with(self, key: String, value: Self) -> Self {
        let Self::Object(mut entries) = self else {
            return self;
        };
        match entries.iter_mut().find(|(name, _)| *name == key) {
            Some(entry) => entry.1 = value,
            None => entries.push((key, value)),
        }
        Self::Object(entries)
    }
}

/// Reads the JSON value at the start of `text` and tells how many bytes it takes.
pub(super) fn parse_json(text: &str) -> Result<(Json, usize), JsonError> {
    let mut reader = Reader { text, cursor: 0 };
    let json = reader.value(0)?;
    Ok((json, reader.cursor))
}

struct Reader<'t> {
    text: &'t str,
    cursor: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Result<char, JsonError> {
        self.text[self.cursor..]
            .chars()
            .next()
            .ok_or(JsonError::Unfinished)
    }

    fn next(&mut self) -> Result<char, JsonError> {
        let ch = self.peek()?;
        self.cursor += ch.len_utf8();
        Ok(ch)
    }

    fn skip_space(&mut self) {
        let rest = &self.text[self.cursor..];
        self.cursor += rest.len() - rest.trim_start().len();
    }

    fn expect(&mut self, wanted: char) -> Result<(), JsonError> {
        self.skip_space();
        match self.next()? {
            ch if ch == wanted => Ok(()),
            _ => Err(JsonError::Invalid),
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, JsonError> {
        if depth > DEEPEST_JSON {
            return Err(JsonError::Invalid);
        }
        self.skip_space();
        match self.peek()? {
            '{' => self.object(depth),
            '[' => self.array(depth),
            '"' => self.string().map(Json::Text),
            '-' | '0'..='9' => Ok(self.number()),
            _ => self.word(),
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.expect('{')?;
        let mut entries = Vec::new();
        self.skip_space();
        if self.peek()? == '}' {
            self.next()?;
            return Ok(Json::Object(entries));
        }
        loop {
            self.skip_space();
            let key = self.string()?;
            self.expect(':')?;
            entries.push((key, self.value(depth + 1)?));
            self.skip_space();
            match self.next()? {
                ',' => {}
                '}' => return Ok(Json::Object(entries)),
                _ => return Err(JsonError::Invalid),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.expect('[')?;
        let mut items = Vec::new();
        self.skip_space();
        if self.peek()? == ']' {
            self.next()?;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            self.skip_space();
            match self.next()? {
                ',' => {}
                ']' => return Ok(Json::Array(items)),
                _ => return Err(JsonError::Invalid),
            }
        }
    }

    fn string(&mut self) -> Result<String, JsonError> {
        if self.next()? != '"' {
            return Err(JsonError::Invalid);
        }
        let mut text = String::new();
        loop {
            match self.next()? {
                '"' => return Ok(text),
                '\\' => text.push(self.escape()?),
                ch => text.push(ch),
            }
        }
    }

    fn escape(&mut self) -> Result<char, JsonError> {
        match self.next()? {
            'n' => Ok('\n'),
            't' => Ok('\t'),
            'r' => Ok('\r'),
            'b' => Ok('\u{8}'),
            'f' => Ok('\u{c}'),
            'u' => {
                let digits = self
                    .text
                    .get(self.cursor..self.cursor + 4)
                    .ok_or(JsonError::Unfinished)?;
                self.cursor += 4;
                u32::from_str_radix(digits, 16)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or(JsonError::Invalid)
            }
            ch @ ('"' | '\\' | '/') => Ok(ch),
            _ => Err(JsonError::Invalid),
        }
    }

    fn number(&mut self) -> Json {
        let rest = &self.text[self.cursor..];
        let length = rest
            .find(|ch: char| !ch.is_ascii_digit() && !matches!(ch, '-' | '+' | '.' | 'e' | 'E'))
            .unwrap_or(rest.len());
        self.cursor += length;
        Json::Number(rest[..length].to_owned())
    }

    fn word(&mut self) -> Result<Json, JsonError> {
        for (word, json) in [
            ("true", Json::Bool(true)),
            ("false", Json::Bool(false)),
            ("null", Json::Null),
        ] {
            if self.text[self.cursor..].starts_with(word) {
                self.cursor += word.len();
                return Ok(json);
            }
        }
        Err(JsonError::Invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_round_trip_json_in_order() {
        // given
        let text = r#"{"b":[1,2.50,true,null],"a":{"x":"q\"\n"}} tail"#;
        // when
        let (json, length) = parse_json(text).unwrap();
        // then
        assert_eq!(json.to_string(), text[..length]);
        assert_eq!(&text[length..], " tail");
    }

    #[test]
    fn should_tell_unfinished_from_invalid_json() {
        for (text, expected) in [
            ("{\"a\": [1,", JsonError::Unfinished),
            ("{\"a\"", JsonError::Unfinished),
            ("{a: 1}", JsonError::Invalid),
            ("[1 2]", JsonError::Invalid),
        ] {
            // given
            let text = text.to_owned();
            // when
            let result = parse_json(&text);
            // then
            assert_eq!(result, Err(expected), "{text}");
        }
        let deep = "[".repeat(100_000);
        assert_eq!(parse_json(&deep), Err(JsonError::Invalid));
    }
}
