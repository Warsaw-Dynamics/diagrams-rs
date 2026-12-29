//! Draws PlantUML diagrams without Java. No files, processes or network.
//!
//! ```
//! use diagram_plantuml::{RenderOptions, render};
//!
//! let drawn = render("@startuml\nAlice -> Bob : hello\n@enduml", &RenderOptions::default())?;
//! assert_eq!(drawn.family, "sequence");
//! assert!(drawn.svg.contains("hello"));
//! # Ok::<(), diagram_plantuml::RenderError>(())
//! ```
//!
//! Large parts are translated from the MIT edition of PlantUML 1.2026.9. Copyright 2009-2024 Arnaud Roques, with
//! contributions by Hisashi Miyashita, Serge Wenger and others. The folder `provenance` of this crate has the licence,
//! and for each translated Java file its hash, its credits and the files here that follow it.
mod activity;
mod blocks;
mod board;
mod boardscene;
mod bpm;
mod bpmscene;
mod budget;
mod chart;
mod chen;
mod chrome;
mod creole;
mod creoledoc;
mod creoledocscene;
mod data;
mod directives;
mod display;
mod ditaa;
mod draw;
mod files;
mod filesscene;
mod flow;
mod flowscene;
mod foreign;
mod gantt;
mod git;
mod gitscene;
mod graphs;
mod handwritten;
mod images;
mod kit;
mod klimt;
mod library;
mod monochrome;
mod network;
mod origin;
mod packet;
mod packetscene;
mod parser;
mod preprocess;
mod railroad;
mod repaint;
mod salt;
mod scaling;
mod sequence;
mod sketch;
mod source;
mod style;
mod text;
mod tim;
mod timing;
mod tree;
mod wire;
mod wirescene;

pub use diagram_scene::{
    CancelReason, ColorScheme, IncludeRequest, IncludeResolver, IncludedSource, Includes,
    MeasurementReport, RenderControl, RenderError, RenderLimits, RenderOptions, RenderedDiagram,
    RenderedScene, TextMeasurement, TextMeasurer, scene,
};
pub use library::BundledLibraries;

use diagram_scene::internal::validate_source;
use parser::{family::Family, header::Selection};

/// Renders to SVG, without reading files or resolving external resources itself.
/// Blocks: run it off the UI thread. Deadlines and cancellation are cooperative.
pub fn render(source: &str, options: &RenderOptions) -> Result<RenderedDiagram, RenderError> {
    let rendered = render_scene(source, options)?;
    Ok(RenderedDiagram {
        svg: rendered.scene.to_svg(options.limits.svg_bytes)?,
        backend: "native PlantUML",
        upstream: "PlantUML MIT 1.2026.9",
        family: rendered.family,
        diagnostics: rendered.diagnostics,
        measurement: rendered.measurement,
        layout_work_units: rendered.layout_work_units,
    })
}

/// Renders to a display list, under the same rules as [`render`].
pub fn render_scene(source: &str, options: &RenderOptions) -> Result<RenderedScene, RenderError> {
    validate_source(source, &options.limits)?;
    let mut budget = budget::Budget::new(options);
    render_within(source, &mut budget)
}

/// A drawing with the graphs behind it.
#[doc(hidden)]
#[derive(Debug)]
pub struct LayoutProbe {
    /// The DOT graphs PlantUML would send to dot, also those before an error.
    pub graphs: Vec<String>,
    pub rendered: Result<RenderedScene, RenderError>,
}

/// Draws a diagram and keeps the graphs it asks a layout for, in PlantUML's order, also those before an error.
/// Hidden because only the comparison with the original needs it.
#[doc(hidden)]
pub fn probe_layout(source: &str, options: &RenderOptions) -> LayoutProbe {
    let mut budget = budget::Budget::recording(options);
    let rendered =
        validate_source(source, &options.limits).and_then(|()| render_within(source, &mut budget));
    LayoutProbe {
        graphs: budget.into_graphs(),
        rendered,
    }
}

