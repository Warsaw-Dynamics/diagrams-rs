use crate::{cli::RenderJob, stdlib::Libraries};
use diagram_plantuml::BundledLibraries;
use diagram_scene::{
    IncludeRequest, IncludeResolver, IncludedSource, Includes, RenderError, RenderLimits,
    RenderOptions, RenderedScene, Scene,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// A drawn file.
pub struct Drawing {
    pub svg: String,
    /// What the engine says about parts of the source it left out.
    pub diagnostics: Vec<String>,
}

/// The only call into the diagram crates: a source file's text to SVG, or the engine's error.
/// Included libraries come from diagram-plantuml; other files are refused unless they are in `root`.
pub fn render_svg(source: &str, job: &RenderJob) -> Result<Drawing, String> {
    let path = &job.source;
    let options = match &job.root {
        Some(root) => options_with_files(path, (root, job.stdlib.as_deref())),
        None => default_options(),
    };
    let render = if is_dot(path) {
        diagram_dot::render
    } else {
        diagram_plantuml::render
    };
    render(source, &options)
        .map(|diagram| Drawing {
            svg: diagram.svg,
            diagnostics: diagram.diagnostics,
        })
        .map_err(|error| error.to_string())
}

/// The scene of a source, for checks that need no SVG.
pub fn render_scene(source: &str, path: &Path, timeout: Duration) -> Result<Scene, RenderError> {
    let defaults = default_options();
    let options = RenderOptions {
        limits: RenderLimits {
            timeout,
            ..defaults.limits.clone()
        },
        ..defaults
    };
    let render = if is_dot(path) {
        diagram_dot::render_scene
    } else {
        diagram_plantuml::render_scene
    };
    render(source, &options).map(|rendered| rendered.scene)
}

/// The day on which the original drew its pictures: noon on 28 December 2026.
const DAY_OF_ORIGINALS: i64 = 1_798_459_200;

/// Draws a DOT file with the images beside it that are in `root`, and time enough for the largest one.
pub fn draw_like_dot(path: &Path, root: &Path) -> Result<RenderedScene, String> {
    let root = root.canonicalize();
    let root = root.map_err(|error| format!("cannot open the corpus: {error}"))?;
    let bytes =
        fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let options = RenderOptions {
        limits: RenderLimits {
            source_bytes: 16 << 20,
            model_items: 100_000,
            timeout: Duration::from_secs(120),
            ..RenderLimits::default()
        },
        includes: Includes::Host(Arc::new(Files {
            root,
            libraries: None,
        })),
        source_name: Some(path.display().to_string()),
        ..default_options()
    };
    diagram_dot::render_scene(&diagram_dot::decode(&bytes), &options)
        .map_err(|error| error.to_string())
}

fn default_options() -> RenderOptions {
    RenderOptions {
        includes: Includes::Host(Arc::new(BundledLibraries::default())),
        now: Some(DAY_OF_ORIGINALS),
        ..RenderOptions::default()
    }
}

fn options_with_files(path: &Path, (root, stdlib): (&Path, Option<&Path>)) -> RenderOptions {
    let files = Files {
        root: root.to_owned(),
        libraries: stdlib.map(|root| Libraries {
            root: root.to_owned(),
        }),
    };
    let libraries = BundledLibraries::new(Includes::Host(Arc::new(files)));
    RenderOptions {
        includes: Includes::Host(Arc::new(libraries)),
        source_name: Some(path.display().to_string()),
        ..default_options()
    }
}

/// A source whose drawings are compared with the original's, and what it takes to draw it as the original does.
pub struct Study<'a> {
    pub source: &'a Path,
    /// Files beside the source, inside this folder, may be included.
    pub root: &'a Path,
    /// The unpacked libraries of PlantUML.
    pub stdlib: Option<&'a Path>,
}

impl Study<'_> {
    fn read(&self) -> Result<String, String> {
        let bytes = fs::read(self.source);
        let bytes =
            bytes.map_err(|error| format!("cannot read {}: {error}", self.source.display()))?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn options(&self) -> RenderOptions {
        options_with_files(self.source, (self.root, self.stdlib))
    }
}

/// The first diagram of a source as SVG, with the includes that the original had.
pub fn draw_first(study: &Study<'_>) -> Result<Drawing, String> {
    const MOST_BYTES: usize = 64 << 20;
    let probe = diagram_plantuml::probe_layout(&study.read()?, &study.options());
    let rendered = probe.rendered.map_err(|error| error.to_string())?;
    let svg = rendered
        .scene
        .to_svg(MOST_BYTES)
        .map_err(|error| error.to_string())?;
    Ok(Drawing {
        svg,
        diagnostics: rendered.diagnostics,
    })
}

/// The graphs the engine asks a layout for in all diagrams of a file, and its errors.
pub fn list_layout_graphs(study: &Study<'_>) -> (Vec<String>, Vec<String>) {
    let source = match study.read() {
        Ok(source) => source,
        Err(error) => return (Vec::new(), vec![error]),
    };
    let defaults = study.options();
    let count = diagram_plantuml::list_diagrams(&source).len().max(1);
    let drawn = (0..count).map(|diagram| {
        let options = RenderOptions {
            diagram,
            ..defaults.clone()
        };
        let probe = diagram_plantuml::probe_layout(&source, &options);
        (probe.graphs, probe.rendered.err())
    });
    let (graphs, errors): (Vec<_>, Vec<_>) = drawn.unzip();
    let errors = errors.into_iter().flatten().map(|error| error.to_string());
    (graphs.concat(), errors.collect())
}

/// Lets a source include libraries and the files beside it.
struct Files {
    root: PathBuf,
    libraries: Option<Libraries>,
}

impl Files {
    fn open(&self, request: &IncludeRequest<'_>) -> Result<(PathBuf, Vec<u8>), String> {
        let refuse = |reason: &str| format!("cannot include {:?}: {reason}", request.path);
        let folder = request.from.and_then(|from| Path::new(from).parent());
        let folder = folder.ok_or_else(|| refuse("the source has no folder"))?;
        let file = folder.join(request.path).canonicalize();
        let file = file.map_err(|error| refuse(&error.to_string()))?;
        if !file.starts_with(&self.root) {
            return Err(refuse("it is outside the corpus"));
        }
        let bytes = fs::read(&file).map_err(|error| refuse(&error.to_string()))?;
        Ok((file, bytes))
    }
}

impl IncludeResolver for Files {
    fn resolve(&self, request: &IncludeRequest<'_>) -> Result<IncludedSource, String> {
        if let Some(libraries) = self
            .libraries
            .as_ref()
            .filter(|_| request.path.starts_with('<'))
        {
            return libraries.resolve(request);
        }
        let (file, bytes) = self.open(request)?;
        Ok(IncludedSource {
            name: file.display().to_string(),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        })
    }

    fn resolve_image(&self, request: &IncludeRequest<'_>) -> Result<Vec<u8>, String> {
        self.open(request).map(|(_, bytes)| bytes)
    }
}

pub fn is_dot(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "dot" || extension == "gv")
}
