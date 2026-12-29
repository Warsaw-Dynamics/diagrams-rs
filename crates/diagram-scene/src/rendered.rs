use crate::{MeasurementReport, Scene};

/// A diagram laid out but not serialised.
#[derive(Debug, Clone)]
pub struct RenderedScene {
    pub scene: Scene,
    /// The kind of diagram, for example `sequence`.
    pub family: String,
    pub diagnostics: Vec<String>,
    pub measurement: MeasurementReport,
    pub layout_work_units: usize,
}

/// A diagram as SVG.
#[derive(Debug, Clone)]
pub struct RenderedDiagram {
    pub svg: String,
    /// What drew it.
    pub backend: &'static str,
    /// The program and version it follows.
    pub upstream: &'static str,
    /// The kind of diagram, for example `sequence`.
    pub family: String,
    pub diagnostics: Vec<String>,
    pub measurement: MeasurementReport,
    pub layout_work_units: usize,
}