/// Draws a diagram that stands in a label of another one.
fn render_embedded(source: &str, outer: &mut budget::Budget) -> Result<RenderedScene, RenderError> {
    let mut budget = outer.embedded()?;
    let rendered = render_within(source, &mut budget);
    outer.absorb(&budget)?;
    rendered
}

fn render_within(source: &str, budget: &mut budget::Budget) -> Result<RenderedScene, RenderError> {
    budget.checkpoint()?;
    let expanded = preprocess::prepare(source, budget)?;
    let rendered = render_document(&expanded, budget).map_err(|error| expanded.map_error(error))?;
    Ok(RenderedScene {
        scene: rendered.scene.checked()?,
        ..rendered
    })
}

fn render_document(
    expanded: &origin::Document,
    budget: &mut budget::Budget,
) -> Result<RenderedScene, RenderError> {
    let mut prepared = parser::document::parse(expanded, budget)?;
    let wrapper = prepared.wrapper;
    let (preamble, _) = parser::preamble::parse(&mut prepared, budget)?;
    let preamble = keep_followed(preamble, wrapper);
    let family = if wrapper == source::Wrapper::Uml {
        let mut lines = read_lines(expanded, &prepared.body.range);
        lines.retain(|line| !directives::is_about_time_axis(line.text));
        let kind = graphs::read_kind(&lines, budget)?;
        parser::family::choose(&prepared.body, kind, budget)?
    } else {
        Family::Other(Selection::Sequence)
    };
    let view_bytes = std::mem::size_of::<parser::BodySource<'_>>();
    let adapters = prepared.body.adapters.saturating_add(view_bytes);
    budget::bound(
        "family parser view retained bytes",
        adapters,
        budget.limits.source_bytes.saturating_mul(256),
    )?;
    budget.charge(view_bytes)?;
    prepared.body.adapters = adapters;
    let selection = family.selection();
    let (mut sequence_model, mut activity_model, mut skipped) = (None, None, Vec::new());
    let mut legacy_model = None;
    match family {
        Family::Sequence(reading) => {
            let (model, lost) = reading.accept(expanded)?;
            (sequence_model, skipped) = (Some(model), lost);
        }
        Family::Activity(reading) => {
            let (model, lost) = reading.accept(expanded)?;
            (activity_model, skipped) = (Some(model), lost);
        }
        Family::Legacy(reading) => {
            let (model, lost) = reading.accept(expanded)?;
            (legacy_model, skipped) = (Some(model), lost);
        }
        Family::Other(_) => {}
    }
    let graph_model = match (wrapper, selection) {
        _ if legacy_model.is_some() => legacy_model,
        (source::Wrapper::Uml, Selection::Uml) => {
            Some(parse_graph(expanded, &prepared.body.range, budget)?)
        }
        _ => None,
    };
    let diagram = match graph_model.as_ref().map(|model| model.family) {
        Some("state") => "statediagram",
        Some("description") => "componentdiagram",
        _ => style_name(wrapper, selection),
    };
    let preamble = preamble.on_page_of(diagram);
    let board_model = if wrapper == source::Wrapper::Board {
        Some(parser::board::parse(prepared.body.reborrow(), budget)?)
    } else {
        None
    };
    let bpm_model = if wrapper == source::Wrapper::Bpm {
        Some(parser::bpm::parse(prepared.body.reborrow(), budget)?)
    } else {
        None
    };
    let flow_model = if wrapper == source::Wrapper::Flow {
        Some(parser::flow::parse(prepared.body.reborrow(), budget)?)
    } else {
        None
    };
    let creole_document = if wrapper == source::Wrapper::Creole {
        Some(parser::creoledoc::parse(prepared.body.reborrow(), budget)?)
    } else {
        None
    };
    let font = if wrapper == source::Wrapper::Flow {
        flow::font()
    } else if graph_model.is_some() || wrapper == source::Wrapper::Chen {
        klimt::as_java_does(&preamble.font_in(diagram))
    } else {
        preamble.font_in(diagram)
    };
    let mut context = text::Context::new(budget)
        .with_font(font)
        .with_origins(expanded);
    let dressing = chrome::Dressing {
        preamble: &preamble,
        diagram: style_name(wrapper, selection),
        warnings: match wrapper {
            // These do not read parameters as commands.
            source::Wrapper::Files
            | source::Wrapper::Json
            | source::Wrapper::Yaml
            | source::Wrapper::Hcl => Vec::new(),
            _ => chrome::list_deprecated(&preamble),
        },
    };
    let input = kit::Input {
        body: prepared.body.reborrow(),
        preamble: &preamble,
    };
    let mut left_out = list_foreign(wrapper, &prepared.body);
    let (family, scene) =
        if let Some(drawn) = kit::draw((wrapper, selection), &input, &mut context)? {
            left_out.extend(drawn.diagnostics);
            (drawn.family, drawn.scene)
        } else if let Some(model) = &creole_document {
            ("creole", creoledocscene::layout(model, &mut context)?)
        } else if let Some(model) = &flow_model {
            ("flow", flowscene::layout(model, &mut context)?)
        } else if let Some(model) = &bpm_model {
            ("bpm", bpmscene::layout(model, &mut context)?)
        } else if wrapper == source::Wrapper::Board {
            let model = board_model.as_ref().ok_or_else(|| {
                RenderError::Backend("PlantUML board selection has no parsed model".into())
            })?;
            ("board", boardscene::layout(model, &mut context)?)
        } else if selection == Selection::Activity {
            let model = activity_model.as_ref().ok_or_else(|| {
                RenderError::Backend("PlantUML activity selection has no parsed model".into())
            })?;
            ("activity", activity::layout(model, &mut context)?)
        } else if let Some(model) = &graph_model {
            let look = graphs::Look {
                sheet: preamble.sheet.clone(),
                parameters: preamble.parameters.clone(),
                sprites: preamble.sprites.clone(),
            };
            let settled = graphs::draw(model, &look, &mut context)?;
            (
                model.family,
                chrome::compose_settled(settled, &dressing, &mut context)?,
            )
        } else {
            let model = sequence_model.as_ref().ok_or_else(|| {
                RenderError::Backend("PlantUML sequence selection has no parsed model".into())
            })?;
            let skin = kit::skin::Skin::of(preamble.sheet.clone(), context.budget.color_scheme());
            ("sequence", sequence::layout(model, skin, &mut context)?)
        };
    let scene = match wrapper {
        _ if graph_model.is_some() => scene,
        source::Wrapper::Chen => {
            chrome::compose_settled(graphs::settle_scene(scene), &dressing, &mut context)?
        }
        _ => chrome::compose(scene, &dressing, &mut context)?,
    };
    let page = scene.frame.map_or((scene.width, scene.height), |frame| {
        (frame.width, frame.height)
    });
    let measurement = context.measurement_report();
    let remarks: Vec<_> = context
        .remarks()
        .map(|remark| format!("PlantUML: {remark}"))
        .collect();
    let scene = if handwritten::is_wanted(&preamble, wrapper) {
        let folds = match (wrapper, selection) {
            (source::Wrapper::Uml, Selection::Uml) => handwritten::Folds::ContinuedOutsideElements,
            (source::Wrapper::Uml, Selection::Activity) => handwritten::Folds::Anew,
            _ => handwritten::Folds::Continued,
        };
        handwritten::redraw(scene, folds, budget)?
    } else {
        scene
    };
    let scene = display::resolve(scene, budget)?;
    let scene = dress(scene, &preamble, (wrapper, selection));
    let scene = scaling::apply(preamble.scale_factor(page), scene);
    budget.checkpoint()?;
    Ok(RenderedScene {
        scene,
        family: family.into(),
        diagnostics: list_left_out(&preamble, (wrapper, selection))
            .into_iter()
            .chain(
                graph_model
                    .iter()
                    .flat_map(|model| describe_problems(model, expanded)),
            )
            .chain(preamble.diagnostics)
            .chain(left_out)
            .chain(skipped)
            .chain(remarks)
            .collect(),
        measurement,
        layout_work_units: budget.work,
    })
}

