/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/labels.c.
pub(crate) mod charset;
pub(crate) mod usershape;

use std::borrow::Cow;
use std::cell::RefCell;
use std::fmt;
use std::sync::Arc;

use crate::graph::Budget;
use crate::html::{HtmlStatus, emit_html_label, make_html_label};
use crate::model::{AgStr, LabelBody, TextLabel, TextSpan};
use crate::shapes::draw::{DrawText, Drawing};
use crate::shapes::geom::{Pointf, max_macro, pointf, to_int};
use crate::shapes::utils::{cstr, lossy};
use crate::text::{LINESPACING, SpanMetrics, TextFont, TextMeasurer};
pub use charset::{Charset, find_charset};
use charset::{html_entity_utf8, latin1_to_utf8};

/// The size of an image file, "usershape_t".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageInfo {
    pub w: f64,
    pub h: f64,
    /// 0 when "w" and "h" are pixels of the output; 72 for PostScript.
    pub dpi: i32,
}

/// Finds the images that "image", "shapefile" and <IMG> name.
pub trait ImageSizes {
    fn image_info(&self, name: &str) -> Option<ImageInfo>;
}

/// No image can be read.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoImages;

impl ImageSizes for NoImages {
    fn image_info(&self, _name: &str) -> Option<ImageInfo> {
        None
    }
}

/// What labels need to know about their graph.
#[derive(Clone, Copy)]
pub struct LabelEnv<'a> {
    pub measurer: &'a dyn TextMeasurer,
    pub images: &'a dyn ImageSizes,
    pub charset: Charset,
    /// "GD_drawing(g)->dpi": the graph attribute "dpi" or "resolution", or 0.
    pub dpi: f64,
    /// Receives what is wrong with labels.
    pub messages: Option<&'a RefCell<Vec<String>>>,
    pub(crate) budget: Option<&'a Budget>,
}

impl LabelEnv<'_> {
    pub(crate) fn spend(&self, bytes: usize) {
        if let Some(budget) = self.budget {
            budget.spend(bytes);
        }
    }

    pub(crate) fn report(&self, message: String) {
        if let Some(messages) = self.messages {
            messages.borrow_mut().push(message);
        }
    }

    /// Size of the image in whole points.
    pub(crate) fn usershape_size(&self, name: &str) -> Option<(i32, i32)> {
        const DEFAULT_DPI: f64 = 96.0;
        if name.is_empty() {
            return None;
        }
        let image = self.images.image_info(name)?;
        let dpi = match image.dpi {
            0 if self.dpi >= 1.0 => self.dpi,
            0 => DEFAULT_DPI,
            dpi => f64::from(dpi),
        };
        let points = |length: f64| to_int(length * 72.0 / dpi);
        Some((points(image.w), points(image.h)))
    }
}

/// The graph, node or edge a label belongs to: the texts of its escape sequences.
#[derive(Clone, Copy, Debug)]
pub enum LabelObject<'a> {
    Graph {
        name: &'a [u8],
        /// The text of the label the graph has already, for "\L".
        label: Option<&'a [u8]>,
    },
    Node {
        /// Name of the root graph.
        graph: &'a [u8],
        name: &'a [u8],
        label: Option<&'a [u8]>,
    },
    Edge {
        /// Name of the root graph.
        graph: &'a [u8],
        tail: &'a [u8],
        head: &'a [u8],
        /// Names of the ports; None as long as the ports are not set, as when the edge's own labels are made.
        tail_port: Option<&'a [u8]>,
        head_port: Option<&'a [u8]>,
        directed: bool,
        label: Option<&'a [u8]>,
    },
}

impl<'a> LabelObject<'a> {
    /// The names as they are in the graph; labels are encoded already.
    fn names(&self) -> [&'a [u8]; 3] {
        match *self {
            Self::Graph { name, .. } => [name, b"", b""],
            Self::Node { graph, name, .. } => [graph, name, b""],
            Self::Edge {
                graph, tail, head, ..
            } => [graph, tail, head],
        }
    }

    fn with_names<'b>(&self, [first, second, third]: [&'b [u8]; 3]) -> LabelObject<'b>
    where
        'a: 'b,
    {
        match *self {
            Self::Graph { label, .. } => LabelObject::Graph { name: first, label },
            Self::Node { label, .. } => LabelObject::Node {
                graph: first,
                name: second,
                label,
            },
            Self::Edge {
                tail_port,
                head_port,
                directed,
                label,
                ..
            } => LabelObject::Edge {
                graph: first,
                tail: second,
                head: third,
                tail_port,
                head_port,
                directed,
                label,
            },
        }
    }
}

