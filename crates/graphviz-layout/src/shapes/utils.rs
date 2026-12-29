/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/utils.c: reading attributes, and curves cut in two.

use super::geom::{Pointf, pointf};
pub(crate) use crate::graph::{mapbool, strtod, strtol};

/// The value of an attribute. "html" is set for a value written as "<...>".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttrValue<'a> {
    pub text: &'a [u8],
    pub html: bool,
}

/// The attributes of one node, edge or graph.
pub trait Attrs {
    /// None when nobody declared the attribute for this kind of object; that differs from an empty value.
    fn attr(&self, name: &str) -> Option<AttrValue<'_>>;
}

/// "agget"
pub(crate) fn agget<'a>(obj: &'a dyn Attrs, name: &str) -> Option<&'a [u8]> {
    obj.attr(name).map(|value| cstr(value.text))
}

/// The text up to the first NUL, where a C string ends.
pub(crate) fn cstr(s: &[u8]) -> &[u8] {
    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    &s[..end]
}

pub(crate) fn lossy(s: &[u8]) -> String {
    String::from_utf8_lossy(s).into_owned()
}

/// sscanf(s, "%lf,%lf"): one number, or two with a comma right behind the first.
pub(crate) fn scan_doubles(s: &[u8]) -> (Option<f64>, Option<f64>) {
    let (first, length) = strtod(s);
    if length == 0 {
        return (None, None);
    }
    let Some((b',', rest)) = s[length..].split_first() else {
        return (Some(first), None);
    };
    match strtod(rest) {
        (_, 0) => (Some(first), None),
        (second, _) => (Some(first), Some(second)),
    }
}

pub(crate) fn late_int(obj: &dyn Attrs, name: &str, default_value: i32, minimum: i32) -> i32 {
    let (rv, length) = strtol(agget(obj, name).unwrap_or_default());
    if length == 0 || rv > i64::from(i32::MAX) {
        return default_value;
    }
    i32::try_from(rv).map_or(minimum, |rv| rv.max(minimum))
}

pub(crate) fn late_double(obj: &dyn Attrs, name: &str, default_value: f64, minimum: f64) -> f64 {
    let (rv, length) = strtod(agget(obj, name).unwrap_or_default());
    if length == 0 {
        return default_value;
    }
    if rv < minimum {
        return minimum;
    }
    rv
}

/// The value, or the default when it is not declared.
pub(crate) fn late_string(obj: &dyn Attrs, name: &str, default_value: &str) -> String {
    agget(obj, name).map_or_else(|| default_value.to_owned(), lossy)
}

/// The value, or the default when it is empty or not declared.
pub(crate) fn late_nnstring(obj: &dyn Attrs, name: &str, default_value: &str) -> String {
    match agget(obj, name) {
        Some(value) if !value.is_empty() => lossy(value),
        _ => default_value.to_owned(),
    }
}

pub(crate) fn late_mapbool(obj: &dyn Attrs, name: &str) -> bool {
    agget(obj, name).is_some_and(mapbool)
}

/// The curve at "t", and its parts before and after that point.
pub(crate) fn bezier(v: &[Pointf; 4], t: f64) -> (Pointf, [Pointf; 4], [Pointf; 4]) {
    const DEGREE: usize = 3;
    let mut vtemp = [[Pointf::default(); DEGREE + 1]; DEGREE + 1];
    vtemp[0] = *v;
    for i in 1..=DEGREE {
        for j in 0..=DEGREE - i {
            let (a, b) = (vtemp[i - 1][j], vtemp[i - 1][j + 1]);
            vtemp[i][j] = pointf((1.0 - t) * a.x + t * b.x, (1.0 - t) * a.y + t * b.y);
        }
    }
    let left = [vtemp[0][0], vtemp[1][0], vtemp[2][0], vtemp[3][0]];
    let right = [vtemp[3][0], vtemp[2][1], vtemp[1][2], vtemp[0][3]];
    (vtemp[DEGREE][0], left, right)
}

/// "bezier_clip" of common/splines.c: keeps the part of the curve outside the shape that "inside" describes.
/// "left_inside" says which end of the curve lies inside.
pub(crate) fn bezier_clip(
    inside: &mut dyn FnMut(Pointf) -> bool,
    sp: &mut [Pointf; 4],
    left_inside: bool,
) {
    let mut best = None;
    let mut seg;
    let mut low = 0.0;
    let mut high = 1.0;
    let mut pt = if left_inside { sp[0] } else { sp[3] };
    loop {
        let opt = pt;
        let t = (high + low) / 2.0;
        let (at, left, right) = bezier(sp, t);
        pt = at;
        seg = if left_inside { right } else { left };
        let is_inside = inside(pt);
        if is_inside {
            best = Some(seg);
        }
        if is_inside == left_inside {
            low = t;
        } else {
            high = t;
        }
        let far = (opt.x - pt.x).abs() > 0.5 || (opt.y - pt.y).abs() > 0.5;
        if !far {
            break;
        }
    }
    *sp = best.unwrap_or(seg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_numbers_as_c_does() {
        // given
        let texts: [&[u8]; 8] = [
            b" 1.5in",
            b".5",
            b"5.",
            b"1e",
            b"-0x1.8p1",
            b"abc",
            b"1e400",
            b"+2e-1,",
        ];
        // when
        let numbers = texts.map(strtod);
        // then
        let expected = [
            (1.5, 4),
            (0.5, 2),
            (5.0, 2),
            (1.0, 1),
            (-3.0, 8),
            (0.0, 0),
            (f64::INFINITY, 5),
            (0.2, 5),
        ];
        assert_eq!(numbers, expected);
    }

    #[test]
    fn should_clamp_integers_like_strtol() {
        // given
        let texts: [&[u8]; 4] = [
            b"99999999999999999999",
            b"-99999999999999999999",
            b" 12x",
            b"-",
        ];
        // when
        let numbers = texts.map(strtol);
        // then
        assert_eq!(numbers, [(i64::MAX, 20), (i64::MIN, 21), (12, 3), (0, 0)]);
    }

    #[test]
    fn should_scan_a_second_number_only_right_behind_a_comma() {
        // given
        let texts: [&[u8]; 4] = [b"1,2", b"1, 2", b"1 ,2", b"x"];
        // when
        let numbers = texts.map(scan_doubles);
        // then
        let expected = [
            (Some(1.0), Some(2.0)),
            (Some(1.0), Some(2.0)),
            (Some(1.0), None),
            (None, None),
        ];
        assert_eq!(numbers, expected);
    }

    #[test]
    fn should_keep_the_curve_outside_the_shape() {
        // given
        let line = [
            pointf(0.0, 0.0),
            pointf(0.0, 0.0),
            pointf(100.0, 0.0),
            pointf(100.0, 0.0),
        ];
        // when
        let mut sp = line;
        bezier_clip(&mut |p| p.x < 30.0, &mut sp, true);
        // then
        assert!(sp[0].x < 30.0 && sp[0].x > 29.0, "starts at {}", sp[0].x);
        assert_eq!(sp[3], line[3]);
    }
}
