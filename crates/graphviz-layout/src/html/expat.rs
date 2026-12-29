/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! The part of the XML parser "expat" that common/htmllex.c uses, written anew: labels are fed to it piece by piece.
//!
//! Every error it finds ends the parse, and the label with it, so errors carry no reason.

use crate::label::charset::latin1_to_utf8;

pub(super) type Attributes = Vec<(String, String)>;

pub(super) trait XmlHandler {
    fn start_element(&mut self, name: &str, atts: Attributes);
    fn end_element(&mut self, name: &str);
    fn character_data(&mut self, s: &[u8]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum XmlEncoding {
    Utf8,
    Latin1,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct XmlError;

/// Why a token could not be read.
enum Stop {
    /// It may go on in the next piece.
    Partial,
    Invalid,
}

type Scan<T> = Result<T, Stop>;

pub(super) struct XmlParser {
    encoding: XmlEncoding,
    pending: Vec<u8>,
    /// Length of the unfinished token when it was last tried: expat waits until twice as much is there.
    partial_token_bytes_before: usize,
    open_elements: Vec<String>,
    in_cdata: bool,
    failed: bool,
    root_closed: bool,
}

impl XmlParser {
    pub(super) fn new(encoding: XmlEncoding) -> Self {
        Self {
            encoding,
            pending: Vec::new(),
            partial_token_bytes_before: 0,
            open_elements: Vec::new(),
            in_cdata: false,
            failed: false,
            root_closed: false,
        }
    }

    pub(super) fn parse(
        &mut self,
        piece: &[u8],
        handler: &mut dyn XmlHandler,
    ) -> Result<(), XmlError> {
        if self.failed {
            return Err(XmlError);
        }
        match self.encoding {
            XmlEncoding::Utf8 => self.pending.extend_from_slice(piece),
            XmlEncoding::Latin1 => append_latin1(piece, &mut self.pending),
        }
        let have_now = self.pending.len();
        if have_now < self.partial_token_bytes_before.saturating_mul(2) {
            return Ok(());
        }
        let buffer = std::mem::take(&mut self.pending);
        let result = self.read_tokens(&buffer, handler);
        let Ok(consumed) = result else {
            self.failed = true;
            return Err(XmlError);
        };
        self.partial_token_bytes_before = if consumed == 0 { have_now } else { 0 };
        self.pending = buffer[consumed..].to_vec();
        Ok(())
    }

    /// Reads as many tokens as are complete and returns their length.
    fn read_tokens(
        &mut self,
        buffer: &[u8],
        handler: &mut dyn XmlHandler,
    ) -> Result<usize, XmlError> {
        let mut at = 0;
        while at < buffer.len() {
            match self.read_token(&buffer[at..], handler) {
                Ok(length) => at += length,
                Err(Stop::Partial) => break,
                Err(Stop::Invalid) => return Err(XmlError),
            }
        }
        Ok(at)
    }

    fn read_token(&mut self, s: &[u8], handler: &mut dyn XmlHandler) -> Scan<usize> {
        if self.in_cdata {
            return self.read_cdata(s, handler);
        }
        if self.root_closed {
            // only white space may follow, and nothing that follows makes a valid label
            return if is_xml_space(s[0]) {
                Ok(1)
            } else {
                Err(Stop::Invalid)
            };
        }
        match s[0] {
            b'<' => self.read_markup(s, handler),
            b'&' => {
                let (c, length) = scan_reference(s)?;
                handler.character_data(c.encode_utf8(&mut [0; 4]).as_bytes());
                Ok(length)
            }
            _ => read_text(s, handler),
        }
    }

    fn read_cdata(&mut self, s: &[u8], handler: &mut dyn XmlHandler) -> Scan<usize> {
        if s.starts_with(b"]]>") {
            self.in_cdata = false;
            return Ok(3);
        }
        if s == b"]" || s == b"]]" {
            return Err(Stop::Partial);
        }
        let mut at = scan_char(s)?;
        while at < s.len() && s[at] != b']' {
            at += scan_char(&s[at..])?;
        }
        handler.character_data(&s[..at]);
        Ok(at)
    }

    fn read_markup(&mut self, s: &[u8], handler: &mut dyn XmlHandler) -> Scan<usize> {
        const CDATA: &[u8] = b"<![CDATA[";
        match byte(s, 1)? {
            b'/' => self.read_end_tag(s, handler),
            b'?' => skip_processing_instruction(s),
            b'!' if byte(s, 2)? == b'-' => skip_comment(s),
            b'!' => {
                let length = CDATA.len().min(s.len());
                if s[..length] != CDATA[..length] {
                    return Err(Stop::Invalid);
                }
                if length < CDATA.len() {
                    return Err(Stop::Partial);
                }
                self.in_cdata = true;
                Ok(length)
            }
            _ => self.read_start_tag(s, handler),
        }
    }

    fn read_end_tag(&mut self, s: &[u8], handler: &mut dyn XmlHandler) -> Scan<usize> {
        let (name, name_length) = scan_name(&s[2..])?;
        let mut at = 2 + name_length;
        at += scan_space(&s[at..])?;
        if byte(s, at)? != b'>' || self.open_elements.last() != Some(&name) {
            return Err(Stop::Invalid);
        }
        self.close_element(&name, handler);
        Ok(at + 1)
    }

    fn close_element(&mut self, name: &str, handler: &mut dyn XmlHandler) {
        self.open_elements.pop();
        self.root_closed = self.open_elements.is_empty();
        handler.end_element(name);
    }

    fn read_start_tag(&mut self, s: &[u8], handler: &mut dyn XmlHandler) -> Scan<usize> {
        let (name, name_length) = scan_name(&s[1..])?;
        let mut at = 1 + name_length;
        let mut atts = Attributes::new();
        loop {
            let space = scan_space(&s[at..])?;
            at += space;
            match byte(s, at)? {
                b'>' => {
                    self.open_elements.push(name.clone());
                    handler.start_element(&name, atts);
                    return Ok(at + 1);
                }
                b'/' => {
                    if byte(s, at + 1)? != b'>' {
                        return Err(Stop::Invalid);
                    }
                    self.open_elements.push(name.clone());
                    handler.start_element(&name, atts);
                    self.close_element(&name, handler);
                    return Ok(at + 2);
                }
                _ if space == 0 => return Err(Stop::Invalid),
                _ => at += scan_attribute(&s[at..], &mut atts)?,
            }
        }
    }
}

fn append_latin1(piece: &[u8], buffer: &mut Vec<u8>) {
    for &c in piece {
        if c.is_ascii() {
            buffer.push(c);
        } else {
            buffer.extend_from_slice(&latin1_to_utf8(&[c]));
        }
    }
}

fn read_text(s: &[u8], handler: &mut dyn XmlHandler) -> Scan<usize> {
    let mut at = 0;
    while at < s.len() && s[at] != b'<' && s[at] != b'&' {
        if s[at] == b']' {
            if s[at..].starts_with(b"]]>") {
                return Err(Stop::Invalid);
            }
            if s[at..] == *b"]" || s[at..] == *b"]]" {
                break;
            }
        }
        at += scan_char(&s[at..])?;
    }
    if at == 0 {
        return Err(Stop::Partial);
    }
    handler.character_data(&s[..at]);
    Ok(at)
}

fn byte(s: &[u8], at: usize) -> Scan<u8> {
    s.get(at).copied().ok_or(Stop::Partial)
}

fn is_xml_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n')
}

fn scan_space(s: &[u8]) -> Scan<usize> {
    s.iter()
        .position(|&c| !is_xml_space(c))
        .ok_or(Stop::Partial)
}

/// The character at the start. Pieces never end within a character of a valid label.
fn decode_char(s: &[u8]) -> Scan<char> {
    let length = match s[0] {
        0..0x80 => 1,
        0x80..0xE0 => 2,
        0xE0..0xF0 => 3,
        _ => 4,
    };
    let text = s.get(..length).and_then(|c| std::str::from_utf8(c).ok());
    text.and_then(|text| text.chars().next())
        .ok_or(Stop::Invalid)
}

/// Length of the character at the start, which must be one that XML allows.
fn scan_char(s: &[u8]) -> Scan<usize> {
    let c = decode_char(s)?;
    if is_xml_char(c) {
        return Ok(c.len_utf8());
    }
    Err(Stop::Invalid)
}

fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..)
}

