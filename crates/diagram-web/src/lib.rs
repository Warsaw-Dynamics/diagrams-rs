//! PlantUML and DOT diagrams for the browser: a JSON request in, SVG text out. wasm-abi.js calls it.
use diagram_scene::{ColorScheme, RenderError, RenderOptions, RenderedDiagram};
use serde::{Deserialize, Serialize};
use std::alloc::{Layout, alloc_zeroed, dealloc};

#[cfg(not(any(feature = "plantuml", feature = "dot")))]
compile_error!("diagram-web needs the feature \"plantuml\" or \"dot\"");

/// Enough for the longest source that can be drawn with every character escaped.
const MAX_INPUT_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Notation {
    #[default]
    Auto,
    Plantuml,
    Dot,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    source: String,
    #[serde(default)]
    language: Notation,
    /// Which diagram of a source that holds several, from 0.
    #[serde(default)]
    diagram: usize,
    /// The time for PlantUML's dates, in seconds since the Unix epoch.
    #[serde(default)]
    now: Option<i64>,
    #[serde(default)]
    scheme: Scheme,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Scheme {
    #[default]
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Language {
    PlantUml,
    Dot,
}

/// A language that was left out of this build.
struct Missing(Language);

impl Language {
    fn name(self) -> &'static str {
        match self {
            Self::PlantUml => "plantuml",
            Self::Dot => "dot",
        }
    }

    fn render(
        self,
        source: &str,
        options: &RenderOptions,
    ) -> Result<Result<RenderedDiagram, RenderError>, Missing> {
        match self {
            #[cfg(feature = "plantuml")]
            Self::PlantUml => Ok(diagram_plantuml::render(source, options)),
            #[cfg(feature = "dot")]
            Self::Dot => Ok(diagram_dot::render(source, options)),
            #[allow(unreachable_patterns)]
            missing => Err(Missing(missing)),
        }
    }

    fn list_names(self, source: &str) -> Vec<String> {
        match self {
            #[cfg(feature = "plantuml")]
            Self::PlantUml => {
                let diagrams = diagram_plantuml::list_diagrams(source).into_iter();
                diagrams
                    .map(|diagram| diagram.name.unwrap_or(diagram.kind))
                    .collect()
            }
            #[cfg(feature = "dot")]
            Self::Dot => {
                let graphs =
                    diagram_dot::list_graphs(source, &diagram_dot::RenderLimits::default());
                let graphs = graphs.unwrap_or_default().into_iter();
                graphs.map(|graph| graph.name).collect()
            }
            #[allow(unreachable_patterns)]
            _ => Vec::new(),
        }
    }
}

/// What the page shows beside the picture.
#[derive(Default, Serialize)]
struct Info {
    language: &'static str,
    /// The kind of diagram, for example `sequence`.
    family: String,
    diagnostics: Vec<String>,
    /// A title for each diagram of the source.
    diagrams: Vec<String>,
}

struct Output {
    bytes: Vec<u8>,
    info: Vec<u8>,
    error: bool,
}

impl Output {
    fn new(result: Result<Vec<u8>, String>, info: &Info) -> Self {
        let error = result.is_err();
        Self {
            bytes: result.unwrap_or_else(String::into_bytes),
            info: serde_json::to_vec(info).unwrap_or_default(),
            error,
        }
    }
}

fn answer(input: &[u8]) -> Output {
    match serde_json::from_slice(input) {
        Ok(request) => draw(&request),
        Err(error) => Output::new(
            Err(format!("invalid diagram request: {error}")),
            &Info::default(),
        ),
    }
}

fn draw(request: &Request) -> Output {
    let language = match request.language {
        Notation::Auto => detect_language(&request.source),
        Notation::Plantuml => Language::PlantUml,
        Notation::Dot => Language::Dot,
    };
    let mut info = Info {
        language: language.name(),
        diagrams: list_titles(&request.source, language),
        ..Info::default()
    };
    let result = render_svg(request, language, &mut info).map(String::into_bytes);
    Output::new(result, &info)
}

/// DOT when the first word outside comments starts a graph, and nothing starts a PlantUML diagram.
/// A build without PlantUML takes everything else for DOT too.
fn detect_language(source: &str) -> Language {
    let has_start = source
        .lines()
        .any(|line| line.trim_start().starts_with("@start"));
    let code = skip_comments(source);
    let end = code
        .find(|letter: char| !letter.is_ascii_alphabetic())
        .unwrap_or(code.len());
    let is_graph = ["strict", "graph", "digraph"]
        .iter()
        .any(|word| code[..end].eq_ignore_ascii_case(word));
    if has_start {
        return Language::PlantUml;
    }
    if is_graph || cfg!(not(feature = "plantuml")) {
        return Language::Dot;
    }
    Language::PlantUml
}

fn skip_comments(source: &str) -> &str {
    let mut rest = source.trim_start_matches('\u{feff}').trim_start();
    loop {
        let after = if rest.starts_with("//") || rest.starts_with('#') {
            rest.split_once('\n').map(|(_, after)| after)
        } else if rest.starts_with("/*") {
            rest.split_once("*/").map(|(_, after)| after)
        } else {
            return rest;
        };
        rest = after.unwrap_or_default().trim_start();
    }
}

fn list_titles(source: &str, language: Language) -> Vec<String> {
    let numbered = language.list_names(source).into_iter().enumerate();
    numbered
        .map(|(index, name)| format!("{} {name}", index + 1).trim_end().to_owned())
        .collect()
}

fn render_svg(request: &Request, language: Language, info: &mut Info) -> Result<String, String> {
    let options = RenderOptions {
        diagram: request.diagram,
        now: request.now,
        color_scheme: match request.scheme {
            Scheme::Light => ColorScheme::Light,
            Scheme::Dark => ColorScheme::Dark,
        },
        ..RenderOptions::default()
    };
    let drawn = language
        .render(&request.source, &options)
        .map_err(|Missing(language)| {
            format!("this build cannot draw {} diagrams", language.name())
        })?
        .map_err(|error| error.to_string())?;
    info.family = drawn.family;
    info.diagnostics = drawn.diagnostics;
    Ok(drawn.svg)
}

/// Allocates `len` bytes of WASM memory for a request.
#[unsafe(no_mangle)]
pub extern "C" fn diagram_alloc(len: usize) -> *mut u8 {
    if len == 0 || len > MAX_INPUT_BYTES {
        return std::ptr::null_mut();
    }
    let layout = Layout::array::<u8>(len).expect("bounded input layout");
    // SAFETY: the layout has nonzero size and fits the bounded input limit.
    unsafe { alloc_zeroed(layout) }
}

/// Releases a buffer allocated by `diagram_alloc`.
///
/// # Safety
/// `pointer` and `len` must match a live `diagram_alloc` result and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn diagram_free(pointer: *mut u8, len: usize) {
    if pointer.is_null() || len == 0 || len > MAX_INPUT_BYTES {
        return;
    }
    let layout = Layout::array::<u8>(len).expect("bounded input layout");
    // SAFETY: the caller returns the pointer and original length from diagram_alloc.
    unsafe { dealloc(pointer, layout) };
}