/// PlantUML reads no commands in a Git history, and only styles in a list of files.
fn keep_followed(preamble: style::Preamble, wrapper: source::Wrapper) -> style::Preamble {
    let nothing = style::Preamble::default();
    match wrapper {
        source::Wrapper::Git => style::Preamble {
            diagnostics: preamble.diagnostics,
            ..nothing
        },
        source::Wrapper::Files => style::Preamble {
            regions: nothing.regions,
            scale: nothing.scale,
            ..preamble
        },
        _ => preamble,
    }
}

fn read_lines<'s>(
    expanded: &'s origin::Document,
    range: &std::ops::Range<usize>,
) -> Vec<graphs::SourceLine<'s>> {
    let before = expanded.text[..range.start].matches('\n').count();
    let lines = expanded.text[range.clone()].lines().enumerate();
    lines
        .map(|(index, text)| graphs::SourceLine {
            number: before + index + 1,
            text,
        })
        .collect()
}

fn parse_graph(
    expanded: &origin::Document,
    range: &std::ops::Range<usize>,
    budget: &mut budget::Budget,
) -> Result<graphs::Model, RenderError> {
    let preamble = &expanded.preamble;
    let joins = |(name, value): &(String, String)| {
        name.eq_ignore_ascii_case("useIntermediatePackages") && value.eq_ignore_ascii_case("false")
    };
    let labels = preamble.parameters.get("statediagramedgelabelstyle");
    let is_node = labels.is_some_and(|style| style.trim().eq_ignore_ascii_case("node"));
    let rules = graphs::Rules {
        labels: if is_node {
            graphs::Labels::AsNodes
        } else {
            graphs::Labels::BesideLines
        },
        commands: preamble
            .visibility
            .iter()
            .filter_map(graphs::Command::read)
            .collect(),
        packing: if preamble.pragmas.iter().any(joins) {
            graphs::Packing::Joined
        } else {
            graphs::Packing::Nested
        },
    };
    graphs::parse(&read_lines(expanded, range), &rules, budget)
}

