mod builtin;
mod letters;
mod noto;
mod widths;

use crate::scene::{Font, TextMetrics};
use std::{fmt, sync::Arc};

/// Measures text with the fonts the host will paint it with.
pub trait TextMeasurer: Send + Sync {
    /// The size of one line of `text`, without wrapping; `None` leaves it to the built-in metrics.
    fn measure(&self, font: &Font, text: &str) -> Option<TextMetrics>;

    /// Whether the host has the family itself, not only one that stands for it.
    fn has_family(&self, _family: &str) -> bool {
        false
    }
}

/// Who measures text.
#[derive(Clone, Default)]
pub enum TextMeasurement {
    /// Built-in metrics of common fonts: the same result on every machine.
    #[default]
    BuiltIn,
    Host(Arc<dyn TextMeasurer>),
}

impl fmt::Debug for TextMeasurement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BuiltIn => "BuiltIn",
            Self::Host(_) => "Host",
        })
    }
}

/// How many measurements each source answered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeasurementReport {
    pub host: u64,
    /// The host declined or gave an unusable size, so the built-in metrics were used.
    pub fallback: u64,
    /// The built-in metrics were asked for.
    pub built_in: u64,
}

/// Measures through the host where it can and counts the outcomes.
pub struct Measurer {
    source: TextMeasurement,
    report: MeasurementReport,
}

impl Measurer {
    pub fn new(source: TextMeasurement) -> Self {
        Self {
            source,
            report: MeasurementReport::default(),
        }
    }

    pub fn measure(&mut self, font: &Font, text: &str) -> TextMetrics {
        let TextMeasurement::Host(host) = &self.source else {
            self.report.built_in += 1;
            return builtin::measure(font, text);
        };
        if let Some(metrics) = host.measure(font, text).filter(is_usable) {
            self.report.host += 1;
            return metrics;
        }
        self.report.fallback += 1;
        builtin::measure(font, text)
    }

    /// Built-in metrics whatever the source.
    pub fn measure_built_in(&mut self, font: &Font, text: &str) -> TextMetrics {
        self.report.built_in += 1;
        builtin::measure(font, text)
    }

    /// Whether the host paints with this very family.
    pub fn has_family(&self, family: &str) -> bool {
        match &self.source {
            TextMeasurement::Host(host) => host.has_family(family),
            TextMeasurement::BuiltIn => false,
        }
    }

    pub fn report(&self) -> MeasurementReport {
        self.report
    }
}

fn is_usable(metrics: &TextMetrics) -> bool {
    const LONGEST: f64 = 1_000_000.;
    [metrics.advance, metrics.ascent, metrics.descent]
        .iter()
        .all(|length| (0. ..=LONGEST).contains(length))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(f64);
    impl TextMeasurer for Fixed {
        fn measure(&self, _: &Font, _: &str) -> Option<TextMetrics> {
            Some(TextMetrics {
                advance: self.0,
                ascent: 10.,
                descent: 3.,
            })
        }
    }

    #[test]
    fn should_replace_unusable_host_sizes_with_built_in_ones() {
        // given
        let font = Font {
            families: ["serif".to_owned()].into(),
            size: 14.,
            weight: 400,
            italic: false,
        };
        for unusable in [f64::NAN, f64::INFINITY, -1., 1e9] {
            let mut measurer = Measurer::new(TextMeasurement::Host(Arc::new(Fixed(unusable))));
            // when
            let metrics = measurer.measure(&font, "text");
            // then
            assert_eq!(metrics, builtin::measure(&font, "text"));
            assert_eq!(measurer.report().fallback, 1);
        }
    }
}
