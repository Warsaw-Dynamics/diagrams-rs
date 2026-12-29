//! Activities of the old syntax. Geometry follows PlantUML MIT EntityImageActivity.
//! Copyright 2009-2024 Arnaud Roques.
use super::{Artist, Drawn, Figure};
use crate::graphs::{
    block::{closed, rounded},
    look::{Dress, paint},
    model::Entity,
    typeset::Manner,
};
use crate::style::sheet::Style;

const MARGIN: f64 = 10.;
/// What the corners of dot's octagon take of each side.
const CUT: f64 = 1. - std::f64::consts::FRAC_1_SQRT_2;

impl Artist<'_, '_> {
    pub(super) fn draw_activity(&mut self, entity: &Entity) -> Drawn<Figure> {
        let dress = Dress::read(&entity.colors, &entity.outlines);
        let style = dress.wear(self.style(&["activity"], entity));
        let block = self.typesetter.set(&entity.title, &Manner::of(&style))?;
        let block = block.padded(MARGIN, MARGIN);
        let size = (block.width, block.height);
        let shape = self.typesetter.look.parameter("activityshape");
        if shape.is_some_and(|shape| shape.eq_ignore_ascii_case("octagon")) {
            let corners = cut_corners(size);
            let style = Style {
                line_thickness: 1.5,
                ..style
            };
            let frame = closed(&corners, paint(&style));
            return Ok(Figure::boxed(block.over([frame])));
        }
        let frame = rounded((0., 0.), size, (style.round_corner / 2., paint(&style)));
        Ok(Figure::boxed(block.over([frame])))
    }
}

fn cut_corners((width, height): (f64, f64)) -> [(f64, f64); 8] {
    let (across, down) = (width * CUT, height * CUT);
    [
        (across, 0.),
        (width - across, 0.),
        (width, down),
        (width, height - down),
        (width - across, height),
        (across, height),
        (0., height - down),
        (0., down),
    ]
}
