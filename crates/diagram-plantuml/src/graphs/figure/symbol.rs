//! Elements of component, deployment and use case diagrams.
//! Follows PlantUML MIT EntityImageDescription, EntityImageUseCase and ContainingEllipse.
//! Copyright 2009-2024 Arnaud Roques.
use super::{Artist, Drawn, Figure, enclose::enclose};
use crate::{
    graphs::{
        block::{Block, rect},
        body::Content,
        look::{Dress, paint},
        model::Entity,
        rules::Outline,
        svek::plan::{Shield, Size},
        symbols::{self, Variant},
        syntax::Keyword,
        typeset::Manner,
    },
    scene::{Point, Rect, Shape, Style as Painted},
    style::{setting::Alignment, sheet::Style},
};

const PORT_SIZE: f64 = 12.;
/// Between the two sheets of collections.
const COLLECTION_STEP: f64 = 4.;
/// Of the empty tab of a folder.
const TAB_WIDTH: f64 = 40.;
/// Beside the text of a business use case.
const BUSINESS_MARGIN: f64 = 7.;
/// Around the tab and text of a package, clockwise from above.
const PACKAGE_MARGIN: [f64; 4] = [13., 20., 10., 10.];

impl Artist<'_, '_> {
    pub(super) fn draw_symbol(&mut self, entity: &Entity, symbol: Keyword) -> Drawn<Figure> {
        let style = self.symbol_style(entity, symbol);
        let variant = self.variant(symbol);
        if matches!(symbol, Keyword::Port | Keyword::PortIn | Keyword::PortOut) {
            let style = Style {
                line_thickness: 1.5,
                ..style
            };
            let square = rect(0., 0., (PORT_SIZE, PORT_SIZE), paint(&style));
            return Ok(Figure::boxed(
                Block::space(PORT_SIZE, PORT_SIZE).with([square]),
            ));
        }
        if let Some(icon) = symbols::draw_icon(symbol, variant, &style) {
            let above = self
                .draw_stereotypes(entity, symbol_names(symbol))?
                .padded_beside(1.)
                .measured();
            let below = self.draw_symbol_title(entity, symbol)?;
            let is_interface = matches!(symbol, Keyword::Circle | Keyword::Interface);
            return Ok(if is_interface {
                label_icon(icon, above, below)
            } else {
                Figure::boxed(Block::stack(vec![above, icon, below], Alignment::Center))
            });
        }
        if matches!(symbol, Keyword::Package | Keyword::Namespace) {
            return self.draw_package(entity, symbol);
        }
        let text = self.draw_symbol_text(entity, symbol)?;
        if matches!(symbol, Keyword::Usecase | Keyword::BusinessUsecase) {
            return Ok(draw_usecase(text, symbol, &style));
        }
        if symbol == Keyword::Person {
            return Ok(Figure::boxed(symbols::draw_person(text, &style)));
        }
        let width = text.width.max(if symbol == Keyword::Folder {
            TAB_WIDTH
        } else {
            0.
        });
        let text = text.aligned(width, Alignment::Left);
        let sides = if symbol == Keyword::Hexagon {
            text.width / 2.
        } else {
            0.
        };
        let [top, right, bottom, left] = symbols::margin(symbol, variant);
        let raise = if symbol == Keyword::Collections {
            COLLECTION_STEP / 2.
        } else {
            0.
        };
        let margins = [top - raise, right + raise, bottom + raise, left - raise];
        let block = text.padded(sides, 0.).framed(margins);
        let size = (block.width, block.height);
        let tab =
            (symbol == Keyword::Folder).then(|| symbols::Tab::around(symbols::EMPTY_TITLE, size.0));
        let outline = match symbol {
            Keyword::Node => Outline::Box(size.0),
            Keyword::Database => Outline::Cylinder(size.0),
            _ => Outline::Sides(0., size.0),
        };
        let block = block
            .ruled_in(outline)
            .over(symbols::draw(symbol, variant, (size, &style)));
        Ok(Figure {
            tab,
            ..Figure::boxed(block)
        })
    }

    /// PlantUML draws the outline in the style of the title, so `skinparam titleBorderRoundCorner` counts too.
    pub fn symbol_style(&self, entity: &Entity, symbol: Keyword) -> Style {
        let names = [symbol_names(symbol), &["title"]].concat();
        Dress::read(&entity.colors, &entity.outlines).wear(self.style(&names, entity))
    }

    /// The stereotypes, name and text of an element.
    pub fn draw_symbol_text(&mut self, entity: &Entity, symbol: Keyword) -> Drawn<Block> {
        let stereotypes = self
            .draw_stereotypes(entity, symbol_names(symbol))?
            .padded_beside(1.);
        let side = self
            .style(&[symbol_names(symbol), &["stereotype"]].concat(), entity)
            .align;
        let title = self.draw_symbol_title(entity, symbol)?;
        Ok(Block::stack(vec![stereotypes, title], side))
    }

