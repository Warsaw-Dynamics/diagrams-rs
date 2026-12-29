//! Splits DOT source into tokens, following the lexical rules of the public DOT language description.

use super::{SyntaxError, Text};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Token {
    /// An id that may be a keyword: written without quotes.
    Word(String),
    /// A numeral, a quoted string or an HTML string: never a keyword.
    Id(Text),
    OpenBrace,
    CloseBrace,
    OpenBracket,
    CloseBracket,
    Equals,
    Semicolon,
    Comma,
    Colon,
    Arrow,
    Line,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Located {
    pub(super) token: Token,
    pub(super) line: usize,
}

pub(super) struct Lexer<'a> {
    rest: &'a str,
    line: usize,
}

impl<'a> Lexer<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            rest: source.strip_prefix('\u{feff}').unwrap_or(source),
            line: 1,
        }
    }

    pub(super) fn next_token(&mut self) -> Result<Located, SyntaxError> {
        self.skip_blanks()?;
        let line = self.line;
        let token = self.read_token()?;
        Ok(Located { token, line })
    }

    fn read_token(&mut self) -> Result<Token, SyntaxError> {
        let Some(first) = self.rest.chars().next() else {
            return Ok(Token::End);
        };
        if let Some(token) = punctuation(first) {
            self.advance(first.len_utf8());
            return Ok(token);
        }
        match first {
            '"' => self.quoted().map(|text| Token::Id(Text::Plain(text))),
            '<' => self.html().map(|text| Token::Id(Text::Html(text))),
            '-' if self.rest.starts_with("->") => Ok(self.operator(Token::Arrow)),
            '-' if self.rest.starts_with("--") => Ok(self.operator(Token::Line)),
            '-' | '.' | '0'..='9' => self.numeral(),
            first if is_word_start(first) => Ok(self.word()),
            other => Err(self.error(format!("unexpected character {other:?}"))),
        }
    }

    fn operator(&mut self, token: Token) -> Token {
        self.advance(2);
        token
    }

    fn word(&mut self) -> Token {
        let is_inside = |ch: char| is_word_start(ch) || ch.is_ascii_digit();
        let length = self
            .rest
            .find(|ch| !is_inside(ch))
            .unwrap_or(self.rest.len());
        Token::Word(self.take(length).to_owned())
    }

    fn numeral(&mut self) -> Result<Token, SyntaxError> {
        let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
        let sign = usize::from(self.rest.starts_with('-'));
        let whole = digits(&self.rest[sign..]);
        let dot = usize::from(self.rest[sign + whole..].starts_with('.'));
        let fraction = digits(&self.rest[sign + whole + dot..]) * dot;
        if whole + fraction == 0 {
            let shown: String = self.rest.chars().take(12).collect();
            return Err(self.error(format!("expected a number at {shown:?}")));
        }
        let text = self.take(sign + whole + dot + fraction).to_owned();
        Ok(Token::Id(Text::Plain(text)))
    }

    /// A quoted string together with the ones joined to it by "+".
    fn quoted(&mut self) -> Result<String, SyntaxError> {
        let mut text = self.quoted_part()?;
        while self.skip_plus()? {
            text += &self.quoted_part()?;
        }
        Ok(text)
    }

    /// Moves to the next quoted part when a "+" and a quote follow.
    fn skip_plus(&mut self) -> Result<bool, SyntaxError> {
        let (rest, line) = (self.rest, self.line);
        self.skip_blanks()?;
        if self.rest.starts_with('+') {
            self.advance(1);
            self.skip_blanks()?;
            if self.rest.starts_with('"') {
                return Ok(true);
            }
        }
        (self.rest, self.line) = (rest, line);
        Ok(false)
    }

    fn quoted_part(&mut self) -> Result<String, SyntaxError> {
        let start = self.line;
        self.advance(1);
        let mut text = String::new();
        loop {
            let stop = self.rest.find(['"', '\\']).ok_or_else(|| SyntaxError {
                line: start,
                message: "the quoted string is never closed".into(),
            })?;
            text += self.take(stop);
            if self.rest.starts_with('"') {
                self.advance(1);
                return Ok(text);
            }
            text += self.escape();
        }
    }

    /// Only a quote and a line end are escaped here; labels read the other escapes.
    fn escape(&mut self) -> &'a str {
        let kept = [
            ("\\\"", "\""),
            ("\\\r\n", ""),
            ("\\\n", ""),
            ("\\\\", "\\\\"),
        ];
        let found = kept.iter().find(|(from, _)| self.rest.starts_with(from));
        let (length, text) = found.map_or((1, "\\"), |(from, to)| (from.len(), *to));
        self.advance(length);
        text
    }

    fn html(&mut self) -> Result<String, SyntaxError> {
        let start = self.line;
        let mut depth = 0_usize;
        let mut position = 0;
        while let Some(found) = self.rest[position..].find(['<', '>']) {
            let at = position + found;
            if self.rest[at..].starts_with("<!--") {
                let end = self.rest[at..].find("-->");
                position = end.map_or(self.rest.len(), |end| at + end + 3);
                continue;
            }
            depth = match self.rest.as_bytes()[at] {
                b'<' => depth + 1,
                // a comment may come first, which opens nothing
                _ => depth.saturating_sub(1),
            };
            position = at + 1;
            if depth == 0 {
                let whole = self.take(position);
                return Ok(whole[1..whole.len() - 1].to_owned());
            }
        }
        Err(SyntaxError {
            line: start,
            message: "the HTML string is never closed".into(),
        })
    }

    fn skip_blanks(&mut self) -> Result<(), SyntaxError> {
        loop {
            let trimmed = self.rest.trim_start_matches(|ch: char| {
                ch.is_ascii_whitespace() || matches!(ch, '\u{b}' | '\0' | '\u{feff}')
            });
            self.advance(self.rest.len() - trimmed.len());
            if self.rest.starts_with("//") || self.rest.starts_with('#') {
                self.advance(self.rest.find('\n').unwrap_or(self.rest.len()));
            } else if self.rest.starts_with("/*") {
                let end = self.rest.find("*/");
                let end = end.ok_or_else(|| self.error("the comment is never closed".into()))?;
                self.advance(end + 2);
            } else {
                return Ok(());
            }
        }
    }

    fn advance(&mut self, length: usize) {
        self.take(length);
    }

    fn take(&mut self, length: usize) -> &'a str {
        let (taken, rest) = self.rest.split_at(length);
        self.line += taken.bytes().filter(|&byte| byte == b'\n').count();
        self.rest = rest;
        taken
    }

    fn error(&self, message: String) -> SyntaxError {
        SyntaxError {
            line: self.line,
            message,
        }
    }
}

fn punctuation(ch: char) -> Option<Token> {
    Some(match ch {
        '{' => Token::OpenBrace,
        '}' => Token::CloseBrace,
        '[' => Token::OpenBracket,
        ']' => Token::CloseBracket,
        '=' => Token::Equals,
        ';' => Token::Semicolon,
        ',' => Token::Comma,
        ':' => Token::Colon,
        _ => return None,
    })
}

fn is_word_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_' || !ch.is_ascii()
}

impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Word(text) => return write!(f, "{text:?}"),
            Self::Id(text) => return write!(f, "{:?}", text.as_str()),
            Self::OpenBrace => "\"{\"",
            Self::CloseBrace => "\"}\"",
            Self::OpenBracket => "\"[\"",
            Self::CloseBracket => "\"]\"",
            Self::Equals => "\"=\"",
            Self::Semicolon => "\";\"",
            Self::Comma => "\",\"",
            Self::Colon => "\":\"",
            Self::Arrow => "\"->\"",
            Self::Line => "\"--\"",
            Self::End => "the end of the file",
        })
    }
}