impl fmt::Display for LabelObject<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let text = |name| String::from_utf8_lossy(name);
        match *self {
            Self::Graph { name, .. } => write!(f, "graph \"{}\"", text(name)),
            Self::Node { name, .. } => write!(f, "node \"{}\"", text(name)),
            Self::Edge { tail, head, .. } => {
                write!(f, "edge \"{}\" to \"{}\"", text(tail), text(head))
            }
        }
    }
}

/// Font of a label.
#[derive(Clone, Debug, PartialEq)]
pub struct FontInfo {
    pub fontsize: f64,
    pub fontname: String,
    pub fontcolor: String,
    /// Colour of the borders of an HTML-like table: "pencolor" or "color" of the object.
    pub pencolor: Option<String>,
}

/// How "make_label" reads its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelKind {
    Plain,
    Html,
    /// The label of a record, which only keeps the text.
    Record,
}

fn storeline(
    env: &LabelEnv,
    lp: &mut TextLabel,
    spans: &mut Vec<TextSpan>,
    line: &mut Vec<u8>,
    terminator: u8,
) {
    let line = std::mem::take(line);
    let text = cstr(&line);
    env.spend(size_of::<TextSpan>() + size_of::<TextFont>() + text.len());
    let mut span = TextSpan {
        str: lossy(text),
        just: terminator,
        ..TextSpan::default()
    };
    if text.is_empty() {
        span.size.y = f64::from(to_int(lp.fontsize * LINESPACING));
    } else {
        let font = TextFont {
            name: Some(lp.fontname.clone()),
            size: lp.fontsize,
            ..TextFont::default()
        };
        set_metrics(&mut span, env.measurer.measure(&font, text));
        span.font = Arc::new(font);
    }
    lp.dimen.x = max_macro(lp.dimen.x, span.size.x);
    lp.dimen.y += span.size.y;
    spans.push(span);
}

pub(crate) fn set_metrics(span: &mut TextSpan, metrics: SpanMetrics) {
    span.size = pointf(metrics.width, metrics.height);
    span.yoffset_layout = metrics.yoffset_layout;
    span.yoffset_centerline = metrics.yoffset_centerline;
}

/// Splits the text into lines and measures them.
fn make_simple_label(env: &LabelEnv, lp: &mut TextLabel, text: &[u8]) {
    let mut line = Vec::new();
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(&c) = text.get(at) {
        at += 1;
        let next = text.get(at).copied();
        if env.charset == Charset::Big5 && (0xA1..=0xFE).contains(&c) {
            // a character of two bytes; the text may end between them
            line.push(c);
            line.push(next.unwrap_or(0));
            at += 1;
        } else if c == b'\\' {
            match next {
                Some(terminator @ (b'n' | b'l' | b'r')) => {
                    storeline(env, lp, &mut spans, &mut line, terminator);
                }
                // the original also stores the end of the string, which makes a line of its own
                _ => line.push(next.unwrap_or(0)),
            }
            at += 1;
        } else if c == b'\n' {
            storeline(env, lp, &mut spans, &mut line, b'n');
        } else {
            line.push(c);
        }
    }
    if !line.is_empty() {
        storeline(env, lp, &mut spans, &mut line, b'n');
    }
    lp.space = lp.dimen;
    lp.text = lossy(text);
    lp.u = LabelBody::Text(spans);
}

/// Compiles the text of a label and measures it.
pub fn make_label(
    env: &LabelEnv,
    obj: &LabelObject,
    str: &[u8],
    kind: LabelKind,
    font: &FontInfo,
) -> TextLabel {
    let str = &*encode(env, cstr(str));
    let [first, second, third] = obj.names().map(|name| encode(env, name));
    let obj = &obj.with_names([&*first, &*second, &*third]);
    let mut rv = TextLabel {
        text: lossy(str),
        fontname: AgStr::text(&font.fontname),
        fontcolor: AgStr::text(&font.fontcolor),
        fontsize: font.fontsize,
        dimen: Pointf::default(),
        space: Pointf::default(),
        pos: Pointf::default(),
        u: LabelBody::Text(Vec::new()),
        html: kind == LabelKind::Html && !str.is_empty(),
        valign: 0,
        set: false,
    };
    match kind {
        LabelKind::Record => {}
        LabelKind::Html if !str.is_empty() => {
            let status = make_html_label(env, obj, &mut rv, str, font.pencolor.as_deref());
            if status == HtmlStatus::Faulty {
                env.report(format!("errors in the HTML-like label of {obj}"));
            }
        }
        LabelKind::Plain | LabelKind::Html => {
            let text = subst_obj(str, obj, Backslash::Keep, env.budget);
            let text = match env.charset {
                Charset::Latin1 => latin1_to_utf8(&text),
                Charset::Utf8 | Charset::Big5 => html_entity_utf8(&text),
            };
            make_simple_label(env, &mut rv, &text);
        }
    }
    rv
}

