use std::fmt;

/// Why a diagram was not drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    InvalidOptions(String),
    SourceLimit { actual: usize, limit: usize },
    ExternalResource(String),
    UnsupportedLayout(String),
    UnsupportedFeature(String),
    InvalidSource(String),
    Cancelled(String),
    Backend(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOptions(message) => write!(f, "invalid diagram options: {message}"),
            Self::SourceLimit { actual, limit } => write!(
                f,
                "diagram source has {actual} bytes, exceeding the {limit}-byte limit"
            ),
            Self::ExternalResource(value) => {
                write!(f, "diagram external resource is forbidden: {value}")
            }
            Self::UnsupportedLayout(value) => write!(
                f,
                "diagram layout {value:?} is unavailable in the native backend"
            ),
            Self::UnsupportedFeature(message) => {
                write!(f, "unsupported diagram feature: {message}")
            }
            Self::InvalidSource(message) => write!(f, "invalid diagram source: {message}"),
            Self::Cancelled(message) => write!(f, "diagram rendering cancelled: {message}"),
            Self::Backend(message) => write!(f, "native diagram rendering failed: {message}"),
        }
    }
}

impl std::error::Error for RenderError {}
