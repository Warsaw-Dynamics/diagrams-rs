use crate::{Includes, RenderControl, RenderLimits, TextMeasurement};

/// Which half of PlantUML's `?light:dark` colours and of `@media` rules applies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorScheme {
    #[default]
    Light,
    Dark,
}

/// How to draw a source.
#[derive(Debug, Clone, Default)]
pub struct RenderOptions {
    pub limits: RenderLimits,
    pub control: RenderControl,
    pub text_measurement: TextMeasurement,
    pub includes: Includes,
    /// Passed to the include resolver as the file the source came from.
    pub source_name: Option<String>,
    /// Which diagram of a file that holds several, from 0, as the list function of the language numbers them.
    pub diagram: usize,
    /// The time PlantUML's `%date` and `%now` give, in seconds since the Unix epoch.
    /// Without it dates are empty: the system is never asked.
    pub now: Option<i64>,
    /// Only PlantUML has diagrams with two colour schemes.
    pub color_scheme: ColorScheme,
}

/// The control of one render: stops with that of the options, and at the time limit where there is a clock.
pub fn child_control(options: &RenderOptions) -> RenderControl {
    #[cfg(not(target_arch = "wasm32"))]
    let control = options.control.child_with_timeout(options.limits.timeout);
    #[cfg(target_arch = "wasm32")]
    let control = options.control.child();
    control
}