/// The lines a graph diagram lost, with their places in the sources.
fn describe_problems(model: &graphs::Model, expanded: &origin::Document) -> Vec<String> {
    let describe = |problem: &graphs::Problem| {
        let place = problem
            .line
            .checked_sub(1)
            .and_then(|index| expanded.places.get(index));
        match place {
            Some(place) => format!(
                "PlantUML at {}: {}",
                expanded.describe(*place),
                problem.message
            ),
            None => format!("PlantUML: {}", problem.message),
        }
    };
    model.problems.iter().map(describe).collect()
}

/// The rows that the file listing and the Git history pass over.
fn list_foreign(wrapper: source::Wrapper, body: &parser::BodySource<'_>) -> Vec<String> {
    let find = match wrapper {
        source::Wrapper::Files => parser::files::list_foreign,
        source::Wrapper::Git => parser::git::list_foreign,
        _ => return Vec::new(),
    };
    let statements = kit::report::list_statements(body);
    let mut report = kit::report::Report::default();
    for index in find(&body.document.text[body.range.clone()]) {
        let Some(statement) = statements.get(index) else {
            continue;
        };
        report.remark(
            statement.line,
            format!("left out {:?}", statement.text.trim()),
        );
    }
    report.finish(body.document).unwrap_or_default()
}

