//! What the diagram crates share: a finished picture as a list of shapes ([`Scene`]), its SVG, text sizes, limits,
//! cancellation and errors. It knows no diagram language.
//!
//! A program that draws diagrams depends on `diagram-dot` or `diagram-plantuml`, which pass these types on.
//!
//! ```
//! use diagram_scene::scene::{Color, Element, Point, Rect, RectShape, Scene, Shape, Style};
//!
//! let bounds = Rect::new(Point::new(0., 0.), 40., 20.);
//! let shape = Shape::Rect(RectShape { bounds, radius: 0., style: Style::filled(Color::BLACK) });
//! let element = Element { id: "a".into(), kind: "node".into(), shapes: vec![shape], ..Element::default() };
//! let scene = Scene { bounds, background: None, elements: vec![element] };
//! assert!(scene.to_svg(10_000)?.starts_with("<svg"));
//! # Ok::<(), diagram_scene::RenderError>(())
//! ```

mod base64;
mod control;
mod error;
mod include;
mod limits;
mod measure;
mod options;
mod rendered;
pub mod scene;

pub use control::{CancelReason, RenderControl};
pub use error::RenderError;
pub use include::{IncludeRequest, IncludeResolver, IncludedSource, Includes};
pub use limits::RenderLimits;
pub use measure::{MeasurementReport, TextMeasurement, TextMeasurer};
pub use options::{ColorScheme, RenderOptions};
pub use rendered::{RenderedDiagram, RenderedScene};
pub use scene::Scene;

/// What the language crates of this repository need on top of the public interface. Hidden because a host has no use for
/// it and it changes without notice.
#[doc(hidden)]
pub mod internal {
    pub use crate::base64::decode as decode_base64;
    pub use crate::limits::validate_source;
    pub use crate::measure::Measurer;
    pub use crate::options::child_control;
}
