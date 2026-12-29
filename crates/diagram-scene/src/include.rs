use std::{fmt, sync::Arc};

/// Finds the files that `!include` and the images of DOT graphs name. The library itself never opens a file or an address.
pub trait IncludeResolver: Send + Sync {
    /// The content behind `request`, or the reason for refusing it.
    fn resolve(&self, request: &IncludeRequest<'_>) -> Result<IncludedSource, String>;

    /// The bytes of the image file behind `request`, or the reason for refusing it.
    fn resolve_image(&self, _request: &IncludeRequest<'_>) -> Result<Vec<u8>, String> {
        Err("this program opens no images".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IncludeRequest<'a> {
    /// As written in the source, for example `../common.puml`, `<aws/common>` or an address.
    pub path: &'a str,
    /// The `name` of the file holding the directive; `None` in an unnamed main source.
    pub from: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IncludedSource {
    /// Identifies the file: equal names are the same file, and its own includes are asked for with it.
    pub name: String,
    pub text: String,
}

/// Who answers `!include`.
#[derive(Clone, Default)]
pub enum Includes {
    #[default]
    Refused,
    Host(Arc<dyn IncludeResolver>),
}

impl Includes {
    pub fn resolve(&self, request: &IncludeRequest<'_>) -> Result<IncludedSource, String> {
        match self {
            Self::Refused => Err("including files is turned off".into()),
            Self::Host(resolver) => resolver.resolve(request),
        }
    }

    pub fn resolve_image(&self, request: &IncludeRequest<'_>) -> Result<Vec<u8>, String> {
        match self {
            Self::Refused => Err("reading files is turned off".into()),
            Self::Host(resolver) => resolver.resolve_image(request),
        }
    }
}

impl fmt::Debug for Includes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Refused => "Refused",
            Self::Host(_) => "Host",
        })
    }
}
