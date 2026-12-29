//! The outlines of description elements and packages.
//! Geometry follows PlantUML MIT decoration.symbol. Copyright 2009-2024 Arnaud Roques.
use super::{
    block::{
        Bend, Block, arc, circle, closed, curve, ellipse, go, line, open, path, rect, reserve,
        rounded, to,
    },
    cloud,
    groups::Sides,
    look::{paint, trace},
    syntax::Keyword,
};
use crate::{
    scene::{Point, Rect, RectShape, Segment, Shape, Style as Painted},
    style::{Alignment, sheet::Style},
};
use std::iter;

/// Which of PlantUML's looks for components and actors the document asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Variant {
    #[default]
    Usual,
    /// `componentStyle uml1`
    Tabbed,
    /// `componentStyle rectangle`
    Plain,
    /// `actorStyle awesome`
    Bust,
    /// `actorStyle hollow`
    Hollow,
}

/// Room for the outline around the text: above, right, below, left.
pub(super) fn margin(symbol: Keyword, variant: Variant) -> [f64; 4] {
    match symbol {
        Keyword::Component if variant == Variant::Usual => [20., 25., 10., 15.],
        Keyword::Node | Keyword::Frame => [20., 25., 10., 15.],
        Keyword::Database => [24., 10., 5., 10.],
        Keyword::Package | Keyword::Folder => [28., 20., 10., 10.],
        Keyword::Artifact => [13., 20., 10., 10.],
        Keyword::Card => [3., 10., 3., 10.],
        Keyword::Queue => [5., 15., 5., 5.],
        Keyword::Stack => [10., 25., 10., 25.],
        Keyword::Cloud => [15., 15., 15., 15.],
        Keyword::Action => [10., 20., 10., 10.],
        Keyword::Process => [10., 20., 10., 20.],
        Keyword::Hexagon => [5., 0., 5., 0.],
        Keyword::Person => [10., 10., 10., 10.],
        _ => [10., 10., 10., 10.],
    }
}

/// Whether PlantUML draws the outline as a rectangle, whose shadow it counts.
pub(super) fn is_rectangular(symbol: Keyword) -> bool {
    matches!(
        symbol,
        Keyword::Agent
            | Keyword::Artifact
            | Keyword::Card
            | Keyword::Collections
            | Keyword::Component
            | Keyword::Rectangle
            | Keyword::Storage
    )
}

/// The outline of an element of this size.
pub(super) fn draw(
    symbol: Keyword,
    variant: Variant,
    (size, style): ((f64, f64), &Style),
) -> Vec<Shape> {
    let (width, height) = size;
    match symbol {
        Keyword::Component => draw_component(variant, size, style),
        Keyword::Node => draw_node(size, style),
        Keyword::Database => draw_database(size, style),
        Keyword::Package | Keyword::Folder => draw_folder(size, EMPTY_TITLE, style),
        Keyword::Frame => draw_frame(size, (width / 3., 12.), style),
        Keyword::Artifact => draw_artifact(size, style),
        Keyword::Queue => draw_queue(size, style),
        Keyword::Stack => draw_stack(size, style),
        Keyword::Cloud => draw_cloud(size, style),
        Keyword::Storage => vec![draw_storage(size, style)],
        Keyword::File => draw_file(size, style),
        Keyword::Action => vec![closed(&arrow_tag(size, 0.), paint(style))],
        Keyword::Process => vec![closed(&arrow_tag(size, 10.), paint(style))],
        Keyword::Hexagon => vec![draw_hexagon(size, style)],
        Keyword::Collections => {
            let sheet = (width - 4., height - 4.);
            let radius = style.round_corner / 2.;
            vec![
                rounded((4., 4.), sheet, (radius, paint(style))),
                rounded((0., 0.), sheet, (radius, paint(style))),
            ]
        }
        Keyword::Usecase | Keyword::BusinessUsecase => vec![ellipse(0., 0., size, paint(style))],
        Keyword::Label => Vec::new(),
        _ => vec![draw_rectangle(size, style)],
    }
}