/// The bytes that the original would have read from the file.
pub(crate) fn encode<'a>(env: &LabelEnv, str: &'a [u8]) -> Cow<'a, [u8]> {
    if env.charset == Charset::Latin1 {
        Cow::Owned(encode_latin1(str))
    } else {
        Cow::Borrowed(str)
    }
}

/// With "charset=latin1" every character of a text in the graph stands for one byte of the file, also when these bytes
/// happen to be valid UTF-8. Whoever reads the file has to decode it so.
fn encode_latin1(str: &[u8]) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(str) else {
        return str.to_vec();
    };
    let bytes: Result<Vec<u8>, _> = text.chars().map(u8::try_from).collect();
    bytes.unwrap_or_else(|_| str.to_vec())
}

/// Draws the label around "pos".
pub(crate) fn emit_label(job: &mut Drawing, lp: &TextLabel, pos: Pointf, imagescale: Option<&str>) {
    let spans = match &lp.u {
        LabelBody::Html(html) => {
            emit_html_label(job, html, lp, pos, imagescale);
            return;
        }
        LabelBody::Text(spans) => spans,
    };
    if spans.is_empty() {
        return;
    }
    job.set_pencolor(&lp.fontcolor);
    let mut y = match lp.valign {
        b't' => pos.y + lp.space.y / 2.0 - lp.fontsize,
        b'b' => pos.y - lp.space.y / 2.0 + lp.dimen.y - lp.fontsize,
        _ => pos.y + lp.dimen.y / 2.0 - lp.fontsize,
    };
    for span in spans {
        let x = match span.just {
            b'l' => pos.x - lp.space.x / 2.0,
            b'r' => pos.x + lp.space.x / 2.0,
            _ => pos.x,
        };
        job.textspan(DrawText {
            p: pointf(x, y),
            just: span.just,
            text: span.str.clone(),
            font: Arc::clone(&span.font),
            width: span.size.x,
            yoffset_centerline: span.yoffset_centerline,
        });
        y -= span.size.y;
    }
}

/// What becomes of "\\".
#[derive(Clone, Copy, PartialEq, Eq)]
enum Backslash {
    Keep,
    Collapse,
}

/// "strdup_and_subst_obj0": replaces "\N", "\G" and so on by the names of the object.
/// The text ends early when there is no room left, which the next [`Gv::poll`] reports.
fn subst_obj(
    str: &[u8],
    obj: &LabelObject,
    backslash: Backslash,
    budget: Option<&Budget>,
) -> Vec<u8> {
    /// How often a text is copied until it is drawn.
    const COPIES: usize = 4;
    let spend = |bytes: usize| {
        budget
            .inspect(|budget| budget.spend(bytes * COPIES))
            .is_some_and(Budget::is_empty)
    };
    spend(str.len());
    let mut buf = Vec::with_capacity(str.len());
    let mut at = 0;
    while let Some(&c) = str.get(at) {
        at += 1;
        let Some(&escaped) = str.get(at).filter(|_| c == b'\\') else {
            buf.push(c);
            continue;
        };
        at += 1;
        let before = buf.len();
        match escaped {
            b'E' => append_edge_name(obj, &mut buf),
            b'\\' if backslash == Backslash::Collapse => buf.push(b'\\'),
            _ => match find_substitute(obj, escaped) {
                Some(name) => buf.extend_from_slice(cstr(name)),
                None => buf.extend_from_slice(&[b'\\', escaped]),
            },
        }
        if spend(buf.len() - before) {
            break;
        }
    }
    buf
}

/// The text for "\G", "\N", "\T", "\H" or "\L"; None when it stays as it is.
fn find_substitute<'a>(obj: &LabelObject<'a>, escaped: u8) -> Option<&'a [u8]> {
    match (escaped, *obj) {
        (b'G', LabelObject::Graph { name, .. }) => Some(name),
        (b'G', LabelObject::Node { graph, .. } | LabelObject::Edge { graph, .. }) => Some(graph),
        (b'N', LabelObject::Node { name, .. }) => Some(name),
        (b'T', LabelObject::Edge { tail, .. }) => Some(tail),
        (b'H', LabelObject::Edge { head, .. }) => Some(head),
        (
            b'L',
            LabelObject::Graph { label, .. }
            | LabelObject::Node { label, .. }
            | LabelObject::Edge { label, .. },
        ) => label,
        _ => None,
    }
}

