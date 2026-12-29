//! What stands around a diagram: warnings, main frame, legend, title, caption, header, footer and the margin.
//! Translated from PlantUML MIT core/DiagramChromeFactory, core/TextBlockExporter, svek/DecorateEntityImage and
//! klimt/shape/BigFrame. Copyright 2009-2024 Arnaud Roques.
use super::{
    graphs::Settled,
    klimt::{self, Drawing, Limits, Paint, TextBlock},
    sketch::{Element, Frame, Point, Rect, Scene, Shape},
    style::{
        Alignment, Font, Placement, Preamble, Query, Region, Role, Style,
        color::{self, ColorScheme},
        setting::Edges,
    },
    text::Context,
};
use crate::{
    RenderError,
    scene::{Color, Segment, Stroke},
};

/// Around a diagram whose layout does not say otherwise.
const MARGIN: f64 = 10.;
/// To the right of and below a diagram that Graphviz has placed.
const GRAPH_MARGIN: f64 = 5.;

/// The document's look and the name of the diagram's own block in a style sheet.
pub(super) struct Dressing<'a> {
    pub preamble: &'a Preamble,
    pub diagram: &'a str,
    /// What to say above the diagram, before its own warnings.
    pub warnings: Vec<String>,
}

/// What PlantUML says about settings that it no longer likes: `CommandSkinParam`.
pub(super) fn list_deprecated(preamble: &Preamble) -> Vec<String> {
    let find = |name: &str| preamble.parameters.get(name).map(|value| value.trim());
    let handwritten = find("handwritten").map(|value| {
        format!(
            "'skinparam handwritten' is deprecated: write '!option handwritten {value}' instead"
        )
    });
    let padding = find("participantpadding").map(|value| {
        let ignored = "'skinparam ParticipantPadding' is ignored: use a style instead";
        format!("{ignored}\n<style>\nparticipant {{\n  Padding {value}\n}}\n</style>")
    });
    [handwritten, padding].into_iter().flatten().collect()
}

/// A diagram with parts around it; everything is placed from (0, 0).
struct Page {
    elements: Vec<Element>,
    /// The bounds of the bare diagram, for a frame directly around it.
    limits: Limits,
    width: f64,
    height: f64,
}

/// A text for one side of the page.
struct Ribbon {
    role: Role,
    side: Alignment,
    block: TextBlock,
}

/// Puts the parts around `body` and makes its frame the whole page.
pub(super) fn compose(
    body: Scene,
    dressing: &Dressing<'_>,
    context: &mut Context<'_>,
) -> Result<Scene, RenderError> {
    let body = frame_loose(body, context)?;
    let Scene {
        background,
        frame,
        space,
        warnings,
        elements,
        ..
    } = body;
    let frame = frame.unwrap_or(Frame::new(0., 0., MARGIN));
    let limits = klimt::find_element_limits(&elements, context.budget)?
        .union(space)
        .or_zero();
    let page = Page {
        elements,
        limits,
        width: frame.width,
        height: frame.height,
    };
    let page = add_warnings(page, &[&dressing.warnings[..], &warnings].concat(), context)?;
    surround(page, dressing, (background, frame.margin, context))
}

/// Like [`compose`], around a diagram that Graphviz has placed.
pub(super) fn compose_settled(
    body: Settled,
    dressing: &Dressing<'_>,
    context: &mut Context<'_>,
) -> Result<Scene, RenderError> {
    let Settled {
        scene,
        corner,
        drawn,
    } = body;
    let mut page = Page {
        elements: scene.elements,
        limits: Limits::of_size(drawn.width, drawn.height).translated(Point::new(drawn.x, drawn.y)),
        width: scene.width,
        height: scene.height,
    };
    if find_region(dressing.preamble, Role::Mainframe).is_some() {
        // A frame goes around the drawing where the layout had it.
        let back = Point::new(
            corner.x + Settled::TO_ORIGIN.x,
            corner.y + Settled::TO_ORIGIN.y,
        );
        page.elements = move_elements(page.elements, back, context)?;
    }
    let page = add_warnings(page, &dressing.warnings, context)?;
    let margin = Edges {
        right: GRAPH_MARGIN,
        bottom: GRAPH_MARGIN,
        ..Edges::default()
    };
    surround(page, dressing, (scene.background, margin, context))
}