/// The input that the page wrote; empty for a null pointer or a length out of bounds.
///
/// # Safety
/// `pointer` must be null or address at least `len` live bytes from `diagram_alloc`.
unsafe fn read_input<'a>(pointer: *const u8, len: usize) -> &'a [u8] {
    if pointer.is_null() || len > MAX_INPUT_BYTES {
        return &[];
    }
    // SAFETY: the caller passes a live diagram_alloc buffer of at least len bytes.
    unsafe { std::slice::from_raw_parts(pointer, len) }
}

/// Draws what a JSON request asks for; returns an owned result handle.
///
/// # Safety
/// `pointer` must address at least `len` live bytes from `diagram_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn diagram_render(pointer: *const u8, len: usize) -> *mut u8 {
    // SAFETY: the caller supplies a live diagram_alloc buffer of len bytes.
    let output = answer(unsafe { read_input(pointer, len) });
    Box::into_raw(Box::new(output)).cast()
}

/// Returns the picture, or the error message, of a result handle.
///
/// # Safety
/// `handle` must be a live result; copy the bytes before freeing it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn diagram_output_data(handle: *const u8) -> *const u8 {
    // SAFETY: the caller passes a live result from diagram_render.
    unsafe { handle.cast::<Output>().as_ref() }
        .map_or(std::ptr::null(), |output| output.bytes.as_ptr())
}