/// Commands that were read but that no layout follows yet.
fn list_left_out(
    preamble: &style::Preamble,
    (wrapper, selection): (source::Wrapper, Selection),
) -> Vec<String> {
    if (wrapper, selection) == (source::Wrapper::Uml, Selection::Uml) {
        return Vec::new();
    }
    let is_followed = |visibility: &&style::Visibility| {
        let target = visibility.target.to_ascii_lowercase();
        let is_sequence = (wrapper, selection) == (source::Wrapper::Uml, Selection::Sequence);
        wrapper == source::Wrapper::Gantt
            || (is_sequence && matches!(target.as_str(), "footbox" | "unlinked"))
    };
    let hidden = preamble
        .visibility
        .iter()
        .filter(|visibility| !is_followed(visibility));
    let hidden = hidden.map(|visibility| {
        let style::Visibility {
            command,
            target,
            place,
        } = visibility;
        format!("PlantUML at {place}: \"{command} {target}\" has no effect yet")
    });
    hidden.collect()
}

/// Applies what the document says about its look to the finished layout.
fn dress(
    scene: crate::scene::Scene,
    preamble: &style::Preamble,
    (wrapper, selection): (source::Wrapper, Selection),
) -> crate::scene::Scene {
    let palette = repaint::Palette {
        sheet: preamble.sheet.clone(),
        text: preamble.font_in("root").color.into(),
        background: preamble.background.clone(),
    };
    // These layouts follow the style sheet themselves.
    let scene = match (wrapper, selection) {
        (source::Wrapper::Creole, _)
        | (source::Wrapper::Uml, Selection::Uml | Selection::Sequence | Selection::Activity) => {
            scene
        }
        _ if kit::is_drawn_here(wrapper, selection) => scene,
        _ => repaint::apply(&palette, scene),
    };
    let scene = crate::scene::Scene {
        background: preamble.background.clone().or(scene.background),
        ..scene
    };
    match monochrome::Shades::read(preamble) {
        Some(shades) => shades.apply(scene),
        None => scene,
    }
}

/// The name of the diagram's own block in a style sheet.
fn style_name(wrapper: source::Wrapper, selection: Selection) -> &'static str {
    use source::Wrapper;
    match (wrapper, selection) {
        (Wrapper::Uml, Selection::Sequence) => "sequencediagram",
        (Wrapper::Uml, Selection::Activity) => "activitydiagram",
        (Wrapper::Uml, Selection::Timing) => "timingdiagram",
        (Wrapper::Uml, _) => "classdiagram",
        (Wrapper::Mindmap, _) => "mindmapdiagram",
        (Wrapper::Wbs, _) => "wbsdiagram",
        (Wrapper::Gantt, _) => "ganttdiagram",
        (Wrapper::Json, _) => "jsondiagram",
        (Wrapper::Yaml, _) => "yamldiagram",
        (Wrapper::Salt, _) => "saltdiagram",
        (Wrapper::Creole, _) => "creoledocument",
        (Wrapper::Nwdiag, _) => "nwdiagdiagram",
        (Wrapper::Git, _) => "gitdiagram",
        (Wrapper::Files, _) => "filesdiagram",
        (Wrapper::Packet, _) => "packetdiagdiagram",
        (Wrapper::Wire, _) => "wirediagram",
        _ => "root",
    }
}

/// A diagram found in a PlantUML file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagramInfo {
    /// For [`RenderOptions::diagram`].
    pub index: usize,
    pub name: Option<String>,
    /// The word after `@start`, such as `uml`.
    pub kind: String,
    /// The line of its `@start`, from 1.
    pub line: usize,
}

/// The diagrams in `source`, in order. A source without `@start` lines has none listed, but is still drawn as one
/// diagram.
pub fn list_diagrams(source: &str) -> Vec<DiagramInfo> {
    let blocks = blocks::split(source, 0).blocks.into_iter().enumerate();
    blocks
        .map(|(index, block)| DiagramInfo {
            index,
            name: block.name,
            kind: block.kind,
            line: block.start.line,
        })
        .collect()
}
