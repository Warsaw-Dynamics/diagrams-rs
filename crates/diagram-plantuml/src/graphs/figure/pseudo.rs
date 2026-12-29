//! Starts, ends, bars, choices, lollipops and the points on the border of a state.
//! Geometry follows PlantUML MIT CircleStart, CircleEnd, EntityImageBranch, EntityImageSynchroBar,
//! EntityImagePseudoState and EntityImageLollipopInterface. Copyright 2009-2024 Arnaud Roques.
use super::{Artist, Drawn, Figure};
use crate::{
    graphs::{
        block::{Block, circle, closed, line, rect},
        look::{Dress, paint, trace},
        model::{Entity, Kind},
        svek::plan::Size,
        symbols::{self, Variant},
        syntax::{Flow, Keyword},
        typeset::Manner,
    },
    scene::{Point, Style as Painted},
    style::{setting::Alignment, sheet::Style},
};

impl Artist<'_, '_> {
    pub(super) fn draw_pseudo(&mut self, entity: &Entity) -> Drawn<Figure> {
        let dress = Dress::read(&entity.colors, &entity.outlines);
        let style = |names: &[&str]| dress.wear(self.style(names, entity));
        let figure = match entity.kind {
            Kind::Start => {
                let ball = circle(
                    Point::new(10., 10.),
                    10.,
                    paint(&style(&["circle", "start"])),
                );
                Figure::boxed(Block::space(20., 20.).with([ball]))
            }
            Kind::End => draw_end(&style(&["circle", "end"])),
            Kind::Bar => {
                let bar = Painted {
                    stroke: None,
                    ..paint(&dress.wear(self.typesetter.look.style(
                        &["activityDiagram", "activityBar"],
                        &entity.style_stereotypes(),
                    )))
                };
                let size = match self.flow {
                    Flow::Right => (8., 80.),
                    Flow::Down => (80., 8.),
                };
                Figure::boxed(Block::space(size.0, size.1).with([rect(0., 0., size, bar)]))
            }
            Kind::Choice => {
                let corners = [(12., 0.), (24., 12.), (12., 24.), (0., 12.)];
                let diamond = closed(&corners, paint(&style(&["diamond"])));
                Figure::boxed(Block::space(24., 24.).with([diamond]))
            }
            Kind::History | Kind::DeepHistory => {
                let style = style(&["state"]);
                return self.draw_history(entity.kind, &style);
            }
            Kind::EntryPoint
            | Kind::ExitPoint
            | Kind::Pin
            | Kind::OutputPin
            | Kind::Expansion
            | Kind::ExpansionOutput => {
                let style = style(&["state"]);
                return self.draw_border_point(entity, &style);
            }
            Kind::Lollipop => {
                let style = Style {
                    line_thickness: 1.5,
                    ..style(&["circle"])
                };
                return self.draw_lollipop(entity, &style);
            }
            Kind::SdlReceive => {
                let style = style(&["state"]);
                return self.draw_signal(entity, &style);
            }
            Kind::Junction => {
                let ball = circle(
                    Point::new(2., 2.),
                    2.,
                    Painted::inked(style(&["arrow"]).line_color),
                );
                Figure::boxed(Block::space(4., 4.).with([ball]))
            }
            _ => Figure::boxed(Block::space(10., 10.)),
        };
        Ok(figure)
    }

    /// A small circle with its name below, which takes no room in the layout.
    fn draw_lollipop(&mut self, entity: &Entity, style: &Style) -> Drawn<Figure> {
        const SIZE: f64 = 10.;
        let middle = SIZE / 2.;
        let ball = circle(Point::new(middle, middle), middle, paint(style));
        let name = self
            .typesetter
            .set(&entity.title, &Manner::of(style).aligned(Alignment::Center))?;
        let left = middle - name.width / 2.;
        Ok(Figure::boxed(
            Block::space(SIZE, SIZE)
                .with([ball])
                .with(name.at(left, SIZE)),
        ))
    }

    fn draw_history(&mut self, kind: Kind, style: &Style) -> Drawn<Figure> {
        let ball = circle(Point::new(11., 11.), 11., paint(style));
        let text = if kind == Kind::DeepHistory { "H*" } else { "H" };
        let text = self.typesetter.set(text, &Manner::of(style))?;
        let (left, top) = (11. - text.width / 2., 11. - text.height / 2.);
        Ok(Figure::boxed(
            Block::space(22., 22.).with([ball]).with(text.at(left, top)),
        ))
    }

    /// The mark in the middle of room for its name, which is drawn once the point has a place.
    fn draw_border_point(&mut self, entity: &Entity, style: &Style) -> Drawn<Figure> {
        let centre = Point::new(6., 6.);
        let style = &Style {
            line_thickness: 1.5,
            ..style.clone()
        };
        let ball = circle(centre, 6., paint(style));
        let mark = match entity.kind {
            Kind::ExitPoint => {
                // The cross is half a pixel off the middle of the circle.
                let reach = 5.5 * std::f64::consts::FRAC_1_SQRT_2;
                let (low, high) = (6.5 - reach, 6.5 + reach);
                let cross = [((low, low), (high, high)), ((high, low), (low, high))];
                let cross = cross.map(|(from, to)| line(from, to, trace(style)));
                Block::space(12., 12.).with([ball]).with(cross)
            }
            Kind::Pin | Kind::OutputPin => {
                Block::space(12., 12.).with([rect(0., 0., (12., 12.), paint(style))])
            }
            Kind::Expansion | Kind::ExpansionOutput => {
                let rules = [12., 24., 36.].map(|x| line((x, 0.), (x, 12.), trace(style)));
                Block::space(48., 12.)
                    .with([rect(0., 0., (48., 12.), paint(style))])
                    .with(rules)
            }
            _ => Block::space(12., 12.).with([ball]),
        };
        let name = self.draw_border_name(entity)?;
        Ok(keep_room(mark, &name))
    }

    /// The name of a point on the border of a state.
    pub fn draw_border_name(&mut self, entity: &Entity) -> Drawn<Block> {
        let dress = Dress::read(&entity.colors, &entity.outlines);
        let style = dress.wear(self.style(&["state"], entity));
        self.typesetter.set(
            &entity.title,
            &Manner::of(&style).aligned(Alignment::Center),
        )
    }

    fn draw_signal(&mut self, entity: &Entity, style: &Style) -> Drawn<Figure> {
        let text = self
            .typesetter
            .set(&entity.title, &Manner::of(style).aligned(Alignment::Center))?;
        let margin = symbols::margin(Keyword::Frame, Variant::Usual);
        let block = text.padded(6., 0.).framed(margin);
        let size = (block.width, block.height);
        let frame = symbols::draw(Keyword::Frame, Variant::Usual, (size, style));
        Ok(Figure::boxed(block.over(frame)))
    }
}

fn draw_end(style: &Style) -> Figure {
    let centre = Point::new(11., 11.);
    let ring = circle(centre, 11., trace(style));
    let ball = circle(
        centre,
        6.,
        paint(&Style {
            line_thickness: 1.,
            ..style.clone()
        }),
    );
    Figure::boxed(Block::space(22., 22.).with([ring, ball]))
}

/// The same room above and below, so that the middle of the figure is the middle of the mark.
fn keep_room(mark: Block, name: &Block) -> Figure {
    let width = mark.width.max(name.width);
    let height = mark.height + 2. * name.height;
    let (left, top) = ((width - mark.width) / 2., name.height);
    let core = Size::new(mark.width, mark.height);
    let block = Block::space(width, height).with(mark.at(left, top));
    Figure {
        core: Some(core),
        ..Figure::boxed(block)
    }
}
