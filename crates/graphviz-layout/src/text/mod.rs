/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/textspan.c, textspan_lut.c.
//!
//! The PostScript aliases of textspan.c are left out: they only pick font names for renderers.
pub(crate) mod entities;
mod lut;

pub use crate::model::{LINESPACING, TextFont};
use lut::{ALL_FONT_METRICS, FontFamilyMetrics};

pub const HTML_BF: u32 = 1 << 0;
pub const HTML_IF: u32 = 1 << 1;
pub const HTML_UL: u32 = 1 << 2;
pub const HTML_SUP: u32 = 1 << 3;
pub const HTML_SUB: u32 = 1 << 4;
pub const HTML_S: u32 = 1 << 5;
pub const HTML_OL: u32 = 1 << 6;

/// What a text layout engine says about one line of text in one font.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpanMetrics {
    pub width: f64,
    pub height: f64,
    /// Baseline below the top of the line.
    pub yoffset_layout: f64,
    pub yoffset_centerline: f64,
}

/// Measures text in points. The bytes are UTF-8 unless the graph's text was not.
pub trait TextMeasurer {
    fn measure(&self, font: &TextFont, text: &[u8]) -> SpanMetrics;
}

/// The built-in tables, what "dot" uses without a text layout plugin.
#[derive(Clone, Copy, Debug, Default)]
pub struct EstimatedText;

impl TextMeasurer for EstimatedText {
    fn measure(&self, font: &TextFont, text: &[u8]) -> SpanMetrics {
        estimate_textspan_size(font, text)
    }
}

impl EstimatedText {
    /// Whether the tables have this font. The font of no name is the default one, Times; others are measured as Times.
    pub fn is_known(name: &str) -> bool {
        name.is_empty() || find_metrics_for_font_family(name).is_some()
    }
}

fn estimate_textspan_size(font: &TextFont, text: &[u8]) -> SpanMetrics {
    let bold = font.flags & HTML_BF != 0;
    let italic = font.flags & HTML_IF != 0;
    let fontsize = font.size;
    let name = font.name.as_deref().unwrap_or_default();
    SpanMetrics {
        width: fontsize * estimate_text_width_1pt(name, text, bold, italic),
        height: fontsize * LINESPACING,
        yoffset_layout: fontsize,
        yoffset_centerline: 0.1 * fontsize,
    }
}

/// Compares two font names, ignoring case and everything but ASCII letters.
fn font_name_equal_permissive(a: &str, b: &str) -> bool {
    a.bytes()
        .filter(u8::is_ascii_alphabetic)
        .map(|c| c.to_ascii_lowercase())
        .eq(b
            .bytes()
            .filter(u8::is_ascii_alphabetic)
            .map(|c| c.to_ascii_lowercase()))
}

fn find_metrics_for_font_family(font_name: &str) -> Option<&'static FontFamilyMetrics> {
    ALL_FONT_METRICS.iter().find(|family| {
        family
            .font_name
            .iter()
            .any(|name| font_name_equal_permissive(font_name, name))
    })
}

fn get_metrics_for_font_family(font_name: &str) -> &'static FontFamilyMetrics {
    // the first one is Times
    find_metrics_for_font_family(font_name).unwrap_or(&ALL_FONT_METRICS[0])
}

fn get_metrics_for_font_variant(
    family_metrics: &'static FontFamilyMetrics,
    bold: bool,
    italic: bool,
) -> &'static [i16; 128] {
    match (bold, italic) {
        (true, true) => &family_metrics.widths_bold_italic,
        (true, false) => &family_metrics.widths_bold,
        (false, true) => &family_metrics.widths_italic,
        (false, false) => &family_metrics.widths_regular,
    }
}

/// Every byte outside ASCII counts as a space, so a character of two bytes is as wide as two spaces.
fn estimate_character_width_canonical(variant_metrics: &[i16; 128], character: u8) -> u32 {
    let character = if character >= 128 { b' ' } else { character };
    u32::try_from(variant_metrics[usize::from(character)]).unwrap_or(0)
}

/// Width of the text in a font of 1 pt.
pub fn estimate_text_width_1pt(font_name: &str, text: &[u8], bold: bool, italic: bool) -> f64 {
    let family_metrics = get_metrics_for_font_family(font_name);
    let variant_metrics = get_metrics_for_font_variant(family_metrics, bold, italic);
    let text_width_canonical = text.iter().fold(0u32, |width, &c| {
        width.wrapping_add(estimate_character_width_canonical(variant_metrics, c))
    });
    f64::from(text_width_canonical) / family_metrics.units_per_em
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_match_font_names_by_letters_only() {
        // given
        let names = ["Times-Roman", "times_NEW roman", "Tim8es"];
        // when
        let widths = names.map(|name| estimate_text_width_1pt(name, b"a", false, false));
        // then
        assert_eq!(widths, [909.0 / 2048.0; 3]);
    }

    #[test]
    fn should_measure_bytes_outside_ascii_as_spaces() {
        // given
        let text = "é".as_bytes();
        // when
        let width = estimate_text_width_1pt("Times", text, false, false);
        // then
        assert_eq!(width, 2.0 * 512.0 / 2048.0);
    }

    #[test]
    fn should_fall_back_to_times_for_an_unknown_font() {
        // given
        let text = b"Wide";
        // when
        let width = estimate_text_width_1pt("No Such Font", text, true, false);
        // then
        assert_eq!(width, estimate_text_width_1pt("Times", text, true, false));
    }
}