    /// A text of its own is no title.
    fn draw_symbol_title(&mut self, entity: &Entity, symbol: Keyword) -> Drawn<Block> {
        let style = self.text_style(entity, symbol);
        let lines = [vec![entity.title.clone()], entity.body.clone()].concat();
        // PlantUML drops the space in front of a line break, but not in notes.
        let text = trim_before_breaks(&lines.join("\n"));
        let minimum = style.minimum_width.unwrap_or(0.);
        let block = match text.trim().is_empty() {
            true => Block::default(),
            false => {
                self.typesetter
                    .set_body(&text, (&Manner::of(&style), &style), Content::Text)?
            }
        };
        let width = block.width.max(minimum);
        Ok(block.aligned(width, style.align))
    }

    fn text_style(&self, entity: &Entity, symbol: Keyword) -> Style {
        let names = symbol_names(symbol);
        let names = match entity.is_shown_by_name() {
            true => [names, &["title"]].concat(),
            false => names.to_vec(),
        };
        Dress::read(&entity.colors, &entity.outlines).wear(self.style(&names, entity))
    }

    /// A folder with its name in the tab, and any other text below.
    fn draw_package(&mut self, entity: &Entity, symbol: Keyword) -> Drawn<Figure> {
        let style = self.symbol_style(entity, symbol);
        let titled = self.style(&[symbol_names(symbol), &["title"]].concat(), entity);
        let dress = Dress::read(&entity.colors, &entity.outlines);
        let manner = Manner::of(&dress.wear(titled)).aligned(Alignment::Center);
        let name = self
            .typesetter
            .set(entity.short_name.as_str(), &manner)?
            .padded(6., 0.);
        let stereotypes = self
            .draw_stereotypes(entity, symbol_names(symbol))?
            .padded_beside(1.);
        let text = match entity.is_shown_by_name() {
            true => Block::space(style.minimum_width.unwrap_or(0.), 0.),
            false => self.draw_symbol_title(entity, symbol)?,
        };
        let text = Block::stack(vec![stereotypes, text], Alignment::Center);
        let tab = (name.width, name.height);
        let [top, right, bottom, left] = PACKAGE_MARGIN;
        let size = (
            tab.0.max(text.width) + left + right,
            tab.1 + text.height + top + bottom,
        );
        let block = Block::space(size.0, size.1)
            .with(symbols::draw_folder(size, tab, &style))
            .with(name.at(4., 3.))
            .with(text.at(left, top + tab.1));
        let tab = Some(symbols::Tab::around(tab, size.0));
        Ok(Figure {
            tab,
            ..Figure::boxed(block)
        })
    }

    pub fn variant(&self, symbol: Keyword) -> Variant {
        let look = self.typesetter.look;
        let parameter = match symbol {
            Keyword::Component => look.parameter("componentstyle"),
            Keyword::Actor | Keyword::BusinessActor => look.parameter("actorstyle"),
            _ => None,
        };
        match parameter.map(str::to_ascii_lowercase).as_deref() {
            Some("uml1") => Variant::Tabbed,
            Some("rectangle") => Variant::Plain,
            Some("awesome") => Variant::Bust,
            Some("hollow") => Variant::Hollow,
            _ => Variant::Usual,
        }
    }
}

/// How style sheets call an element.
pub(in crate::graphs) fn symbol_names(symbol: Keyword) -> &'static [&'static str] {
    match symbol {
        Keyword::Actor => &["actor"],
        Keyword::BusinessActor => &["actor", "business"],
        Keyword::Usecase => &["usecase"],
        Keyword::BusinessUsecase => &["usecase", "business"],
        Keyword::Person => &["person"],
        Keyword::Artifact => &["artifact"],
        Keyword::Folder => &["folder"],
        Keyword::Card => &["card"],
        Keyword::File => &["file"],
        Keyword::Rectangle => &["rectangle"],
        Keyword::Archimate => &["archimate", "rectangle"],
        Keyword::Hexagon => &["hexagon"],
        Keyword::Label => &["label"],
        Keyword::Node => &["node"],
        Keyword::Cloud => &["cloud"],
        Keyword::Action => &["action"],
        Keyword::Process => &["process"],
        Keyword::Database => &["database"],
        Keyword::Queue => &["queue"],
        Keyword::Stack => &["stack"],
        Keyword::Storage => &["storage"],
        Keyword::Agent => &["agent"],
        Keyword::Component => &["component"],
        Keyword::Boundary => &["boundary"],
        Keyword::Control => &["control"],
        Keyword::Entity | Keyword::Domain => &["entity"],
        Keyword::Collections => &["collections"],
        Keyword::Circle | Keyword::Interface => &["interface"],
        Keyword::Port | Keyword::PortIn | Keyword::PortOut => &["port"],
        Keyword::Frame => &["frame"],
        Keyword::Package | Keyword::Namespace => &["package"],
        _ => &["rectangle"],
    }
}