/// A container with its title. The title's place is part of the outline of folders and frames.
pub(super) fn draw_group(
    symbol: Keyword,
    (title, below, sides): (Block, Block, Sides),
    (size, style): ((f64, f64), &Style),
) -> Vec<Shape> {
    let (width, height) = size;
    if symbol == Keyword::Rectangle {
        let texts = place_titles((title, below), sides, width);
        return iter::once(draw_rectangle(size, style))
            .chain(texts)
            .collect();
    }
    let tab = (title.width, title.height);
    let middle = (width - title.width) / 2.;
    let (outline, left, top) = match symbol {
        Keyword::Package | Keyword::Folder | Keyword::Namespace => {
            (draw_folder(size, tab, style), 4., 2.)
        }
        Keyword::Frame => {
            let notch = (title.width + 10., title.height + 3.);
            (
                draw_frame(
                    size,
                    if title.is_empty() {
                        (width / 3., 12.)
                    } else {
                        notch
                    },
                    style,
                ),
                3.,
                1.,
            )
        }
        Keyword::Node => (draw_node(size, style), middle - 4., 13.),
        Keyword::Database => (draw_database(size, style), middle, 22.),
        Keyword::Cloud => (draw_cloud(size, style), middle, 13.),
        Keyword::Stack => (draw_stack(size, style), middle, 13.),
        Keyword::Storage => (draw(symbol, Variant::Usual, (size, style)), middle, 7.),
        Keyword::Card => {
            let below = title.height + 4.;
            let rule = line((0., below), (width, below), trace(style));
            (vec![draw_rectangle(size, style), rule], middle, 2.)
        }
        Keyword::Component => (draw_component(Variant::Usual, size, style), middle, 13.),
        Keyword::Hexagon => (vec![draw_big_hexagon(size, style)], middle, 2.),
        _ => (
            draw(symbol, Variant::Usual, ((width, height), style)),
            middle,
            2.,
        ),
    };
    let gap = match (symbol, title.is_empty()) {
        (Keyword::Frame, true) => 13.,
        (_, true) => 10.,
        (Keyword::Frame, false) => 4.,
        _ => 6.,
    };
    let (title_bottom, aside) = (top + title.height + gap, 4. + (width - below.width) / 2.);
    let labels = title.at(left, top).chain(below.at(aside, title_bottom));
    outline.into_iter().chain(labels).collect()
}

/// Flat ones have elliptical corners, as each painter cuts the radius down to half of a side.
fn draw_storage((width, height): (f64, f64), style: &Style) -> Shape {
    Shape::Rect(RectShape {
        bounds: Rect::new(Point::default(), width, height),
        radius: 35.,
        style: paint(style),
    })
}

/// PlantUML takes the outline of a single hexagon from Graphviz, which cuts more than its own drawing.
fn draw_hexagon((width, height): (f64, f64), style: &Style) -> Shape {
    let cut = width / 4.;
    let corners = [
        (width, height / 2.),
        (width - cut, 0.),
        (cut, 0.),
        (0., height / 2.),
        (cut, height),
        (width - cut, height),
    ];
    closed(&corners, paint(style))
}

/// Around other elements it is a path, which takes less room on the page than a polygon.
fn draw_big_hexagon((width, height): (f64, f64), style: &Style) -> Shape {
    let cut = width / 8.;
    let corners = [
        (0., height / 2.),
        (cut, 0.),
        (width - cut, 0.),
        (width, height / 2.),
        (width - cut, height),
        (cut, height),
    ];
    returning(&corners, paint(style))
}

/// A path that goes back to its start before it closes; PlantUML measures it otherwise than a polygon.
fn returning(corners: &[(f64, f64)], style: Painted) -> Shape {
    let sides = corners
        .iter()
        .skip(1)
        .chain(corners.first())
        .map(|(x, y)| to(*x, *y));
    let start = corners.first().map(|(x, y)| go(*x, *y));
    path(
        start
            .into_iter()
            .chain(sides)
            .chain([Segment::Close])
            .collect(),
        style,
    )
}

/// The title and the stereotypes above it at the top of a rectangle.
fn place_titles((title, stereotypes): (Block, Block), sides: Sides, width: f64) -> Vec<Shape> {
    const TOP: f64 = 2.;
    const TITLE_GAP: f64 = 3.;
    const STEREOTYPE_GAP: f64 = 5.;
    let free = (width - title.width, width - stereotypes.width);
    let (left, top) = match sides.stereotypes {
        Alignment::Right => (free.1 - STEREOTYPE_GAP, STEREOTYPE_GAP),
        _ => (free.1 / 2., TOP),
    };
    let title_left = match sides.title {
        Alignment::Left => TITLE_GAP,
        Alignment::Right => free.0 - TITLE_GAP,
        Alignment::Center => free.0 / 2.,
    };
    let title_top = TOP + stereotypes.height;
    stereotypes
        .at(left, top)
        .chain(title.at(title_left, title_top))
        .collect()
}

