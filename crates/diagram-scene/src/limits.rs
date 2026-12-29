use crate::RenderError;
use std::time::Duration;

/// What one render may use. Values beyond fixed maxima are refused.
#[derive(Debug, Clone)]
pub struct RenderLimits {
    pub source_bytes: usize,
    pub svg_bytes: usize,
    pub model_items: usize,
    pub nesting_depth: usize,
    pub layout_work: usize,
    pub timeout: Duration,
}

impl Default for RenderLimits {
    fn default() -> Self {
        Self {
            source_bytes: 256 * 1024,
            svg_bytes: 16 * 1024 * 1024,
            model_items: 10_000,
            nesting_depth: 64,
            layout_work: 5_000_000,
            timeout: Duration::from_secs(10),
        }
    }
}

/// Refuses a source that is too long and limits out of bounds.
pub fn validate_source(source: &str, limits: &RenderLimits) -> Result<(), RenderError> {
    if source.len() > limits.source_bytes {
        return Err(RenderError::SourceLimit {
            actual: source.len(),
            limit: limits.source_bytes,
        });
    }
    validate_limits(limits)
}

fn validate_limits(limits: &RenderLimits) -> Result<(), RenderError> {
    if limits.timeout.is_zero() || limits.timeout.as_secs_f64() > 120.0 {
        return Err(RenderError::InvalidOptions(format!(
            "timeout {:?} must be greater than zero and at most 120 seconds",
            limits.timeout
        )));
    }
    [
        ("source_bytes", limits.source_bytes, 16 * 1024 * 1024),
        ("svg_bytes", limits.svg_bytes, 64 * 1024 * 1024),
        ("model_items", limits.model_items, 100_000),
        ("nesting_depth", limits.nesting_depth, 128),
        ("layout_work", limits.layout_work, 100_000_000),
    ]
    .into_iter()
    .try_for_each(|(name, value, maximum)| {
        if (1..=maximum).contains(&value) {
            return Ok(());
        }
        Err(RenderError::InvalidOptions(format!(
            "limit {name} value {value} must be in 1..={maximum}"
        )))
    })
}
