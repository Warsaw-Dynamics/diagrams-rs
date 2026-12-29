//! Activity diagrams: steps become tiles, lanes spread them, and unused space is taken out.
//! Translated from PlantUML MIT activitydiagram3/ActivityDiagram3, activitydiagram3/Recentred. Copyright 2009-2024 Arnaud Roques.
mod branches;
mod canvas;
mod chain;
mod lanes;
mod loops;
mod maker;
pub(super) mod model;
mod nodes;
mod notes;
mod outline;
mod parallel;
mod repeat;
mod snake;
mod squeeze;
mod switch;
mod tile;
mod worm;

use super::{
    klimt::Limits,
    sketch::{Element, Frame, Scene, Shape},
    text::Context,
};
use crate::{RenderError, scene::Point};
use canvas::{Canvas, Drawn, Owner, Pass};
use lanes::Columns;
use maker::Maker;
use model::Activity;
use squeeze::{Axis, squeeze};
use std::rc::Rc;

pub(super) fn layout(model: &Activity, context: &mut Context<'_>) -> Result<Scene, RenderError> {
    let mut maker = Maker::new(context);
    let tile = maker.make_block(&model.root)?;
    let look = maker.find_arrow_look();
    let mut canvas = Canvas::new(&look);
    match model.lanes.len() > 1 {
        true => {
            let columns = Columns::measure(&model.lanes, &tile, (&mut canvas, context))?;
            columns.draw(&tile, (&mut canvas, context))?;
        }
        false => {
            canvas.draw_tile((&tile, Point::default()), Pass::Everything, context.budget)?;
            canvas.flush(context.budget)?;
        }
    }
    let drawn = squeeze(canvas.drawn, Axis::X, context.budget)?;
    let drawn = squeeze(drawn, Axis::Y, context.budget)?;
    let mut scene = recenter(drawn, context)?;
    scene.warnings = model.warnings.clone();
    Ok(scene)
}

/// Five pixels before the drawing and ten after it.
fn recenter(drawn: Vec<Drawn>, context: &mut Context<'_>) -> Result<Scene, RenderError> {
    let limits = drawn.iter().fold(Limits::NONE, |limits, (_, mark)| {
        limits.union(mark.find_limits())
    });
    let limits = limits.or_zero();
    let by = Point::new(5. - limits.min_x, 5. - limits.min_y);
    let mut scene = Scene::new();
    scene.frame = Some(Frame::new(limits.width() + 15., limits.height() + 15., 10.));
    let mut open: Option<(Rc<Owner>, Element)> = None;
    for (owner, mark) in drawn {
        context.budget.charge(1)?;
        let is_new = open
            .as_ref()
            .is_none_or(|(last, _)| !Rc::ptr_eq(last, &owner));
        if is_new {
            push(&mut scene, open.take(), context)?;
            let id = format!("a{}", scene.elements.len());
            let element = Element {
                name: owner.name.clone(),
                link: owner.link.clone(),
                ..Element::new(id, owner.kind)
            };
            open = Some((owner, element));
        }
        if let (Some((_, element)), Some(shape)) = (&mut open, mark.translated(by).into_shape()) {
            element.shapes.push(Shape::Drawn(shape));
        }
    }
    push(&mut scene, open, context)?;
    Ok(scene)
}

fn push(
    scene: &mut Scene,
    open: Option<(Rc<Owner>, Element)>,
    context: &mut Context<'_>,
) -> Result<(), RenderError> {
    match open {
        Some((_, element)) if !element.shapes.is_empty() => scene.push(element, context.budget),
        _ => Ok(()),
    }
}