/// The tab of a container with this title, if it has one.
pub(super) fn find_tab(symbol: Keyword, title: &Block, width: f64) -> Option<Tab> {
    let is_folder = matches!(
        symbol,
        Keyword::Package | Keyword::Folder | Keyword::Namespace
    );
    is_folder.then(|| Tab::around((title.width, title.height), width))
}

/// Room for a title in the tab of a folder that shows its name below.
pub(super) const EMPTY_TITLE: (f64, f64) = (40., 15.);

/// Whether the title stands in a tab or notch of its own, apart from the stereotypes.
pub(super) fn has_tab(symbol: Keyword) -> bool {
    matches!(
        symbol,
        Keyword::Package | Keyword::Folder | Keyword::Namespace | Keyword::Frame
    )
}

/// Room for the outline and title of a container above its contents.
/// The width and height that the title of a group takes in the layout besides its text.
pub(super) fn title_room(symbol: Keyword) -> (i64, i64) {
    match symbol {
        Keyword::Database => (0, 15),
        Keyword::Node => (60, 5),
        _ => (0, 0),
    }
}

fn draw_rectangle(size: (f64, f64), style: &Style) -> Shape {
    let cut = style.diagonal_corner;
    if cut <= 0. {
        return rounded((0., 0.), size, (style.round_corner / 2., paint(style)));
    }
    let (width, height) = size;
    let corners = [
        (cut, 0.),
        (width - cut, 0.),
        (width, cut),
        (width, height - cut),
        (width - cut, height),
        (cut, height),
        (0., height - cut),
        (0., cut),
    ];
    closed(&corners, paint(style))
}

fn draw_component(variant: Variant, size: (f64, f64), style: &Style) -> Vec<Shape> {
    let (width, height) = size;
    let body = draw_rectangle(size, style);
    match variant {
        Variant::Tabbed => {
            let tab = |y| rect(-5., y, (10., 5.), paint(style));
            vec![body, tab(5.), tab(height - 10.)]
        }
        Variant::Plain => vec![body],
        _ => {
            let left = width - 20.;
            let tab = |y| rect(left - 2., y, (4., 2.), paint(style));
            vec![
                body,
                rect(left, 5., (15., 10.), paint(style)),
                tab(7.),
                tab(11.),
            ]
        }
    }
}

/// PlantUML keeps this much free below nodes and databases.
const SPACE_BELOW: (f64, f64) = (10., 10.);

fn draw_node((width, height): (f64, f64), style: &Style) -> Vec<Shape> {
    const DEPTH: f64 = 10.;
    let outline = [
        (0., DEPTH),
        (DEPTH, 0.),
        (width, 0.),
        (width, height - DEPTH),
        (width - DEPTH, height),
        (0., height),
    ];
    let edge = (width - DEPTH, DEPTH);
    vec![
        closed(&outline, paint(style)),
        line(edge, (width, 0.), trace(style)),
        line((0., DEPTH), edge, trace(style)),
        line(edge, (width - DEPTH, height), trace(style)),
        reserve((0., height), SPACE_BELOW),
    ]
}

fn draw_database((width, height): (f64, f64), style: &Style) -> Vec<Shape> {
    const CAP: f64 = 10.;
    let middle = width / 2.;
    let outline = vec![
        go(0., CAP),
        curve((0., 0.), (middle, 0.), (middle, 0.)),
        curve((middle, 0.), (width, 0.), (width, CAP)),
        to(width, height - CAP),
        curve((width, height), (middle, height), (middle, height)),
        curve((middle, height), (0., height), (0., height - CAP)),
        Segment::Close,
    ];
    let lid = vec![
        go(0., CAP),
        curve((0., 2. * CAP), (middle, 2. * CAP), (middle, 2. * CAP)),
        curve((middle, 2. * CAP), (width, 2. * CAP), (width, CAP)),
    ];
    vec![
        path(outline, paint(style)),
        path(lid, trace(style)),
        reserve((width, height), SPACE_BELOW),
    ]
}

fn draw_queue((width, height): (f64, f64), style: &Style) -> Vec<Shape> {
    const CAP: f64 = 5.;
    let middle = height / 2.;
    let outline = vec![
        go(CAP, 0.),
        to(width - CAP, 0.),
        curve((width, 0.), (width, middle), (width, middle)),
        curve((width, middle), (width, height), (width - CAP, height)),
        to(CAP, height),
        curve((0., height), (0., middle), (0., middle)),
        curve((0., middle), (0., 0.), (CAP, 0.)),
        Segment::Close,
    ];
    let inner = width - 2. * CAP;
    let lid = vec![
        go(width - CAP, 0.),
        curve((inner, 0.), (inner, middle), (inner, middle)),
        curve(
            (inner, height),
            (width - CAP, height),
            (width - CAP, height),
        ),
    ];
    vec![path(outline, paint(style)), path(lid, trace(style))]
}

