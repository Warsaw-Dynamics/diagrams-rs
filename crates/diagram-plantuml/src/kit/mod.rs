//! What the families that draw their own pictures share: statements, PlantUML's default look, shapes.
pub(super) mod clip;
pub(super) mod cloud;
pub(super) mod draw;
pub(super) mod line;
pub(super) mod report;
pub(super) mod skin;

use super::{
    parser::{BodySource, header::Selection},
    sketch::Scene,
    source::Wrapper,
    style::Preamble,
    text::Context,
};
use crate::RenderError;
use draw::Sketch;
use skin::Skin;

/// A diagram's lines and what stands around them.
pub(super) struct Input<'a> {
    pub body: BodySource<'a>,
    pub preamble: &'a Preamble,
}

/// A diagram of one family, before titles and scaling.
pub(super) struct Drawn {
    pub family: &'static str,
    pub scene: Scene,
    /// What was left out, for the host to show.
    pub diagnostics: Vec<String>,
}

type Painter = fn(&Input<'_>, &mut Sketch<'_, '_>) -> Result<Vec<String>, RenderError>;

/// The families drawn with this kit, by their `@start` word.
fn find_painter(wrapper: Wrapper, selection: Selection) -> Option<(&'static str, Painter)> {
    match wrapper {
        Wrapper::Gantt => Some(("gantt", super::gantt::draw)),
        Wrapper::Salt => Some(("salt", super::salt::draw)),
        Wrapper::Mindmap => Some(("mindmap", super::tree::draw_mindmap)),
        Wrapper::Wbs => Some(("wbs", super::tree::draw_wbs)),
        Wrapper::Uml if selection == Selection::Timing => Some(("timing", super::timing::draw)),
        Wrapper::Nwdiag => Some(("nwdiag", super::network::draw)),
        Wrapper::Json => Some(("json", super::data::draw_json)),
        Wrapper::Hcl => Some(("hcl", super::data::draw_hcl)),
        Wrapper::Yaml => Some(("yaml", super::data::draw_yaml)),
        Wrapper::Ebnf => Some(("ebnf", super::railroad::draw_ebnf)),
        Wrapper::Git => Some(("git", super::gitscene::draw)),
        Wrapper::Files => Some(("files", super::filesscene::draw)),
        Wrapper::Packet => Some(("packetdiag", super::packetscene::draw)),
        Wrapper::Wire => Some(("wire", super::wirescene::draw)),
        Wrapper::Regex => Some(("regex", super::railroad::draw_regex)),
        Wrapper::Chen => Some(("chen", super::chen::draw)),
        Wrapper::Chart => Some(("chart", super::chart::draw)),
        Wrapper::Ditaa => Some(("ditaa", super::ditaa::draw)),
        Wrapper::Dot => Some(("dot", super::foreign::draw_dot)),
        Wrapper::Math => Some(("math", super::foreign::draw_formula)),
        Wrapper::Latex => Some(("latex", super::foreign::draw_formula)),
        _ => None,
    }
}

pub(super) fn is_drawn_here(wrapper: Wrapper, selection: Selection) -> bool {
    find_painter(wrapper, selection).is_some()
}

/// Draws the diagram if its family is one of these.
pub(super) fn draw(
    (wrapper, selection): (Wrapper, Selection),
    input: &Input<'_>,
    context: &mut Context<'_>,
) -> Result<Option<Drawn>, RenderError> {
    let Some((family, painter)) = find_painter(wrapper, selection) else {
        return Ok(None);
    };
    let skin = Skin::of(input.preamble.sheet.clone(), context.budget.color_scheme());
    let mut sketch = Sketch::new(context, skin);
    let diagnostics = painter(input, &mut sketch)?;
    Ok(Some(Drawn {
        family,
        scene: sketch.scene,
        diagnostics,
    }))
}