fn append_edge_name(obj: &LabelObject, buf: &mut Vec<u8>) {
    let LabelObject::Edge {
        tail,
        head,
        tail_port,
        head_port,
        directed,
        ..
    } = *obj
    else {
        return;
    };
    let mut append_end = |name: &[u8], port: Option<&[u8]>, separator: &[u8]| {
        buf.extend_from_slice(cstr(name));
        if let Some(port) = port.map(cstr).filter(|port| !port.is_empty()) {
            buf.push(b':');
            buf.extend_from_slice(port);
        }
        buf.extend_from_slice(separator);
    };
    append_end(tail, tail_port, if directed { b"->" } else { b"--" });
    append_end(head, head_port, b"");
}

/// Replaces the names of the object, and "\\" by "\".
pub(crate) fn strdup_and_subst_obj(
    str: &[u8],
    obj: &LabelObject,
    budget: Option<&Budget>,
) -> Vec<u8> {
    subst_obj(cstr(str), obj, Backslash::Collapse, budget)
}

/// "preprocessTooltip": the text with its entities replaced, and with line ends in place of "\n", "\l" and "\r".
pub(crate) fn tooltip_text(charset: Charset, s: &[u8]) -> Vec<u8> {
    let news = match charset {
        Charset::Latin1 => latin1_to_utf8(s),
        Charset::Utf8 | Charset::Big5 => html_entity_utf8(s),
    };
    let mut out = Vec::with_capacity(news.len());
    let mut bytes = news.into_iter();
    while let Some(c) = bytes.next() {
        let c = if c == b'\\' {
            bytes.next().map(unescape)
        } else {
            Some(c)
        };
        out.extend(c);
    }
    out
}

fn unescape(c: u8) -> u8 {
    match c {
        b'n' | b'l' => b'\n',
        b'r' => b'\r',
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::EstimatedText;

    const ENV: LabelEnv = LabelEnv {
        measurer: &EstimatedText,
        images: &NoImages,
        charset: Charset::Utf8,
        dpi: 0.0,
        messages: None,
        budget: None,
    };

    fn times() -> FontInfo {
        FontInfo {
            fontsize: 14.0,
            fontname: "Times-Roman".to_owned(),
            fontcolor: "black".to_owned(),
            pencolor: None,
        }
    }

    fn node() -> LabelObject<'static> {
        LabelObject::Node {
            graph: b"G",
            name: b"n1",
            label: None,
        }
    }

    fn lines(label: &TextLabel) -> Vec<(String, char)> {
        let LabelBody::Text(spans) = &label.u else {
            panic!("not a text label");
        };
        spans
            .iter()
            .map(|span| (span.str.clone(), char::from(span.just)))
            .collect()
    }

    #[test]
    fn should_split_a_label_into_justified_lines() {
        // given
        let text = br"\N in \G\lright\r\\ \x";
        // when
        let label = make_label(&ENV, &node(), text, LabelKind::Plain, &times());
        // then
        let expected = [("n1 in G", 'l'), ("right", 'r'), (r"\ x", 'n')];
        assert_eq!(lines(&label), expected.map(|(s, c)| (s.to_owned(), c)));
        assert!((label.dimen.y - 3.0 * 14.0 * 1.2).abs() < 1e-9);
        assert_eq!(label.space, label.dimen);
    }

    #[test]
    fn should_encode_names_and_text_of_a_latin1_graph_alike() {
        // given
        let env = LabelEnv {
            charset: Charset::Latin1,
            ..ENV
        };
        let object = LabelObject::Node {
            graph: "é".as_bytes(),
            name: "ü".as_bytes(),
            label: None,
        };
        // when
        let label = make_label(
            &env,
            &object,
            "ä\\N\\G".as_bytes(),
            LabelKind::Plain,
            &times(),
        );
        // then
        assert_eq!(lines(&label), [("äüé".to_owned(), 'n')]);
    }

    #[test]
    fn should_give_empty_lines_a_whole_height() {
        // given
        let text = b"\\n\\n";
        // when
        let label = make_label(&ENV, &node(), text, LabelKind::Plain, &times());
        // then
        assert_eq!(label.dimen, pointf(0.0, 32.0));
    }

    #[test]
    fn should_name_the_ends_of_an_edge() {
        // given
        let edge = LabelObject::Edge {
            graph: b"G",
            tail: b"a",
            head: b"b",
            tail_port: Some(b"p"),
            head_port: None,
            directed: true,
            label: Some(b"text"),
        };
        // when
        let text = strdup_and_subst_obj(br"\E \T \H \L \N \\n", &edge, None);
        // then
        assert_eq!(text, br"a:p->b a b text \N \n");
    }
}