/// Returns the length of `diagram_output_data`.
///
/// # Safety
/// `handle` must be a live result from a render.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn diagram_output_len(handle: *const u8) -> usize {
    // SAFETY: the caller passes a live result from diagram_render.
    unsafe { handle.cast::<Output>().as_ref() }.map_or(0, |output| output.bytes.len())
}

/// Returns the JSON description of a result handle.
///
/// # Safety
/// `handle` must be a live result; copy the bytes before freeing it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn diagram_info_data(handle: *const u8) -> *const u8 {
    // SAFETY: the caller passes a live result from diagram_render.
    unsafe { handle.cast::<Output>().as_ref() }
        .map_or(std::ptr::null(), |output| output.info.as_ptr())
}

/// Returns the length of `diagram_info_data`.
///
/// # Safety
/// `handle` must be a live result from a render.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn diagram_info_len(handle: *const u8) -> usize {
    // SAFETY: the caller passes a live result from diagram_render.
    unsafe { handle.cast::<Output>().as_ref() }.map_or(0, |output| output.info.len())
}

/// Reports whether the result contains an error message.
///
/// # Safety
/// `handle` must be a live result from a render.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn diagram_output_is_error(handle: *const u8) -> bool {
    // SAFETY: the caller passes a live result from diagram_render.
    unsafe { handle.cast::<Output>().as_ref() }.is_some_and(|output| output.error)
}

/// Releases a result handle after its bytes have been copied.
///
/// # Safety
/// `handle` must be a live result and may be freed only once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn diagram_output_free(handle: *mut u8) {
    if handle.is_null() {
        return;
    }
    // SAFETY: the caller passes a live result once, from diagram_render.
    unsafe { drop(Box::from_raw(handle.cast::<Output>())) };
}

#[doc(hidden)]
pub fn render_natively(request: &[u8]) -> Result<Vec<u8>, String> {
    let output = answer(request);
    if output.error {
        return Err(String::from_utf8_lossy(&output.bytes).into_owned());
    }
    Ok(output.bytes)
}

#[cfg(all(test, feature = "plantuml", feature = "dot"))]
mod tests {
    use super::*;

    fn ask(source: &str) -> Output {
        let request = serde_json::json!({ "source": source });
        answer(request.to_string().as_bytes())
    }

    fn info(output: &Output) -> serde_json::Value {
        serde_json::from_slice(&output.info).unwrap()
    }

    #[test]
    fn should_render_both_languages_as_svg() {
        // given
        let sources = [
            ("plantuml", "@startuml\nAlice -> Bob : hello\n@enduml"),
            ("plantuml", "Alice -> Bob : hello"),
            (
                "dot",
                "// a comment\n/* and another */ digraph { Alice -> Bob }",
            ),
        ];
        for (language, source) in sources {
            // when
            let output = ask(source);
            // then
            let svg = String::from_utf8(output.bytes.clone()).unwrap();
            assert!(!output.error, "{svg}");
            assert!(svg.contains("<svg") && svg.contains("Alice"));
            assert_eq!(info(&output)["language"], language, "{source}");
        }
    }

    #[test]
    fn should_name_each_diagram_of_a_source() {
        // given
        let source = "@startuml first\nA -> B\n@enduml\n@startmindmap\n* root\n@endmindmap";
        // when
        let output = ask(source);
        // then
        assert_eq!(
            info(&output)["diagrams"],
            serde_json::json!(["1 first", "2 mindmap"])
        );
    }

    #[test]
    fn should_return_an_error_for_invalid_input() {
        // given
        let requests = [
            r#"{"source": "@startuml\nAlice ->\n@enduml"}"#,
            r#"{"source": "digraph { a ->"}"#,
            r#"{"source": "digraph { a }", "colour": "red"}"#,
            "",
        ];
        for request in requests {
            // when
            let output = answer(request.as_bytes());
            // then
            assert!(output.error, "{request}");
            assert!(!output.bytes.is_empty(), "{request}");
        }
    }

    #[test]
    fn should_tell_a_graph_from_a_diagram() {
        // given
        let sources = [
            ("strict graph { a }", Language::Dot),
            ("# note\n/* and */ DiGraph { a }", Language::Dot),
            ("digraph { a }\n@startuml\n@enduml", Language::PlantUml),
            ("graphic -> Bob", Language::PlantUml),
        ];
        for (source, expected) in sources {
            // when
            let language = detect_language(source);
            // then
            assert_eq!(language, expected, "{source}");
        }
    }
}