fn draw_stack((width, height): (f64, f64), style: &Style) -> Vec<Shape> {
    const LEDGE: f64 = 15.;
    let fill = Painted {
        stroke: None,
        ..paint(style)
    };
    let radius = style.round_corner / 2.;
    let (left, right) = (LEDGE, width - LEDGE);
    let round = |from, end, bend| arc(from, end, (radius, bend));
    let sides = vec![
        go(0., 0.),
        to(left - radius, 0.),
        round((left - radius, 0.), (left, radius), Bend::Clockwise),
        to(left, height - radius),
        round(
            (left, height - radius),
            (left + radius, height),
            Bend::Counterclockwise,
        ),
        to(right - radius, height),
        round(
            (right - radius, height),
            (right, height - radius),
            Bend::Counterclockwise,
        ),
        to(right, radius),
        round((right, radius), (right + radius, 0.), Bend::Clockwise),
        to(width, 0.),
    ];
    vec![
        rounded((LEDGE, 0.), (width - 2. * LEDGE, height), (radius, fill)),
        path(sides, trace(style)),
    ]
}

fn draw_artifact(size: (f64, f64), style: &Style) -> Vec<Shape> {
    let (left, top) = (size.0 - 17., 5.);
    let page =
        [(0., 0.), (0., 14.), (12., 14.), (12., 6.), (6., 0.)].map(|(x, y)| (left + x, top + y));
    let corner = (left + 6., top + 6.);
    vec![
        draw_rectangle(size, style),
        closed(&page, paint(style)),
        line((corner.0, top), corner, trace(style)),
        line((left + 12., corner.1), corner, trace(style)),
    ]
}

fn draw_file((width, height): (f64, f64), style: &Style) -> Vec<Shape> {
    const FOLD: f64 = 10.;
    let radius = style.round_corner / 2.;
    let bend = |from, end| arc(from, end, (radius, Bend::Counterclockwise));
    let page = vec![
        go(0., radius),
        to(0., height - radius),
        bend((0., height - radius), (radius, height)),
        to(width - radius, height),
        bend((width - radius, height), (width, height - radius)),
        to(width, FOLD),
        to(width - FOLD, 0.),
        to(radius, 0.),
        bend((radius, 0.), (0., radius)),
        Segment::Close,
    ];
    let left = width - FOLD;
    let fold = vec![
        go(left, 0.),
        to(left, FOLD - radius),
        bend((left, FOLD - radius), (left + radius, FOLD)),
        to(width, FOLD),
    ];
    vec![path(page, paint(style)), path(fold, paint(style))]
}

/// A tag that points to the right, notched by `notch` on the left.
fn arrow_tag((width, height): (f64, f64), notch: f64) -> [(f64, f64); 6] {
    [
        (0., 0.),
        (width - 10., 0.),
        (width, height / 2.),
        (width - 10., height),
        (0., height),
        (notch, height / 2.),
    ]
}

/// The tab of a folder without its slanted end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tab {
    width: f64,
    height: f64,
}

/// The slanted end of a tab.
const TAB_END: f64 = 7.;

impl Tab {
    /// Around a `title` of this size, on a folder of this `width`.
    pub fn around(title: (f64, f64), width: f64) -> Self {
        match title.0 == 0. {
            true => Self {
                width: (width / 4.).max(30.),
                height: 10.,
            },
            false => Self {
                width: title.0 + 6.,
                height: title.1 + 6.,
            },
        }
    }

    /// How far a line that ends at this point of the folder has to go down to reach its outline.
    pub fn find_gap(&self, end: Point) -> f64 {
        if end.x >= self.width && (0. ..=self.height).contains(&end.y) {
            return self.height;
        }
        if end.y > 0. {
            return 0.;
        }
        self.height * ((end.x - self.width + TAB_END) / (2. * TAB_END)).clamp(0., 1.)
    }
}

