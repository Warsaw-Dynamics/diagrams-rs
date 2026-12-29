//! Splits one statement into words. What counts as a name follows the regular expressions of PlantUML MIT's
//! commands. Copyright 2009-2024 Arnaud Roques.
use super::{
    arrow,
    syntax::{Flow, Keyword, Pseudo, Side, Stacking, Verb},
    token::{Spanned, Token},
};
use crate::parser::error::ParseFailure;

/// What the line is read as, which decides how far a name goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reading {
    /// A relation whose names may hold hyphens: `web-app --> data-base`.
    Joined,
    /// A relation where every hyphen is part of an arrow: `a-b`.
    Split,
    /// A statement without an arrow.
    Plain,
}

pub(super) fn lex(text: &str, reading: Reading) -> Result<Vec<Spanned<'_>>, ParseFailure> {
    let mut lexer = Lexer {
        text,
        at: 0,
        reading,
        tokens: Vec::new(),
    };
    if reading == Reading::Plain && lexer.read_command() {
        return Ok(lexer.tokens);
    }
    lexer.run()?;
    Ok(lexer.tokens)
}

/// Splits what follows a name, for example `<<stereotype>> #red`.
pub(super) fn lex_attributes(text: &str) -> Result<Vec<Spanned<'_>>, ParseFailure> {
    let mut tokens = lex_after(text, Token::Word(""))?;
    tokens.remove(0);
    Ok(tokens)
}

fn lex_after<'s>(text: &'s str, first: Token<'s>) -> Result<Vec<Spanned<'s>>, ParseFailure> {
    let mut lexer = Lexer {
        text,
        at: 0,
        reading: Reading::Plain,
        tokens: vec![(0, first, 0)],
    };
    lexer.run()?;
    Ok(lexer.tokens)
}

struct Lexer<'s> {
    text: &'s str,
    at: usize,
    reading: Reading,
    tokens: Vec<Spanned<'s>>,
}

/// The quote that ends a name which may hold quotes itself.
fn find_last_quote(text: &str) -> Option<usize> {
    let is_last = |at: &usize| {
        let after = text[at + 1..].chars().next();
        after.is_none_or(|ch| ch.is_whitespace() || "<#${".contains(ch))
    };
    text.match_indices('"').map(|(at, _)| at).find(is_last)
}

/// Properties that may stand inside `#back:red;line:blue`.
const COLOR_PARTS: [&str; 9] = [
    "text",
    "back",
    "header",
    "line",
    "line.dashed",
    "line.dotted",
    "line.bold",
    "shadowing",
    "border",
];

impl<'s> Lexer<'s> {
    fn run(&mut self) -> Result<(), ParseFailure> {
        while let Some(offset) = self.rest().find(|ch: char| !ch.is_whitespace()) {
            self.at += offset;
            self.read_token()?;
        }
        Ok(())
    }

