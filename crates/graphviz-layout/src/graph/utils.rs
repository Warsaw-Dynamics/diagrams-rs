/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/utils.c (attribute values, union-find) and util/gv_math.h, with the C library
//! functions they need.

use super::{Agsym, GraphId, Gv, Obj};
use crate::model::NodeId;

fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn skip_space(s: &[u8]) -> usize {
    s.iter().position(|&c| !is_space(c)).unwrap_or(s.len())
}

fn sign_length(s: &[u8]) -> usize {
    usize::from(matches!(s.first(), Some(b'+' | b'-')))
}

fn count_digits(s: &[u8]) -> usize {
    s.iter()
        .position(|c| !c.is_ascii_digit())
        .unwrap_or(s.len())
}

/// C's "strtol" to base 10: the value, clamped to the range of "long", and the length read; 0 without a number.
pub fn strtol(s: impl AsRef<[u8]>) -> (i64, usize) {
    let s = s.as_ref();
    let start = skip_space(s);
    let digits = start + sign_length(&s[start..]);
    let end = digits + count_digits(&s[digits..]);
    if end == digits {
        return (0, 0);
    }
    let negative = s[start] == b'-';
    let magnitude = s[digits..end].iter().fold(0i128, |value, &c| {
        (value * 10 + i128::from(c - b'0')).min(i128::from(i64::MAX) + 1)
    });
    let value = if negative { -magnitude } else { magnitude };
    let clamped = value.clamp(i128::from(i64::MIN), i128::from(i64::MAX));
    (i64::try_from(clamped).unwrap_or(i64::MAX), end)
}

/// C's "strtod" in the C locale: the value and the length read; 0 without a number.
pub fn strtod(s: impl AsRef<[u8]>) -> (f64, usize) {
    let s = s.as_ref();
    let start = skip_space(s);
    let first = start + sign_length(&s[start..]);
    let negative = s.get(start) == Some(&b'-');
    let signed = |value: f64| if negative { -value } else { value };
    let rest = &s[first..];
    if let Some((value, length)) = read_special(rest) {
        return (signed(value), first + length);
    }
    if let Some((value, length)) = read_hexadecimal(rest) {
        return (signed(value), first + length);
    }
    let length = decimal_length(rest);
    let value = std::str::from_utf8(&rest[..length])
        .ok()
        .and_then(|text| text.parse::<f64>().ok());
    match value {
        Some(value) => (signed(value), first + length),
        None => (0.0, 0),
    }
}

fn starts_with_ignoring_case(s: &[u8], prefix: &[u8]) -> bool {
    s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix)
}

fn read_special(s: &[u8]) -> Option<(f64, usize)> {
    if starts_with_ignoring_case(s, b"infinity") {
        return Some((f64::INFINITY, 8));
    }
    if starts_with_ignoring_case(s, b"inf") {
        return Some((f64::INFINITY, 3));
    }
    starts_with_ignoring_case(s, b"nan").then_some((f64::NAN, 3))
}

fn read_hexadecimal(s: &[u8]) -> Option<(f64, usize)> {
    if !starts_with_ignoring_case(s, b"0x") {
        return None;
    }
    let mut at = 2;
    let mut value = 0.0f64;
    let mut exponent = 0i32;
    let mut digits = 0;
    let mut in_fraction = false;
    while let Some(&c) = s.get(at) {
        if c == b'.' && !in_fraction {
            in_fraction = true;
        } else if let Some(digit) = char::from(c).to_digit(16) {
            value = value * 16.0 + f64::from(digit);
            digits += 1;
            exponent -= if in_fraction { 4 } else { 0 };
        } else {
            break;
        }
        at += 1;
    }
    if digits == 0 {
        // only the "0" is a number
        return None;
    }
    if matches!(s.get(at), Some(b'p' | b'P')) {
        let sign = sign_length(&s[at + 1..]);
        let count = count_digits(&s[at + 1 + sign..]);
        if count > 0 {
            let power = strtol(&s[at + 1..]).0.clamp(-100_000, 100_000);
            exponent = exponent.saturating_add(power as i32);
            at += 1 + sign + count;
        }
    }
    Some((value * 2f64.powi(exponent), at))
}

fn decimal_length(s: &[u8]) -> usize {
    let whole = count_digits(s);
    let mut end = whole;
    let mut fraction = 0;
    if s.get(whole) == Some(&b'.') {
        fraction = count_digits(&s[whole + 1..]);
        end = whole + 1 + fraction;
    }
    if whole + fraction == 0 {
        return 0;
    }
    if matches!(s.get(end), Some(b'e' | b'E')) {
        let sign = sign_length(&s[end + 1..]);
        let digits = count_digits(&s[end + 1 + sign..]);
        if digits > 0 {
            end += 1 + sign + digits;
        }
    }
    end
}

/// `atof`
pub fn atof(s: impl AsRef<[u8]>) -> f64 {
    strtod(s).0
}

/// `atoi`, which in glibc cuts a `long` down to an `int`
pub fn atoi(s: impl AsRef<[u8]>) -> i32 {
    strtol(s).0 as i32
}

/// `mapbool`: "false", "no", "true", "yes" in any case, or a number; anything else is false.
pub fn mapbool(p: impl AsRef<[u8]>) -> bool {
    let p = p.as_ref();
    if p.eq_ignore_ascii_case(b"true") || p.eq_ignore_ascii_case(b"yes") {
        return true;
    }
    p.first().is_some_and(u8::is_ascii_digit) && atoi(p) != 0
}

