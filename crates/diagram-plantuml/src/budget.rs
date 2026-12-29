use super::style::color::ColorScheme;
use crate::{
    IncludeRequest, IncludedSource, Includes, RenderControl, RenderError, RenderLimits,
    RenderOptions, TextMeasurement,
};

pub(super) struct Budget {
    pub limits: RenderLimits,
    pub control: RenderControl,
    pub text_measurement: TextMeasurement,
    includes: Includes,
    source_name: Option<String>,
    diagram: usize,
    now: Option<i64>,
    color_scheme: ColorScheme,
    pub work: usize,
    items: usize,
    text_bytes: usize,
    pixels: usize,
    /// How many diagrams this one is inside of.
    depth: usize,
    /// The graphs of the layouts, when a host wants to see them.
    graphs: Option<Vec<String>>,
}

/// Diagrams inside labels inside diagrams; each level takes a good part of the stack.
const DEEPEST_DIAGRAM: usize = 3;
/// Of all pictures inside a diagram together: a few bytes of source can hold millions, and the
/// painter keeps four bytes for each.
const MOST_PIXELS: usize = 32 << 20;

impl Budget {
    pub fn new(options: &RenderOptions) -> Self {
        Self {
            limits: options.limits.clone(),
            control: diagram_scene::internal::child_control(options),
            text_measurement: options.text_measurement.clone(),
            includes: options.includes.clone(),
            source_name: options.source_name.clone(),
            diagram: options.diagram,
            now: options.now,
            color_scheme: options.color_scheme,
            work: 0,
            items: 0,
            text_bytes: 0,
            pixels: 0,
            depth: 0,
            graphs: None,
        }
    }

    /// A budget that keeps the graphs of all layouts.
    pub fn recording(options: &RenderOptions) -> Self {
        Self {
            graphs: Some(Vec::new()),
            ..Self::new(options)
        }
    }

    pub fn records_graphs(&self) -> bool {
        self.graphs.is_some()
    }

    pub fn record_graph(&mut self, graph: String) {
        self.graphs.get_or_insert_default().push(graph);
    }

    pub fn into_graphs(self) -> Vec<String> {
        self.graphs.unwrap_or_default()
    }

    /// The budget of a diagram inside this one, with the work that is left. It includes no files:
    /// the diagram around it has been preprocessed already.
    pub fn embedded(&self) -> Result<Self, RenderError> {
        if self.depth == DEEPEST_DIAGRAM {
            let message = format!("diagrams in labels more than {DEEPEST_DIAGRAM} deep");
            return Err(RenderError::UnsupportedFeature(message));
        }
        Ok(Self {
            limits: RenderLimits {
                layout_work: self.limits.layout_work.saturating_sub(self.work),
                model_items: self.limits.model_items.saturating_sub(self.items),
                ..self.limits.clone()
            },
            control: self.control.clone(),
            text_measurement: self.text_measurement.clone(),
            includes: Includes::default(),
            source_name: None,
            diagram: 0,
            work: 0,
            items: 0,
            text_bytes: self.text_bytes,
            depth: self.depth + 1,
            graphs: self.graphs.as_ref().map(|_| Vec::new()),
            ..*self
        })
    }

    /// Takes over what a diagram inside this one has used.
    pub fn absorb(&mut self, inner: &Self) -> Result<(), RenderError> {
        self.items += inner.items;
        self.text_bytes = self.text_bytes.max(inner.text_bytes);
        self.pixels = self.pixels.max(inner.pixels);
        if let (Some(graphs), Some(inner)) = (&mut self.graphs, &inner.graphs) {
            graphs.extend(inner.iter().cloned());
        }
        self.charge(inner.work)
    }

    pub fn source_name(&self) -> Option<&str> {
        self.source_name.as_deref()
    }

    /// Which diagram of the source to draw.
    pub fn diagram(&self) -> usize {
        self.diagram
    }

    /// Seconds since the Unix epoch, when the host wants dates to work.
    pub fn now(&self) -> Option<i64> {
        self.now
    }

    pub fn color_scheme(&self) -> ColorScheme {
        self.color_scheme
    }

    pub fn checkpoint(&self) -> Result<(), RenderError> {
        self.control
            .checkpoint()
            .map_err(|e| RenderError::Cancelled(e.to_string()))
    }

    /// Asks the host for the file `path` that `from` includes; `from` is `None` for the main source.
    pub fn include(&self, path: &str, from: Option<&str>) -> Result<IncludedSource, RenderError> {
        self.checkpoint()?;
        let from = from.or(self.source_name());
        let source = self
            .includes
            .resolve(&IncludeRequest { path, from })
            .map_err(RenderError::ExternalResource)?;
        self.checkpoint()?;
        // Library files are larger than most diagrams, and only a part of them is used.
        let limit = self.limits.source_bytes.saturating_mul(4);
        if source.text.len() > limit {
            return Err(RenderError::SourceLimit {
                actual: source.text.len(),
                limit,
            });
        }
        Ok(source)
    }

    pub fn charge(&mut self, units: usize) -> Result<(), RenderError> {
        self.checkpoint()?;
        let next = self
            .work
            .checked_add(units)
            .ok_or_else(|| exceeded("work arithmetic", usize::MAX, self.limits.layout_work))?;
        bound("work units", next, self.limits.layout_work)?;
        self.work = next;
        Ok(())
    }

    pub fn item(&mut self) -> Result<(), RenderError> {
        bound("model items", self.items + 1, self.limits.model_items)?;
        self.items += 1;
        self.charge(1)
    }

    /// Whether there is room for `pixels` more of decoded pictures, which it then takes.
    pub fn take_pixels(&mut self, pixels: usize) -> bool {
        self.pixels = self.pixels.saturating_add(pixels);
        self.pixels <= MOST_PIXELS
    }

    pub fn depth(&self, depth: usize) -> Result<(), RenderError> {
        bound("nesting depth", depth, self.limits.nesting_depth)
    }

    pub fn text(&mut self, bytes: usize) -> Result<(), RenderError> {
        let limit = self
            .limits
            .source_bytes
            .saturating_mul(8)
            .min(self.limits.svg_bytes);
        let next = self.text_bytes.saturating_add(bytes);
        bound("expanded model text bytes", next, limit)?;
        self.text_bytes = next;
        self.charge(bytes)
    }
}

pub(super) fn bound(resource: &str, actual: usize, limit: usize) -> Result<(), RenderError> {
    if actual > limit {
        return Err(exceeded(resource, actual, limit));
    }
    Ok(())
}

fn exceeded(resource: &str, actual: usize, limit: usize) -> RenderError {
    RenderError::Backend(format!(
        "PlantUML {resource} value {actual} exceeds limit {limit}"
    ))
}

pub(super) fn invalid(line: usize, message: impl std::fmt::Display) -> RenderError {
    RenderError::InvalidSource(format!("PlantUML at line {line}, column 1: {message}"))
}

pub(super) fn unsupported(line: usize, feature: &str) -> RenderError {
    RenderError::UnsupportedFeature(format!("PlantUML at line {line}, column 1: {feature:?}"))
}