/// The tab holds a text of the size `tab`.
pub(super) fn draw_folder(
    (width, height): (f64, f64),
    tab: (f64, f64),
    style: &Style,
) -> Vec<Shape> {
    let tab = Tab::around(tab, width);
    let (tab_width, tab_height) = (tab.width, tab.height);
    let radius = style.round_corner / 2.;
    let rule = line(
        (0., tab_height),
        (tab_width + TAB_END, tab_height),
        trace(style),
    );
    if radius == 0. {
        let slant = [
            (tab_width, 0.),
            (tab_width + TAB_END, tab_height),
            (width, tab_height),
        ];
        let corners = [&[(0., 0.)], &slant[..], &[(width, height), (0., height)]].concat();
        return vec![closed(&corners, paint(style)), rule];
    }
    let bend = |from, end| arc(from, end, (radius, Bend::Clockwise));
    let tip = (tab_width, radius);
    let outline = vec![
        go(radius, 0.),
        to(tab_width - radius, 0.),
        arc(
            (tab_width - radius, 0.),
            tip,
            (radius * 1.5, Bend::Clockwise),
        ),
        to(tab_width + TAB_END, tab_height),
        to(width - radius, tab_height),
        bend((width - radius, tab_height), (width, tab_height + radius)),
        to(width, height - radius),
        bend((width, height - radius), (width - radius, height)),
        to(radius, height),
        bend((radius, height), (0., height - radius)),
        to(0., radius),
        bend((0., radius), (radius, 0.)),
        Segment::Close,
    ];
    vec![path(outline, paint(style)), rule]
}

/// The notch in the corner holds a text of the size `notch`.
fn draw_frame(size: (f64, f64), notch: (f64, f64), style: &Style) -> Vec<Shape> {
    let (right, bottom) = notch;
    let cut = if bottom < 13. { 7. } else { 10. };
    let corner = [
        (right, 0.),
        (right, bottom - cut),
        (right - cut, bottom),
        (0., bottom),
    ];
    vec![draw_rectangle(size, style), open(&corner, trace(style))]
}

/// A cloud of arcs along the four sides.
fn draw_cloud(size: (f64, f64), style: &Style) -> Vec<Shape> {
    vec![path(cloud::draw_outline(size), paint(style))]
}

/// A drawing that stands for an element, with its name below.
pub(super) fn draw_icon(symbol: Keyword, variant: Variant, style: &Style) -> Option<Block> {
    let margin = match symbol {
        Keyword::Actor | Keyword::BusinessActor => return Some(draw_actor(symbol, variant, style)),
        Keyword::Circle | Keyword::Interface => 1.,
        _ => 4.,
    };
    let ball = |x: f64, radius: f64| circle(Point::new(x, radius), radius, paint(style));
    let icon = match symbol {
        Keyword::Circle | Keyword::Interface => Block::space(16., 16.).with([ball(8., 8.)]),
        Keyword::Boundary => {
            let stand = vec![go(0., 0.), to(0., 24.), go(0., 12.), to(17., 12.)];
            Block::space(41., 24.).with([path(stand, trace(style)), ball(29., 12.)])
        }
        Keyword::Control => {
            let arrow = [(8., 0.), (14., -5.), (12., 0.), (14., 5.)];
            let ink = Painted::inked(style.line_color);
            Block::space(24., 24.).with([ball(12., 12.), closed(&arrow, ink)])
        }
        Keyword::Entity | Keyword::Domain => {
            let ground = line((0., 26.), (24., 26.), trace(style));
            Block::space(24., 24.).with([ball(12., 12.), ground])
        }
        _ => return None,
    };
    Some(icon.padded(margin, margin))
}

fn draw_actor(symbol: Keyword, variant: Variant, style: &Style) -> Block {
    let figure = match variant {
        Variant::Bust if symbol == Keyword::Actor => draw_bust(style),
        Variant::Hollow if symbol == Keyword::Actor => draw_hollow(style),
        _ => draw_stickman(symbol, style),
    };
    figure.padded(style.line_thickness, style.line_thickness)
}

fn draw_stickman(symbol: Keyword, style: &Style) -> Block {
    let head = circle(Point::new(13., 8.), 8., paint(style));
    let limbs = [
        [go(13., 16.), to(13., 43.)],
        [go(0., 24.), to(26., 24.)],
        [go(13., 43.), to(0., 58.)],
        [go(13., 43.), to(26., 58.)],
    ];
    let limbs = path(limbs.concat(), trace(style));
    let on_head = |angle: f64| {
        (
            13. + 8. * angle.to_radians().cos(),
            8. + 8. * angle.to_radians().sin(),
        )
    };
    let slash = (symbol == Keyword::BusinessActor)
        .then(|| line(on_head(104.0625), on_head(-14.0625), trace(style)));
    Block::space(26., 59.)
        .with([head])
        .with(slash)
        .with([limbs])
}