fn surround(
    page: Page,
    dressing: &Dressing<'_>,
    (background, margin, context): (super::style::Color, Edges, &mut Context<'_>),
) -> Result<Scene, RenderError> {
    let page = add_mainframe(page, dressing, context)?;
    let page = add_ribbons(page, dressing, context)?;
    let own = dressing
        .preamble
        .sheet
        .overrides(&Query::new(&["document"]));
    finish(page, background, (own.margin.unwrap_or(margin), context))
}

/// Gives a layout without a frame the one that fits its shapes.
fn frame_loose(body: Scene, context: &mut Context<'_>) -> Result<Scene, RenderError> {
    if body.frame.is_some() {
        return Ok(body);
    }
    let limits = klimt::find_element_limits(&body.elements, context.budget)?
        .union(body.space)
        .or_zero();
    let corner = Point::new(-limits.min_x, -limits.min_y);
    let elements = move_elements(body.elements, corner, context)?;
    let frame = Some(Frame::new(limits.width(), limits.height(), MARGIN));
    Ok(Scene {
        frame,
        elements,
        space: body.space.translated(corner),
        ..body
    })
}

fn move_elements(
    elements: Vec<Element>,
    by: Point,
    context: &mut Context<'_>,
) -> Result<Vec<Element>, RenderError> {
    let mut elements = elements;
    for shape in elements.iter_mut().flat_map(|element| &mut element.shapes) {
        context.budget.charge(shape.weight())?;
        shape.translate(by);
    }
    Ok(elements)
}

fn finish(
    page: Page,
    background: super::style::Color,
    (margin, context): (Edges, &mut Context<'_>),
) -> Result<Scene, RenderError> {
    let elements = move_elements(page.elements, Point::new(margin.left, margin.top), context)?;
    let mut scene = Scene {
        background,
        ..Scene::new()
    };
    for element in elements {
        scene.push(element, context.budget)?;
    }
    let (width, height) = (
        page.width + margin.left + margin.right,
        page.height + margin.top + margin.bottom,
    );
    (scene.min_x, scene.min_y) = (0., 0.);
    (scene.width, scene.height) = round_page(&scene.elements, (width, height), context)?;
    scene.frame = Some(Frame::new(width, height, 0.));
    Ok(scene)
}

/// `SvgGraphics.ensureVisible`: whole pixels, and room for what is drawn beyond the claimed size.
fn round_page(
    elements: &[Element],
    size: (f64, f64),
    context: &mut Context<'_>,
) -> Result<(f64, f64), RenderError> {
    const SMALLEST: f64 = 10.;
    let grow = |page: f64, reach: f64| {
        if reach > page {
            (reach + 1.).floor()
        } else {
            page
        }
    };
    let mut page = (grow(SMALLEST, size.0), grow(SMALLEST, size.1));
    for shape in elements.iter().flat_map(|element| &element.shapes) {
        context.budget.charge(shape.weight())?;
        visit_reaches(shape, &mut |right, bottom| {
            page = (grow(page.0, right), grow(page.1, bottom))
        });
    }
    Ok(page)
}

/// Shows the right and lower ends of what a shape paints; texts count down to their baseline.
fn visit_reaches(shape: &Shape, visit: &mut dyn FnMut(f64, f64)) {
    match shape {
        Shape::Text(at, label) => super::display::visit_label(*at, label, &mut |shape, by| {
            if let Some((right, bottom)) = reach_of_drawn(shape) {
                visit(right + by.x, bottom + by.y);
            }
        }),
        Shape::Rect(bounds, _, _) | Shape::Ellipse(bounds, _) => {
            visit(bounds.right(), bounds.bottom())
        }
        Shape::Drawn(shape) => {
            if let Some((right, bottom)) = reach_of_drawn(shape) {
                visit(right, bottom);
            }
        }
        Shape::Line(points, _) | Shape::Polygon(points, _) => {
            points.iter().for_each(|point| visit(point.x, point.y));
        }
    }
}

fn reach_of_drawn(shape: &crate::scene::Shape) -> Option<(f64, f64)> {
    match shape {
        crate::scene::Shape::Text(run) => Some((run.origin.x + run.metrics.advance, run.origin.y)),
        shape => shape
            .bounds()
            .map(|bounds| (bounds.right(), bounds.bottom())),
    }
}

fn new_element(role: Role, shapes: Vec<Shape>) -> Element {
    Element {
        shapes,
        ..Element::new(format!("document-{}", role.name()), role.name())
    }
}

fn find_region(preamble: &Preamble, role: Role) -> Option<&Region> {
    preamble.regions.iter().find(|region| region.role == role)
}

fn find_look(dressing: &Dressing<'_>, role: Role) -> Style {
    let query = match role {
        Role::Legend => Query::new(&["document", "legend", dressing.diagram]),
        role => role.query(),
    };
    dressing.preamble.sheet.style(&query)
}

/// Between two warnings.
const LINE_SPACING: f64 = 10.;

/// `WarningBannerBlock`.
fn add_warnings(
    page: Page,
    warnings: &[String],
    context: &mut Context<'_>,
) -> Result<Page, RenderError> {
    if warnings.is_empty() {
        return Ok(page);
    }
    let font = Font {
        family: super::creole::MONOSPACED.into(),
        size: 10,
        ..Font::default()
    };
    let font = Font {
        color: super::style::Color(0),
        ..font
    };
    let labels = warnings
        .iter()
        .map(|warning| klimt::set_literal(context, warning, &font));
    let labels = labels.collect::<Result<Vec<_>, _>>()?;
    let text_height: f64 = labels.iter().map(|label| label.height + LINE_SPACING).sum();
    let height = text_height - LINE_SPACING + 10.;
    let text_width = labels.iter().map(|label| label.width).fold(0., f64::max);
    let width = page.width.max(text_width + 20.);
    let mut banner = Drawing::default();
    banner.rect(
        Rect::new(Point::new(3., 3.), width - 10., height - 5.),
        5.,
        paint_banner(context.budget.color_scheme()),
    );
    let sizes = labels.iter().map(|label| (label.height, label.lines.len()));
    for (label, baseline) in labels.iter().zip(find_baselines(sizes)) {
        let ascent = label.lines.first().map_or(0., |line| line.baseline);
        banner.text(Point::new(10., baseline - ascent), label);
    }
    let element = Element {
        shapes: banner.shapes,
        ..Element::new("document-warnings", "warnings")
    };
    let mut elements = vec![element];
    elements.extend(move_elements(
        page.elements,
        Point::new(0., height),
        context,
    )?);
    let limits = Limits::of_size(width, page.height + height)
        .union(page.limits.translated(Point::new(0., height)));
    Ok(Page {
        elements,
        limits,
        width,
        height: page.height + height,
    })
}

/// The baseline of the first line of every warning, from their heights and numbers of lines.
fn find_baselines(sizes: impl Iterator<Item = (f64, usize)>) -> Vec<f64> {
    // The original moves down by the height of a line and then draws from the baseline there.
    let baselines = sizes.scan(2., |top, (height, lines)| {
        let baseline = *top + height / lines.max(1) as f64;
        *top += height + LINE_SPACING;
        Some(baseline)
    });
    baselines.collect()
}

fn paint_banner(scheme: ColorScheme) -> Paint {
    let (back, border) = match scheme {
        ColorScheme::Light => ("#ffffcc", "#ffdd88"),
        ColorScheme::Dark => ("#774400", "#aa5500"),
    };
    let read = |name: &str| color::parse(name, scheme).unwrap_or(Color::WHITE);
    Paint::filled(read(back)).with_stroke(Stroke::solid(read(border), 3.))
}

/// `decorateWithFrame` and `BigFrame`.
fn add_mainframe(
    page: Page,
    dressing: &Dressing<'_>,
    context: &mut Context<'_>,
) -> Result<Page, RenderError> {
    let Some(region) = find_region(dressing.preamble, Role::Mainframe) else {
        return Ok(page);
    };
    let look = find_look(dressing, Role::Mainframe);
    let title = klimt::set_text(
        context,
        &region.text,
        &Style {
            align: Alignment::Center,
            ..look.clone()
        },
    )?;
    let limits = page.limits;
    let (dx, dy) = ((-limits.min_x).max(0.), (-limits.min_y).max(0.));
    // Of a diagram that starts right of 0, the room before it counts too.
    let (inner_width, inner_height) = (limits.max_x + dx, limits.max_y + dy);
    let Edges {
        top,
        right,
        bottom,
        left,
    } = look.padding;
    let top = top + title.height + 10.;
    let width = left + (inner_width + 12.).max(title.width + 10.) + right;
    let height = top + title.height + inner_height + bottom;
    let corner = Point::new(look.margin.left, look.margin.top);
    let mut frame = Drawing::default();
    let outline = Paint {
        fill: None,
        ..super::draw::paint(&look)
    };
    frame.rect(
        Rect::new(corner, width, height),
        look.round_corner,
        super::draw::paint(&look),
    );
    frame.path(
        draw_tab(corner, (width, (title.width, title.height))),
        outline,
    );
    frame.text(Point::new(corner.x + 3., corner.y + 1.), &title);
    let mut elements = vec![new_element(Role::Mainframe, frame.shapes)];
    let inside = Point::new(corner.x + left + dx, corner.y + top + dy);
    elements.extend(move_elements(page.elements, inside, context)?);
    Ok(Page {
        elements,
        limits: page.limits,
        width: look.margin.left + width + look.margin.right,
        height: look.margin.top + height + look.margin.bottom,
    })
}

/// The line around the title in the corner of a frame.
pub(super) fn draw_tab(corner: Point, (frame_width, title): (f64, (f64, f64))) -> Vec<Segment> {
    let (width, height, cut) = match title.0 {
        0. => (frame_width / 3., 12., 7.),
        title_width => (title_width + 10., title.1 + 3., 10.),
    };
    let at = |x: f64, y: f64| Point::new(corner.x + x, corner.y + y);
    vec![
        Segment::MoveTo(at(width, 0.)),
        Segment::LineTo(at(width, height - cut)),
        Segment::LineTo(at(width - cut, height)),
        Segment::LineTo(at(0., height)),
    ]
}

/// Legend, title, caption, and header with footer, from the inside out.
fn add_ribbons(
    page: Page,
    dressing: &Dressing<'_>,
    context: &mut Context<'_>,
) -> Result<Page, RenderError> {
    let mut ribbon = |role: Role| -> Result<Option<(Ribbon, Placement)>, RenderError> {
        let Some(region) = find_region(dressing.preamble, role) else {
            return Ok(None);
        };
        let look = find_look(dressing, role);
        let look = pad(
            hide_page_color(look, dressing.preamble),
            read_padding(dressing.preamble),
        );
        let block = klimt::set_bordered(context, &region.text, &look)?;
        let side = match role {
            Role::Title | Role::Caption => Alignment::Center,
            _ => region.align.unwrap_or(look.align),
        };
        Ok(Some((Ribbon { role, side, block }, region.placement)))
    };
    let legend = ribbon(Role::Legend)?;
    let [title, caption] =
        [ribbon(Role::Title)?, ribbon(Role::Caption)?].map(|found| found.map(|(ribbon, _)| ribbon));
    let [header, footer] =
        [ribbon(Role::Header)?, ribbon(Role::Footer)?].map(|found| found.map(|(ribbon, _)| ribbon));
    let page = match legend {
        Some((legend, Placement::Above)) => decorate(page, Some(legend), None, context)?,
        Some((legend, Placement::Below)) => decorate(page, None, Some(legend), context)?,
        None => page,
    };
    let page = decorate(page, title, None, context)?;
    let page = decorate(page, None, caption, context)?;
    decorate(page, header, footer, context)
}

/// What `skinparam padding` puts around every text.
fn read_padding(preamble: &Preamble) -> f64 {
    let padding = preamble
        .parameters
        .get("padding")
        .and_then(|value| value.trim().parse().ok());
    padding
        .filter(|padding| (0. ..=1000.).contains(padding))
        .unwrap_or(0.)
}

fn pad(look: Style, extra: f64) -> Style {
    let Edges {
        top,
        right,
        bottom,
        left,
    } = look.padding;
    let padding = Edges {
        top: top + extra,
        right: right + extra,
        bottom: bottom + extra,
        left: left + extra,
    };
    Style { padding, ..look }
}

/// `TextBlockBordered` does not paint a background that is the same as that of the page; two gradients are never the
/// same for it.
fn hide_page_color(look: Style, preamble: &Preamble) -> Style {
    let page = preamble
        .background
        .clone()
        .unwrap_or_else(|| Color::WHITE.into());
    if look.background == page && matches!(page, crate::scene::Brush::Solid(_)) {
        return Style {
            background: color::TRANSPARENT.into(),
            ..look
        };
    }
    look
}

/// `DecorateEntityImage`.
fn decorate(
    page: Page,
    above: Option<Ribbon>,
    below: Option<Ribbon>,
    context: &mut Context<'_>,
) -> Result<Page, RenderError> {
    let ribbons = || above.iter().chain(&below).map(|ribbon| &ribbon.block);
    let width = ribbons()
        .map(|block| block.width)
        .fold(page.width, f64::max);
    let height = page.height + ribbons().map(|block| block.height).sum::<f64>();
    let top = above.as_ref().map_or(0., |ribbon| ribbon.block.height);
    let bottom = top + page.height;
    let mut place = |ribbon: Ribbon, y: f64| -> Result<Element, RenderError> {
        context.budget.item()?;
        let x = klimt::place_beside(ribbon.side, width - ribbon.block.width);
        let mut drawing = Drawing::default();
        drawing.add(ribbon.block.drawing, Point::new(x, y));
        Ok(new_element(ribbon.role, drawing.shapes))
    };
    let above = above.map(|ribbon| place(ribbon, 0.)).transpose()?;
    let below = below.map(|ribbon| place(ribbon, bottom)).transpose()?;
    let inside = Point::new((width - page.width) / 2., top);
    let body = move_elements(page.elements, inside, context)?;
    Ok(Page {
        elements: above.into_iter().chain(body).chain(below).collect(),
        width,
        height,
        ..page
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_start_a_warning_of_two_lines_one_line_below_its_top() {
        // given
        let sizes = [(12., 1), (24., 2), (12., 1)];
        // when
        let baselines = find_baselines(sizes.into_iter());
        // then
        assert_eq!(baselines, [14., 36., 70.]);
    }
}