    fn rest(&self) -> &'s str {
        &self.text[self.at..]
    }

    fn push(&mut self, length: usize, token: Token<'s>) {
        let start = self.at;
        self.at += length;
        self.tokens.push((start, token, self.at));
    }

    fn last(&self) -> Option<Token<'s>> {
        self.tokens.last().map(|(_, token, _)| *token)
    }

    fn has(&self, matches: impl Fn(&Token<'s>) -> bool) -> bool {
        self.tokens.iter().any(|(_, token, _)| matches(token))
    }

    fn is_note(&self) -> bool {
        matches!(self.tokens.first(), Some((_, Token::Note, _)))
    }

    fn has_arrow(&self) -> bool {
        self.has(|token| matches!(token, Token::Body(_)))
    }

    fn has_name(&self) -> bool {
        self.has(|token| {
            matches!(
                token,
                Token::Word(_)
                    | Token::Quoted(_)
                    | Token::Bracketed(_)
                    | Token::Round(_)
                    | Token::RoundSlash(_)
                    | Token::Colons(_)
                    | Token::ColonsSlash(_)
                    | Token::Bar(_)
            )
        })
    }

    /// The name of an element is due here.
    fn expects_name(&self) -> bool {
        match self.last() {
            None => true,
            Some(token) => matches!(
                token,
                Token::Keyword(_)
                    | Token::As
                    | Token::Of
                    | Token::Extends
                    | Token::Implements
                    | Token::Ring
                    | Token::Weight(_)
                    | Token::Body(_)
                    | Token::Head(_)
                    | Token::Style(_)
            ),
        }
    }

    /// Commands that are a fixed phrase or are read word by word.
    fn read_command(&mut self) -> bool {
        let text = self.text.trim();
        let words: Vec<_> = text.split_whitespace().collect();
        let lower: Vec<_> = words.iter().map(|word| word.to_ascii_lowercase()).collect();
        let lower: Vec<_> = lower.iter().map(String::as_str).collect();
        let token = match lower.as_slice() {
            ["left", "to", "right", "direction"] => Token::Flow(Flow::Right),
            ["top", "to", "bottom", "direction"] => Token::Flow(Flow::Down),
            ["end", "state"] | ["endstate"] => Token::CloseBrace,
            ["newpage" | "allowmixing" | "allow_mixing" | "layout_new_line"] => Token::Ignored,
            ["allow", "mixing"] => Token::Ignored,
            ["hide" | "show", "footbox"] => Token::Ignored,
            [verb, _, ..] if find_verb(verb).is_some() => {
                return self.read_words(&words, find_verb(verb));
            }
            ["set", "separator" | "namespaceseparator", _] => {
                self.push(0, Token::SetSeparator);
                self.push(0, Token::RestWord(words[2]));
                return true;
            }
            _ if is_line_of(text, '-') => Token::Region(Stacking::Below),
            _ if is_line_of(text, '|') => Token::Region(Stacking::Beside),
            _ => return false,
        };
        self.push(self.text.len(), token);
        true
    }

    fn read_words(&mut self, words: &[&'s str], verb: Option<Verb>) -> bool {
        self.tokens
            .extend(verb.map(|verb| (0, Token::Verb(verb), 0)));
        for word in &words[1..] {
            self.push(0, Token::RestWord(word));
        }
        true
    }

    fn read_token(&mut self) -> Result<(), ParseFailure> {
        let rest = self.rest();
        if self.read_arrow() {
            return Ok(());
        }
        let is_read = match rest.as_bytes()[0] {
            b'"' => self.read_quoted(),
            b'[' => self.read_bracket(),
            b'(' => self.read_round(),
            b':' => self.read_colon(),
            b'<' => self.read_angle(),
            b'#' if self.starts_declaration() => self.read_visibility(),
            b'#' => self.read_hash(),
            b'$' if !self.expects_name() => self.read_tag(),
            b'@' if self.tokens.is_empty() => self.read_weight(),
            b'/' if self.reading != Reading::Plain && self.has_name() => self.read_role(),
            b'=' if rest.starts_with("==") => self.read_bar(),
            b'{' => self.read_brace(),
            b'}' if rest.trim_end().len() == 1 => {
                self.push(1, Token::CloseBrace);
                true
            }
            b',' => {
                self.at += 1;
                self.repeat_parent()
            }
            b'-' | b'+' | b'~' if self.starts_declaration() => self.read_visibility(),
            _ => false,
        };
        if is_read || self.read_word() {
            return Ok(());
        }
        Err(self.refuse())
    }

    fn refuse(&self) -> ParseFailure {
        let shown: String = self.rest().chars().take(40).collect();
        ParseFailure::owned_syntax(self.at..self.text.len(), format!("cannot read {shown:?}"))
    }

    fn read_arrow(&mut self) -> bool {
        if self.reading == Reading::Plain || self.has_arrow() || self.tokens.is_empty() {
            return false;
        }
        let Some(found) = arrow::find(self.rest()) else {
            return false;
        };
        let start = self.at;
        self.at += found.length;
        let moved = found
            .tokens
            .into_iter()
            .map(|(from, token, to)| (start + from, token, start + to));
        self.tokens.extend(moved);
        true
    }

    fn read_quoted(&mut self) -> bool {
        let inside = &self.rest()[1..];
        let is_declared =
            self.reading == Reading::Plain && matches!(self.last(), Some(Token::Keyword(_)));
        let last = is_declared.then(|| find_last_quote(inside)).flatten();
        match last.or_else(|| inside.find('"')) {
            Some(end) => {
                self.push(end + 2, Token::Quoted(&inside[..end]));
                true
            }
            None if self.last() == Some(Token::As) => {
                self.push(inside.len() + 1, Token::OpenQuote(inside));
                true
            }
            None => false,
        }
    }

    fn read_bracket(&mut self) -> bool {
        let rest = self.rest();
        if let Some(inside) = rest.strip_prefix("[[") {
            let Some(end) = inside.find("]]") else {
                return false;
            };
            // A link may hold square brackets of its own at the end.
            let extra = inside[end + 2..]
                .bytes()
                .take_while(|byte| *byte == b']')
                .count();
            self.push(end + extra + 4, Token::Link(&inside[..end + extra]));
            return true;
        }
        for (mark, pseudo) in PSEUDOS {
            if rest.starts_with(mark) {
                self.push(mark.len(), Token::Pseudo(pseudo));
                return true;
            }
        }
        match rest[1..].find(']') {
            Some(end) => self.push(end + 2, Token::Bracketed(rest[1..=end].trim())),
            None => self.push(rest.len(), Token::OpenBracket(&rest[1..])),
        }
        true
    }

    fn read_round(&mut self) -> bool {
        let rest = self.rest();
        if rest.starts_with("()") {
            self.push(2, Token::Ring);
            return true;
        }
        let Some(end) = rest.find(')') else {
            return false;
        };
        let inside = rest[1..end].trim();
        if rest[end + 1..].starts_with('/') && !rest[end + 1..].starts_with("//") {
            self.push(end + 2, Token::RoundSlash(inside));
        } else {
            self.push(end + 1, Token::Round(inside));
        }
        true
    }

    /// `:actor:` where a name may start, else the text after a colon.
    fn read_colon(&mut self) -> bool {
        let inside = &self.rest()[1..];
        let is_actor = self.expects_name()
            || (self.reading != Reading::Plain
                && matches!(self.last(), Some(Token::Quoted(_)))
                && self.has_arrow());
        if is_actor
            && !inside.starts_with([' ', ':'])
            && let Some(end) = inside.find(':')
        {
            let name = inside[..end].trim();
            let is_business = inside[end + 1..].starts_with('/');
            let token = if is_business {
                Token::ColonsSlash(name)
            } else {
                Token::Colons(name)
            };
            self.push(end + 2 + usize::from(is_business), token);
            return true;
        }
        self.push(inside.len() + 1, Token::Text(inside.trim()));
        true
    }

    fn read_angle(&mut self) -> bool {
        let rest = self.rest();
        if rest.starts_with("<>") {
            self.push(2, Token::Keyword(Keyword::Diamond));
            return true;
        }
        if let Some(inside) = rest.strip_prefix("<<") {
            let Some(end) = inside.find(">>") else {
                return false;
            };
            let name = inside[..end].trim();
            let is_early = self.reading != Reading::Plain && !self.has_arrow();
            let token = if is_early {
                Token::PointStereotype(name)
            } else {
                Token::Stereotype(name)
            };
            self.push(end + 4, token);
            return true;
        }
        let Some(end) = find_closing_angle(rest) else {
            return false;
        };
        self.push(end + 1, Token::Generic(rest[1..end].trim()));
        true
    }

    fn read_hash(&mut self) -> bool {
        let rest = self.rest();
        if self.expects_name() && !matches!(self.last(), Some(Token::Keyword(_))) {
            return false;
        }
        if let Some(outline) = rest.strip_prefix("##") {
            let length = outline
                .find(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '[' | ']' | '.')))
                .unwrap_or(outline.len());
            self.push(length + 2, Token::Outline(&outline[..length]));
            return true;
        }
        let length = color_length(&rest[1..]);
        if length == 0 {
            return false;
        }
        self.push(length + 1, Token::Color(&rest[1..=length]));
        true
    }

    fn read_tag(&mut self) -> bool {
        let name = &self.rest()[1..];
        let length = name
            .find(|ch: char| ch.is_whitespace() || "{}\"<>$".contains(ch))
            .unwrap_or(name.len());
        self.push(length + 1, Token::Tag(&name[..length]));
        true
    }

    fn read_weight(&mut self) -> bool {
        let digits = &self.rest()[1..];
        let length = digits
            .bytes()
            .take_while(|byte| byte.is_ascii_digit() || *byte == b'.')
            .count();
        let is_weight = length > 0 && digits[length..].starts_with(' ');
        if is_weight {
            self.push(length + 1, Token::Weight(&digits[..length]));
        }
        is_weight
    }

    fn read_role(&mut self) -> bool {
        let role = &self.rest()[1..];
        if let Some(inside) = role.strip_prefix('"')
            && let Some(end) = inside.find('"')
        {
            self.push(end + 3, Token::Role(&inside[..end]));
            return true;
        }
        let length = role.find(char::is_whitespace).unwrap_or(role.len());
        self.push(length + 1, Token::Role(&role[..length]));
        length > 0
    }

    fn read_bar(&mut self) -> bool {
        let inside = self.rest().trim_start_matches('=');
        let opening = self.rest().len() - inside.len();
        let Some(end) = inside.find("==") else {
            return false;
        };
        let closing = inside[end..]
            .bytes()
            .take_while(|byte| *byte == b'=')
            .count();
        self.push(opening + end + closing, Token::Bar(inside[..end].trim()));
        end > 0
    }

    fn read_brace(&mut self) -> bool {
        match self.rest()[1..].trim() {
            "" | "}" => {
                self.push(1, Token::OpenBrace);
                true
            }
            _ => false,
        }
    }

    /// Repeats the word in front of a list for each of its names: `implements A, B`.
    fn repeat_parent(&mut self) -> bool {
        let parent = self.tokens.iter().rev().map(|(_, token, _)| *token);
        let parent = parent
            .into_iter()
            .find(|token| matches!(token, Token::Extends | Token::Implements));
        match parent {
            Some(token) => self.push(0, token),
            None => return false,
        }
        true
    }

    /// Whether a sign here can be the visibility of a class.
    fn starts_declaration(&self) -> bool {
        self.reading == Reading::Plain && self.tokens.is_empty()
    }

    fn read_visibility(&mut self) -> bool {
        let rest = self.rest();
        let word = rest[1..].split_whitespace().next().unwrap_or("");
        let is_visibility = Keyword::find(word).is_some();
        if is_visibility {
            self.push(1, Token::Visibility(rest.as_bytes()[0].into()));
        }
        is_visibility
    }

    fn read_word(&mut self) -> bool {
        let rest = self.rest();
        let length = self.word_length(rest);
        if length == 0 {
            return false;
        }
        let word = &rest[..length];
        if let Some((length, token)) = self.find_keyword(word) {
            self.push(length, token);
            return true;
        }
        // `Class::"method(int)"`
        let owner = word.strip_suffix("::").map_or(length, str::len);
        if let Some(end) = rest[owner..]
            .strip_prefix("::\"")
            .and_then(|member| member.find('"'))
        {
            let whole = owner + end + 4;
            self.push(whole, Token::Word(&rest[..whole]));
            return true;
        }
        if PSEUDOS
            .iter()
            .any(|(mark, _)| rest[length..].starts_with(mark))
        {
            self.push(length, Token::Owner(word));
            return true;
        }
        self.push(length, Token::Word(word));
        true
    }

    /// A keyword at a place where it cannot be a name.
    fn find_keyword(&self, word: &str) -> Option<(usize, Token<'s>)> {
        let lower = word.to_ascii_lowercase();
        if self.tokens.is_empty()
            || matches!(self.last(), Some(Token::Visibility(_) | Token::Weight(_)))
        {
            return self.find_first_keyword(&lower);
        }
        if self.is_note() {
            return self.find_note_word(&lower);
        }
        if self.expects_name() && self.last() != Some(Token::Ring) && !self.has_name() {
            return None;
        }
        if matches!(
            self.last(),
            Some(Token::As | Token::Extends | Token::Implements)
        ) {
            return None;
        }
        let token = match lower.as_str() {
            "as" => Token::As,
            "extends" if self.reading == Reading::Plain => Token::Extends,
            "implements" if self.reading == Reading::Plain => Token::Implements,
            "begin" if self.has(|token| *token == Token::Keyword(Keyword::State)) => {
                Token::OpenBrace
            }
            _ => return None,
        };
        Some((lower.len(), token))
    }

    fn find_first_keyword(&self, word: &str) -> Option<(usize, Token<'s>)> {
        let after = &self.rest()[word.len()..];
        let next = after.trim_start();
        if self.reading != Reading::Plain {
            let is_followed = after.starts_with(' ')
                && next.starts_with(|ch: char| ch.is_alphanumeric() || ch == '_');
            return Keyword::find(word)
                .filter(|_| is_followed && !next.starts_with("o-") && !next.starts_with("x-"))
                .map(|keyword| (word.len(), Token::Keyword(keyword)));
        }
        if matches!(word, "note" | "hnote" | "rnote" | "constraint") {
            return Some((word.len(), Token::Note));
        }
        if word == "url" && !next.is_empty() {
            let skipped = ["of ", "for "]
                .iter()
                .find(|prefix| next.starts_with(**prefix));
            let gap = after.len() - next.len();
            return Some((
                word.len() + skipped.map_or(0, |prefix| gap + prefix.len()),
                Token::UrlOf,
            ));
        }
        let (word, length) = match word.strip_prefix("mix_") {
            Some(inner) => (inner, word.len()),
            None => (word, word.len()),
        };
        if matches!(word, "abstract" | "static") && next.starts_with("class") {
            let keyword = if word == "abstract" {
                Keyword::Abstract
            } else {
                Keyword::Static
            };
            let gap = after.len() - next.len();
            return Some((length + gap + "class".len(), Token::Keyword(keyword)));
        }
        if after.trim() == "=" || next.starts_with(':') && !next[1..].contains(':') {
            return None;
        }
        Keyword::find(word).map(|keyword| (length, Token::Keyword(keyword)))
    }

    fn find_note_word(&self, word: &str) -> Option<(usize, Token<'s>)> {
        let token = match (self.last()?, word) {
            (Token::Note, "left") => Token::Side(Side::Left),
            (Token::Note, "right") => Token::Side(Side::Right),
            (Token::Note, "top") => Token::Side(Side::Top),
            (Token::Note, "bottom") => Token::Side(Side::Bottom),
            (Token::Note | Token::Side(_), "on" | "of") => {
                let after = self.rest()[word.len()..].trim_start();
                let gap = self.rest().len() - word.len() - after.len();
                let target = ["links", "link"].iter().find(|target| {
                    after
                        .strip_prefix(**target)
                        .is_some_and(|rest| !rest.starts_with(is_word_char))
                });
                match target {
                    Some(target) => return Some((word.len() + gap + target.len(), Token::OnLink)),
                    None if word == "of" => Token::Of,
                    None => return None,
                }
            }
            (Token::Of | Token::As, _) => return None,
            (_, "as") => Token::As,
            _ => return None,
        };
        Some((word.len(), token))
    }

    fn word_length(&self, rest: &str) -> usize {
        match (self.reading, self.last()) {
            (Reading::Plain, None | Some(Token::Visibility(_))) => first_word_length(rest),
            (Reading::Plain, Some(Token::Keyword(keyword))) if keyword.is_class() => {
                class_name_length(rest)
            }
            (Reading::Plain, _) => plain_name_length(rest),
            (Reading::Joined, _) => joined_length(rest, "-./\\@&+"),
            (Reading::Split, _) => joined_length(rest, "./\\@"),
        }
    }
}