/// `actorStyle awesome`
fn draw_bust(style: &Style) -> Block {
    let at = |(x, y): (f64, f64)| (27. + x, 32. + y);
    let bend = |a, b, c| curve(at(a), at(b), at(c));
    let body = vec![
        go(27., 36.),
        bend((4., 4.), (7., 4.), (11., 0.)),
        bend((19., 0.), (27., 8.), (27., 16.)),
        to(54., 52.),
        bend((27., 24.), (23., 28.), (19., 28.)),
        to(8., 60.),
        bend((-23., 28.), (-27., 24.), (-27., 20.)),
        to(0., 48.),
        bend((-27., 8.), (-19., 0.), (-11., 0.)),
        bend((-7., 4.), (-4., 4.), (0., 4.)),
        Segment::Close,
    ];
    let head = circle(Point::new(27., 16.), 16., paint(style));
    Block::space(54., 60.).with([head, path(body, paint(style))])
}

/// `actorStyle hollow`
fn draw_hollow(style: &Style) -> Block {
    let leg = 6. * std::f64::consts::SQRT_2;
    let fork = 21. - (25. + leg - 6.) / 2.;
    let right = [
        (12.5, 0.),
        (12.5, 5.),
        (3., 5.),
        (3., fork),
        (12.5, 21. - leg / 2.),
        (12.5 - leg / 2., 21.),
        (0., 21. - (12.5 - leg / 2.)),
    ];
    let left = right.iter().rev().skip(1).map(|(x, y)| (-x, *y));
    let body: Vec<_> = right.iter().copied().chain(left).collect();
    let body: Vec<_> = body.iter().map(|(x, y)| (12.5 - x, 11. + y)).collect();
    let head = circle(Point::new(12.5, 4.5), 4.5, paint(style));
    Block::space(25., 32.).with([head, returning(&body, paint(style))])
}

/// The slash of a business use case.
pub(super) fn draw_slash((width, height): (f64, f64), style: &Style) -> Shape {
    let first = 20_f64.to_radians();
    // PlantUML looks for the other end of an upright line in the ellipse turned by an eighth.
    let level = 2. * width * (width * first.cos() - height * first.sin())
        / (width * width + height * height);
    let second = -(level - first.cos()).clamp(-1., 1.).acos();
    let on_edge = |angle: f64| {
        let (sin, cos) = (-angle).sin_cos();
        (
            0.99 * width / 2. * (1. + cos),
            0.99 * height / 2. * (1. + sin),
        )
    };
    line(on_edge(first), on_edge(second), trace(style))
}

/// A head above a rounded body around the text.
pub(super) fn draw_person(text: Block, style: &Style) -> Block {
    let (width, height) = (text.width + 20., text.height + 20.);
    let head = f64::sqrt(width * height) * 0.42;
    let body = rounded((0., head), (width, height), (head / 2., paint(style)));
    let ball = circle(Point::new(width / 2., head / 2.), head / 2., paint(style));
    text.framed([head + 10., 10., 10., 10.])
        .ruled()
        .over([ball, body])
}

/// The element called `name` around a text of this size: its own size, where the text stands, and its outline.
pub(crate) struct Surrounding {
    pub size: (f64, f64),
    pub text: (f64, f64),
    pub shapes: Vec<Shape>,
}

pub(crate) fn surround(
    name: &str,
    (width, height): (f64, f64),
    style: &Style,
) -> Option<Surrounding> {
    let symbol = Keyword::find(name)?;
    if let Some(icon) = draw_icon(symbol, Variant::Plain, style) {
        let total = icon.width.max(width);
        let below = icon.height;
        return Some(Surrounding {
            size: (total, below + height),
            text: ((total - width) / 2., below),
            shapes: icon.aligned(total, Alignment::Center).shapes,
        });
    }
    if symbol == Keyword::Person {
        let person = draw_person(Block::space(width, height), style);
        return Some(Surrounding {
            size: (person.width, person.height),
            text: (10., person.height - height - 10.),
            shapes: person.shapes,
        });
    }
    let [top, right, bottom, left] = margin(symbol, Variant::Plain);
    let size = (width + left + right, height + top + bottom);
    Some(Surrounding {
        size,
        text: (left, top),
        shapes: draw(symbol, Variant::Plain, (size, style)),
    })
}