fn scan_name(s: &[u8]) -> Scan<(String, usize)> {
    let mut name = String::new();
    let mut at = 0;
    loop {
        byte(s, at)?;
        let c = decode_char(&s[at..])?;
        let starts_name = c.is_alphabetic() || c == '_' || c == ':';
        let continues_name = at > 0 && (c.is_ascii_digit() || matches!(c, '-' | '.' | '\u{b7}'));
        if !(starts_name || continues_name) {
            break;
        }
        name.push(c);
        at += c.len_utf8();
    }
    if name.is_empty() {
        return Err(Stop::Invalid);
    }
    Ok((name, at))
}

fn scan_attribute(s: &[u8], atts: &mut Attributes) -> Scan<usize> {
    let (name, mut at) = scan_name(s)?;
    at += scan_space(&s[at..])?;
    if byte(s, at)? != b'=' {
        return Err(Stop::Invalid);
    }
    at += 1;
    at += scan_space(&s[at..])?;
    let quote = byte(s, at)?;
    if !matches!(quote, b'"' | b'\'') {
        return Err(Stop::Invalid);
    }
    at += 1;
    let mut value = String::new();
    loop {
        match byte(s, at)? {
            c if c == quote => break,
            b'<' => return Err(Stop::Invalid),
            b'&' => {
                let (c, length) = scan_reference(&s[at..])?;
                value.push(c);
                at += length;
            }
            b'\r' if byte(s, at + 1)? == b'\n' => at += 1,
            b'\t' | b'\r' | b'\n' => {
                value.push(' ');
                at += 1;
            }
            _ => {
                let length = scan_char(&s[at..])?;
                value.push(decode_char(&s[at..])?);
                at += length;
            }
        }
    }
    if atts.iter().any(|(known, _)| *known == name) {
        return Err(Stop::Invalid);
    }
    atts.push((name, value));
    Ok(at + 1)
}