const PSEUDOS: [(&str, Pseudo); 3] = [
    ("[*]", Pseudo::Circle),
    ("[H]", Pseudo::History),
    ("[H*]", Pseudo::DeepHistory),
];

fn find_verb(word: &str) -> Option<Verb> {
    match word {
        "hide" | "hide-class" => Some(Verb::Hide),
        "show" | "show-class" => Some(Verb::Show),
        "remove" => Some(Verb::Remove),
        "restore" => Some(Verb::Restore),
        _ => None,
    }
}

fn is_line_of(text: &str, mark: char) -> bool {
    text.len() > 1 && text.chars().all(|ch| ch == mark)
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '$') || is_combining(ch)
}

/// Marks that change the letter before them, as in Hindi, and emoji joiners.
fn is_combining(ch: char) -> bool {
    matches!(ch, '\u{300}'..='\u{36f}' | '\u{900}'..='\u{dff}' | '\u{200d}' | '\u{fe0f}')
}

/// Words with single characters of `joiners`, or `::`, between them.
fn joined_length(text: &str, joiners: &str) -> usize {
    let mut length = 0;
    loop {
        let rest = &text[length..];
        let joint = match rest.chars().next() {
            Some(':') if rest.starts_with("::") => 2,
            Some(ch) if joiners.contains(ch) => ch.len_utf8(),
            _ => 0,
        };
        let word = &rest[joint..];
        let word_length = word.find(|ch| !is_word_char(ch)).unwrap_or(word.len());
        // Only a full qualifier may start a name, as in `.pkg.Class`.
        if word_length == 0 {
            return length;
        }
        length += joint + word_length;
    }
}