/// `scale_clamp`: scales a non-negative integer, clamped to `int`.
pub fn scale_clamp(original: i32, scale: f64) -> i32 {
    if scale < 0.0 {
        return 0;
    }
    if scale > 1.0 && f64::from(original) > f64::from(i32::MAX) / scale {
        return i32::MAX;
    }
    crate::model::c_int(f64::from(original) * scale)
}

/// `qsort` of glibc, a merge sort. It is stable, and an inconsistent `cmp` gives the same order as in C.
pub fn qsort<T: Clone>(list: &mut [T], cmp: &mut impl FnMut(&T, &T) -> i32) {
    if list.len() <= 1 {
        return;
    }
    let half = list.len() / 2;
    qsort(&mut list[..half], cmp);
    qsort(&mut list[half..], cmp);
    let left = list[..half].to_vec();
    let (mut from_left, mut from_right, mut to) = (0, half, 0);
    while from_left < left.len() && from_right < list.len() {
        if cmp(&left[from_left], &list[from_right]) <= 0 {
            list[to] = left[from_left].clone();
            from_left += 1;
        } else {
            list[to] = list[from_right].clone();
            from_right += 1;
        }
        to += 1;
    }
    let rest = &left[from_left..];
    list[to..to + rest.len()].clone_from_slice(rest);
}

/// Values of attributes: common/utils.c.
impl Gv {
    /// `late_int`
    pub fn late_int(
        &self,
        obj: impl Into<Obj>,
        attr: Option<Agsym>,
        default: i32,
        minimum: i32,
    ) -> i32 {
        let Some(p) = attr.and_then(|attr| self.agxget(obj, attr)) else {
            return default;
        };
        let (value, len) = strtol(p);
        if len == 0 || value > i64::from(i32::MAX) {
            return default;
        }
        if value < i64::from(minimum) {
            return minimum;
        }
        value as i32
    }

    /// `late_double`
    pub fn late_double(
        &self,
        obj: impl Into<Obj>,
        attr: Option<Agsym>,
        default: f64,
        minimum: f64,
    ) -> f64 {
        let Some(p) = attr.and_then(|attr| self.agxget(obj, attr)) else {
            return default;
        };
        let (value, len) = strtod(p);
        if len == 0 {
            return default;
        }
        if value < minimum {
            return minimum;
        }
        value
    }

    /// `late_string`: `None` stands for the default.
    pub fn late_string(
        &self,
        obj: impl Into<Obj>,
        attr: Option<Agsym>,
    ) -> Option<&crate::model::AgStr> {
        self.agxget(obj, attr?)
    }

    /// `late_nnstring`: `None` stands for the default, also when the value is empty.
    pub fn late_nnstring(
        &self,
        obj: impl Into<Obj>,
        attr: Option<Agsym>,
    ) -> Option<&crate::model::AgStr> {
        self.late_string(obj, attr)
            .filter(|value| !value.is_empty())
    }

    /// `late_bool`
    pub fn late_bool(&self, obj: impl Into<Obj>, attr: Option<Agsym>, default: bool) -> bool {
        let Some(attr) = attr else { return default };
        self.agxget(obj, attr).is_some_and(mapbool)
    }

    /// `mapbool(agget(obj, name))`
    pub fn bool_attr(&self, obj: impl Into<Obj>, name: &str) -> bool {
        self.agget(obj, name).is_some_and(mapbool)
    }

    /// `is_a_cluster`
    pub fn is_a_cluster(&self, g: GraphId) -> bool {
        let name = self.agnameof_graph(g).as_bytes();
        g == self.agroot(g)
            || name
                .get(..7)
                .is_some_and(|start| start.eq_ignore_ascii_case(b"cluster"))
            || self.bool_attr(g, "cluster")
    }
}

/// Union-find on nodes: common/utils.c.
impl Gv {
    /// `UF_find`
    pub fn uf_find(&mut self, mut n: NodeId) -> NodeId {
        while let Some(parent) = self[n].uf_parent.filter(|&parent| parent != n) {
            let grandparent = self[parent].uf_parent;
            if grandparent.is_some() {
                self[n].uf_parent = grandparent;
            }
            n = grandparent.unwrap_or(parent);
        }
        n
    }

    fn uf_make_set(&mut self, n: NodeId) -> NodeId {
        if self[n].uf_parent.is_some() {
            return self.uf_find(n);
        }
        self[n].uf_parent = Some(n);
        self[n].uf_size = 1;
        n
    }

    /// `UF_union`
    pub fn uf_union(&mut self, u: NodeId, v: NodeId) -> NodeId {
        if u == v {
            return u;
        }
        let u = self.uf_make_set(u);
        let v = self.uf_make_set(v);
        // if we have two copies of the same node, their union is just that node
        if u == v {
            return u;
        }
        let (keep, join) = if self[u].id > self[v].id {
            (v, u)
        } else {
            (u, v)
        };
        self[join].uf_parent = Some(keep);
        self[keep].uf_size = self[keep].uf_size.wrapping_add(self[join].uf_size);
        keep
    }

    /// `UF_singleton`
    pub fn uf_singleton(&mut self, u: NodeId) {
        self[u].uf_size = 1;
        self[u].uf_parent = None;
        self[u].ranktype = crate::model::NORMAL;
    }

    /// `UF_setname`
    pub fn uf_setname(&mut self, u: NodeId, v: NodeId) {
        self[u].uf_parent = Some(v);
        self[v].uf_size = self[v].uf_size.wrapping_add(self[u].uf_size);
    }
}
