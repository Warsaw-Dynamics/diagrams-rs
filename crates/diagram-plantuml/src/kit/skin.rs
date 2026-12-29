//! PlantUML's default look: skin/plantuml.skin and skin/rose.skin of its MIT edition; what is
//! changed there says so.
//! Copyright 2009-2024 Arnaud Roques.
use crate::{
    scene::Color as SceneColor,
    style::{
        Alignment, Color, Font, Query, Sheet, Style,
        color::{ColorScheme, TRANSPARENT},
        parse,
        setting::{Edges, Marks, Shown},
        sheet::Base,
    },
};
use std::sync::{Arc, LazyLock};

static LIGHT: LazyLock<Sheet> =
    LazyLock::new(|| read(include_str!("plantuml.skin"), ColorScheme::Light));
static DARK: LazyLock<Sheet> =
    LazyLock::new(|| read(include_str!("plantuml.skin"), ColorScheme::Dark));
static ROSE: LazyLock<Sheet> =
    LazyLock::new(|| read(include_str!("rose.skin"), ColorScheme::Light));

fn read(skin: &str, scheme: ColorScheme) -> Sheet {
    let lines: Vec<_> = skin.lines().enumerate().collect();
    parse::parse(&lines, scheme).sheet()
}

/// The document's styles over PlantUML's own.
#[derive(Clone)]
pub(crate) struct Skin {
    document: Arc<Sheet>,
    base: &'static Sheet,
    /// The line of the diagram whose look this is.
    line: usize,
}

impl Skin {
    pub fn of(document: Arc<Sheet>, scheme: ColorScheme) -> Self {
        let base = match (document.base(), scheme) {
            (Base::Rose, _) => &*ROSE,
            (Base::Plain, ColorScheme::Light) => &*LIGHT,
            (Base::Plain, ColorScheme::Dark) => &*DARK,
        };
        Self {
            document,
            base,
            line: usize::MAX,
        }
    }

    /// The look of what the one-based `line` of the diagram declares: later styles do not reach it.
    pub fn as_of(&self, line: usize) -> Self {
        Self {
            line,
            ..self.clone()
        }
    }

    pub fn style(&self, query: &Query) -> Style {
        let base = self.base.overrides(query).complete(root());
        self.document
            .overrides_before(query, self.line)
            .complete(base)
    }

    /// The look of `query` under `above`, the nearest first, whose rules may hold for all below them.
    pub fn style_below(&self, query: &Query, above: &[Query]) -> Style {
        let base = self.base.overrides(query).complete(root());
        let base = above.iter().rev().fold(base, |style, query| {
            self.document.bequeathed(query).complete(style)
        });
        self.document.overrides(query).complete(base)
    }

    pub fn find(&self, names: &[&str]) -> Style {
        self.style(&Query::new(names))
    }
}

/// The look of `query` in the skin called `base`.
pub(crate) fn find(base: Base, query: &Query) -> Style {
    let sheet = match base {
        Base::Plain => &*LIGHT,
        Base::Rose => &*ROSE,
    };
    sheet.overrides(query).complete(root())
}

/// Everything decided, for the values no rule mentions.
fn root() -> Style {
    let ink = SceneColor::from_rgb(0x181818);
    Style {
        background: TRANSPARENT.into(),
        line_color: ink,
        line_thickness: 1.,
        line_style: Arc::from([]),
        head_color: ink,
        font: Font {
            color: Color(0),
            ..Font::default()
        },
        hyperlink_color: SceneColor::from_rgb(0x0000ff),
        hyperlink_thickness: 1.,
        round_corner: 0.,
        diagonal_corner: 0.,
        shadowing: 0.,
        padding: Edges::default(),
        margin: Edges::default(),
        maximum_width: None,
        minimum_width: None,
        align: Alignment::Left,
        show_stereotype: Shown::Yes,
        marks: Marks::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_every_built_in_rule() {
        // given
        let sheets = [&*LIGHT, &*DARK];
        // when
        let colors = sheets.map(|sheet| {
            let query = Query::new(&["ganttDiagram", "timeline"]);
            sheet.overrides(&query).line_color
        });
        // then
        let expected = [0xc0c0c0, 0x3f3f3f].map(|rgb| Some(SceneColor::from_rgb(rgb)));
        assert_eq!(colors, expected);
    }
}