/// Between an icon and its texts.
const ICON_SPACE: f64 = 8.;

/// Keeps the icon in the middle of the figure, so that links meet at it, between its texts.
fn label_icon(icon: Block, above: Block, below: Block) -> Figure {
    let margin = above.height.max(below.height);
    let room = if margin > 0. { margin + ICON_SPACE } else { 0. };
    let core = Size::new(icon.width, icon.height);
    let beside = (above.width.max(below.width) - icon.width).max(1.) / 2.;
    let over = margin.max(1.);
    let shield = Shield {
        left: beside,
        right: beside,
        top: over,
        bottom: over,
    };
    let width = icon.width.max(above.width).max(below.width);
    let (above_top, below_top) = (
        room - ICON_SPACE - above.height,
        room + icon.height + ICON_SPACE,
    );
    let place = |block: &Block| (width - block.width) / 2.;
    let (above_left, below_left) = (place(&above), place(&below));
    let icon_left = place(&icon);
    let block = Block::space(width, icon.height + 2. * room)
        .with(above.at(above_left, above_top))
        .with(icon.at(icon_left, room))
        .with(below.at(below_left, below_top));
    Figure {
        core: Some(core),
        shield,
        ..Figure::boxed(block)
    }
}

fn trim_before_breaks(text: &str) -> String {
    let mut parts: Vec<_> = text.split("\\n").collect();
    if let Some((_, before)) = parts.split_last_mut() {
        before
            .iter_mut()
            .for_each(|part| *part = part.trim_end_matches(' '));
    }
    parts.join("\\n")
}

/// The size of the smallest ellipse of the text's proportions around it, and the corner of the text in it.
pub(crate) fn enclose_text(text: &Block) -> ((f64, f64), (f64, f64)) {
    let ratio = (text.height / text.width.max(1.)).clamp(0.2, 0.8);
    let circle = enclose(&find_corners(text, ratio));
    let size = (2. * circle.radius + 6., 2. * circle.radius * ratio + 6.);
    let corner = (
        size.0 / 2. - circle.centre.x,
        size.1 / 2. - circle.centre.y * ratio - 2.,
    );
    (size, corner)
}

/// Room for the slash of a business use case: the ellipse goes around it as well.
fn widen(text: Block) -> Block {
    let text = text.padded(BUSINESS_MARGIN, 0.);
    let room = rect(0., 0., (text.width, text.height), Painted::default());
    text.with([room])
}

fn draw_usecase(text: Block, symbol: Keyword, style: &Style) -> Figure {
    let is_business = symbol == Keyword::BusinessUsecase;
    let text = if is_business { widen(text) } else { text };
    let (size, (left, top)) = enclose_text(&text);
    let slash = is_business.then(|| symbols::draw_slash(size, style));
    let text = text
        .framed([top, 0., 0., left])
        .ruled_in(Outline::Ellipse(size.0, size.1));
    let block = Block {
        width: size.0,
        height: size.1,
        ..text
    }
    .over(
        symbols::draw(symbol, Variant::Usual, (size, style))
            .into_iter()
            .chain(slash),
    );
    Figure::boxed(block)
}

/// The corners of what is in `text`, with the ellipse stretched to a circle.
fn find_corners(text: &Block, ratio: f64) -> Vec<Point> {
    let mut corners = Vec::new();
    for shape in &text.shapes {
        let bounds = match shape {
            Shape::Text(run) => {
                let height = run.metrics.ascent + run.metrics.descent;
                let corner = Point::new(run.origin.x, run.origin.y - height + 1.5);
                Some(Rect::new(corner, run.metrics.advance, height))
            }
            Shape::Path(path) if path.style.fill.is_none() && path.style.stroke.is_some() => None,
            shape => shape.bounds(),
        };
        let Some(bounds) = bounds else { continue };
        let is_whole = matches!(shape, Shape::Text(_) | Shape::Image(_));
        let sides = [bounds.x, bounds.right()];
        for (index, x) in sides.into_iter().enumerate() {
            let ends = [bounds.y, bounds.bottom()].into_iter().enumerate();
            // Of other shapes only two corners count.
            let ends = ends.filter(|(end, _)| is_whole || *end == index);
            corners.extend(ends.map(|(_, y)| Point::new(x, y / ratio)));
        }
    }
    corners
}