/// The character that "&...;" stands for. Only the five names of XML itself are known.
fn scan_reference(s: &[u8]) -> Scan<(char, usize)> {
    if byte(s, 1)? == b'#' {
        return scan_character_number(s);
    }
    let (name, length) = scan_name(&s[1..])?;
    if byte(s, 1 + length)? != b';' {
        return Err(Stop::Invalid);
    }
    let c = match name.as_str() {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "quot" => '"',
        "apos" => '\'',
        _ => return Err(Stop::Invalid),
    };
    Ok((c, length + 2))
}

fn scan_character_number(s: &[u8]) -> Scan<(char, usize)> {
    let (radix, first) = if byte(s, 2)? == b'x' {
        (16, 3)
    } else {
        (10, 2)
    };
    let mut n = 0u32;
    let mut at = first;
    while let Some(digit) = char::from(byte(s, at)?).to_digit(radix) {
        n = (n * radix + digit).min(0x11_0000);
        at += 1;
    }
    if at == first || s[at] != b';' {
        return Err(Stop::Invalid);
    }
    let c = char::from_u32(n).filter(|&c| is_xml_char(c));
    Ok((c.ok_or(Stop::Invalid)?, at + 1))
}

fn skip_comment(s: &[u8]) -> Scan<usize> {
    if byte(s, 3)? != b'-' {
        return Err(Stop::Invalid);
    }
    let mut at = 4;
    loop {
        if byte(s, at)? == b'-' && byte(s, at + 1)? == b'-' {
            return match byte(s, at + 2)? {
                b'>' => Ok(at + 3),
                _ => Err(Stop::Invalid),
            };
        }
        at += scan_char(&s[at..])?;
    }
}

fn skip_processing_instruction(s: &[u8]) -> Scan<usize> {
    let (target, length) = scan_name(&s[2..])?;
    if target.eq_ignore_ascii_case("xml") {
        return Err(Stop::Invalid);
    }
    let mut at = 2 + length;
    if !(is_xml_space(byte(s, at)?) || s[at] == b'?' && byte(s, at + 1)? == b'>') {
        return Err(Stop::Invalid);
    }
    loop {
        if byte(s, at)? == b'?' && byte(s, at + 1)? == b'>' {
            return Ok(at + 2);
        }
        at += scan_char(&s[at..])?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder(Vec<String>);

    impl XmlHandler for Recorder {
        fn start_element(&mut self, name: &str, atts: Attributes) {
            self.0.push(format!("<{name} {atts:?}"));
        }

        fn end_element(&mut self, name: &str) {
            self.0.push(format!("/{name}"));
        }

        fn character_data(&mut self, s: &[u8]) {
            self.0.push(String::from_utf8_lossy(s).into_owned());
        }
    }

    fn parse_all(pieces: &[&str]) -> Result<Vec<String>, XmlError> {
        let mut parser = XmlParser::new(XmlEncoding::Utf8);
        let mut recorder = Recorder::default();
        for piece in pieces {
            parser.parse(piece.as_bytes(), &mut recorder)?;
        }
        Ok(recorder.0)
    }

    #[test]
    fn should_report_elements_attributes_and_text() {
        // given
        let pieces = [
            "<a>",
            "x&#65;&lt;",
            "<b c='1&amp;\n2'/>",
            "<!-- d -->",
            "</a>",
        ];
        // when
        let events = parse_all(&pieces);
        // then
        let expected = ["<a []", "x", "A", "<", "<b [(\"c\", \"1& 2\")]", "/b", "/a"];
        assert_eq!(events, Ok(expected.map(str::to_owned).to_vec()));
    }

    #[test]
    fn should_wait_for_twice_the_length_of_an_unfinished_token() {
        // given
        let pieces = ["<a>", "<b c='>", "'>", "x"];
        // when
        let events = parse_all(&pieces);
        // then
        assert_eq!(events, Ok(vec!["<a []".to_owned()]));
    }

    #[test]
    fn should_refuse_what_is_not_well_formed() {
        // given
        let labels = [
            "<a><b></a>",
            "<a>]]>",
            "<a b=c>",
            "<a b='1' b='2'>",
            "<a>&nbsp;",
            "<a b='<'>",
            "<a>&#0;",
            "<a><!DOCTYPE>",
        ];
        // when
        let results = labels.map(|label| parse_all(&[label]));
        // then
        assert!(results.iter().all(Result::is_err), "{results:?}");
    }
}
