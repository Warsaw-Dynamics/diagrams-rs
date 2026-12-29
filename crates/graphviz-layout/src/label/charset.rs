/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/utils.c: HTML entities and character sets.

use crate::shapes::utils::cstr;
use crate::text::entities::ENTITIES;

const ENTITY_NAME_LENGTH_MAX: usize = 8;

/// The value of the graph attribute "charset".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Charset {
    #[default]
    Utf8,
    Latin1,
    Big5,
}

/// "findCharset" of common/input.c; None for a name that nobody knows.
pub fn find_charset(name: &str) -> Option<Charset> {
    const LATIN1: [&str; 7] = [
        "latin-1",
        "latin1",
        "l1",
        "ISO-8859-1",
        "ISO_8859-1",
        "ISO8859-1",
        "ISO-IR-100",
    ];
    let is_one_of = |names: &[&str]| names.iter().any(|known| name.eq_ignore_ascii_case(known));
    if is_one_of(&LATIN1) {
        return Some(Charset::Latin1);
    }
    if is_one_of(&["big-5", "big5"]) {
        return Some(Charset::Big5);
    }
    is_one_of(&["utf-8", "utf8"]).then_some(Charset::Utf8)
}

fn find_entity(name: &[u8]) -> Option<i32> {
    ENTITIES
        .binary_search_by(|(known, _)| known.as_bytes().cmp(name))
        .ok()
        .map(|at| ENTITIES[at].1)
}

/// Translates a named entity to "&#...;" for the XML parser. "t" starts behind the "&"; the result is the length read.
/// An unknown entity is left for the XML parser to complain about.
pub(crate) fn scan_entity(t: &[u8], xb: &mut Vec<u8>) -> usize {
    xb.push(b'&');
    let name_end = t
        .iter()
        .take(ENTITY_NAME_LENGTH_MAX + 1)
        .position(|&c| c == b';');
    let Some(size) = name_end.filter(|&size| size >= 2) else {
        return 0;
    };
    let Some(value) = find_entity(&t[..size]) else {
        return 0;
    };
    xb.extend_from_slice(format!("#{value};").as_bytes());
    size + 1
}

/// The character number of the entity that starts behind the "&", and the length read. 0 without a known entity, and
/// then the length is 0 too, except for "&#0;".
fn html_entity(s: &[u8]) -> (u32, usize) {
    let byte = |i: usize| s.get(i).copied().unwrap_or(0);
    if byte(0) != b'#' {
        let name_end = s
            .iter()
            .take(ENTITY_NAME_LENGTH_MAX)
            .position(|&c| c == b';');
        let entity = name_end.and_then(|end| Some((find_entity(&s[..end])?, end)));
        return entity.map_or((0, 0), |(n, end)| (n as u32, end + 1));
    }
    let (radix, first) = match byte(1) {
        b'x' | b'X' => (16, 2),
        _ => (10, 1),
    };
    let mut n = 0u32;
    for i in first..8 {
        let Some(digit) = char::from(byte(i)).to_digit(radix) else {
            return if byte(i) == b';' { (n, i + 1) } else { (0, 0) };
        };
        n = n * radix + digit;
    }
    (0, 0)
}

/// Appends all bytes of the character but the last, which it returns.
fn cvt_and_append(c: u8, xb: &mut Vec<u8>) -> u8 {
    let mut s = latin1_to_utf8(&[c]);
    let last = s.pop().unwrap_or(c);
    xb.append(&mut s);
    last
}

/// Replaces HTML entities by their characters, and bytes that are not UTF-8 by the Latin-1 character.
pub(crate) fn html_entity_utf8(s: &[u8]) -> Vec<u8> {
    let s = cstr(s);
    let mut xb = Vec::with_capacity(s.len());
    let mut at = 0;
    while let Some(&first) = s.get(at) {
        at += 1;
        let mut c = first;
        let trailing = match c {
            0..0xC0 => 0,
            0xC0..0xE0 => 1,
            0xE0..0xF0 => 2,
            0xF0..0xF8 => 3,
            _ => {
                c = cvt_and_append(c, &mut xb);
                0
            }
        };
        if first == b'&' {
            let (v, length) = html_entity(&s[at..]);
            at += length;
            if v != 0 {
                c = append_entity(v, &mut xb);
            }
        }
        for _ in 0..trailing {
            match s.get(at) {
                Some(&next) if next & 0xC0 == 0x80 => {
                    xb.push(c);
                    c = next;
                    at += 1;
                }
                _ => {
                    c = cvt_and_append(c, &mut xb);
                    break;
                }
            }
        }
        xb.push(c);
    }
    xb
}

/// Appends all bytes of the character but the last, which it returns. The limits are off by one, as in the original.
fn append_entity(v: u32, xb: &mut Vec<u8>) -> u8 {
    if v < 0x7F {
        return v as u8;
    }
    if v < 0x07FF {
        xb.push(((v >> 6) | 0xC0) as u8);
    } else {
        xb.push(((v >> 12) | 0xE0) as u8);
        xb.push((((v >> 6) & 0x3F) | 0x80) as u8);
    }
    ((v & 0x3F) | 0x80) as u8
}

/// Converts Latin-1 to UTF-8 and replaces HTML entities by their characters.
pub(crate) fn latin1_to_utf8(s: &[u8]) -> Vec<u8> {
    let s = cstr(s);
    let mut xb = Vec::with_capacity(s.len());
    let mut at = 0;
    while let Some(&c) = s.get(at) {
        at += 1;
        let mut v = u32::from(c);
        if c == b'&' {
            let (entity, length) = html_entity(&s[at..]);
            at += length;
            if entity != 0 {
                v = entity;
            }
        }
        let last = append_entity(v, &mut xb);
        xb.push(last);
    }
    xb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_replace_entities() {
        // given
        let text = "&lt;&#65;&#x42;&eacute;&larr;&nope;&#0;&".as_bytes();
        // when
        let utf8 = html_entity_utf8(text);
        // then
        assert_eq!(String::from_utf8_lossy(&utf8), "<AB\u{e9}\u{2190}&nope;&&");
    }

    #[test]
    fn should_treat_invalid_utf8_as_latin1() {
        // given
        let text = b"caf\xE9 \xC3\xA9 \xFF";
        // when
        let utf8 = html_entity_utf8(text);
        // then
        assert_eq!(String::from_utf8_lossy(&utf8), "caf\u{e9} \u{e9} \u{ff}");
    }

    #[test]
    fn should_convert_latin1() {
        // given
        let text = b"\xE9&amp;\xFC";
        // when
        let utf8 = latin1_to_utf8(text);
        // then
        assert_eq!(String::from_utf8_lossy(&utf8), "\u{e9}&\u{fc}");
    }

    #[test]
    fn should_write_known_entities_as_numbers_for_the_xml_parser() {
        // given
        let mut xb = Vec::new();
        // when
        let lengths = [
            scan_entity(b"nbsp;x", &mut xb),
            scan_entity(b"foo;x", &mut xb),
        ];
        // then
        assert_eq!(lengths, [5, 0]);
        assert_eq!(xb, b"&#160;&");
    }
}