/// A keyword, with the slash of `actor/`, or a name.
fn first_word_length(text: &str) -> usize {
    let length = joined_length(text, ".-/\\@");
    let is_business =
        text[length..].starts_with('/') && matches!(&text[..length], "actor" | "usecase");
    length + usize::from(is_business)
}

/// Class names hold anything but spaces, braces, quotes and angle brackets.
fn class_name_length(text: &str) -> usize {
    let end = text
        .char_indices()
        .find(|(at, ch)| {
            ch.is_whitespace()
                || "{}\"<>".contains(*ch)
                || (*ch == '[' && text[*at..].starts_with("[["))
        })
        .map_or(text.len(), |(at, _)| at);
    text[..end].trim_end_matches([':', ',']).len()
}

fn plain_name_length(text: &str) -> usize {
    text.char_indices()
        .find(|(at, ch)| {
            let is_single_colon =
                *ch == ':' && !text[*at..].starts_with("::") && !text[..*at].ends_with(':');
            ch.is_whitespace() || "{}\"<>#[](),".contains(*ch) || is_single_colon
        })
        .map_or(text.len(), |(at, _)| at)
}

/// The index of the `>` that closes the first `<`.
fn find_closing_angle(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (at, ch) in text.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' if depth == 1 => return Some(at),
            '>' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The length of `red`, `red|blue` or `back:red;line.dashed;text:blue`.
fn color_length(text: &str) -> usize {
    let mut length = 0;
    for (at, ch) in text.char_indices() {
        let is_part_name = || {
            COLOR_PARTS.contains(&text[length_of_parts(&text[..at])..at].trim_start_matches('#'))
        };
        match ch {
            ':' if is_part_name() => {}
            _ if ch.is_alphanumeric()
                || matches!(ch, '#' | ';' | '.' | '-' | '\\' | '/' | '|' | '_' | '?') => {}
            _ => break,
        }
        length = at + ch.len_utf8();
    }
    length
}

/// Where the last part of a list of colours starts.
fn length_of_parts(text: &str) -> usize {
    text.rfind(';').map_or(0, |at| at + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str, reading: Reading) -> Vec<Token<'_>> {
        lex(text, reading)
            .unwrap()
            .into_iter()
            .map(|(_, token, _)| token)
            .collect()
    }

    #[test]
    fn should_read_attributes_of_a_declaration() {
        // given
        let text = "abstract class Foo<T, List<U>> <<(E,red) entity>> $tag [[http://x.y tip]] #back:red;line:blue {";
        // when
        let tokens = read(text, Reading::Plain);
        // then
        assert_eq!(
            tokens,
            [
                Token::Keyword(Keyword::Abstract),
                Token::Word("Foo"),
                Token::Generic("T, List<U>"),
                Token::Stereotype("(E,red) entity"),
                Token::Tag("tag"),
                Token::Link("http://x.y tip"),
                Token::Color("back:red;line:blue"),
                Token::OpenBrace,
            ]
        );
    }

    #[test]
    fn should_keep_words_that_are_only_sometimes_keywords() {
        // given
        let cases = [
            (
                "class class",
                vec![Token::Keyword(Keyword::Class), Token::Word("class")],
            ),
            ("note : text", vec![Token::Note, Token::Text("text")]),
            (
                "node : text",
                vec![Token::Word("node"), Token::Text("text")],
            ),
            (
                "state as as as",
                vec![
                    Token::Keyword(Keyword::State),
                    Token::Word("as"),
                    Token::As,
                    Token::Word("as"),
                ],
            ),
        ];
        for (text, expected) in cases {
            // when
            let tokens = read(text, Reading::Plain);
            // then
            assert_eq!(tokens, expected, "{text}");
        }
    }

    #[test]
    fn should_end_a_colour_before_the_text() {
        // given
        let text = "note left of A #red: text";
        // when
        let tokens = read(text, Reading::Plain);
        // then
        assert_eq!(tokens[4..], [Token::Color("red"), Token::Text("text")]);
    }
}
