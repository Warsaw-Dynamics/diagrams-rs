//! Redraws the shapes of a finished picture as if by hand.
//! Translated from PlantUML MIT klimt/drawing/hand/UGraphicHandwritten. Copyright 2009-2024 Arnaud Roques. Original author: Adrian Vogt.
mod curve;
mod hand;

use super::{
    budget::Budget,
    display::{draw_rule, resolve_shape},
    sketch::{Element, Scene, Shape},
    source::Wrapper,
    style::Preamble,
    text::{Label, MeasuredLine, MeasuredRun},
};
use crate::{
    RenderError,
    scene::{Path, Point, Segment, Shape as Drawn},
};
use hand::{Hand, Lines, Random, list_ends};

/// How the folded corner of a note is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Folds {
    /// By the hand that has drawn the sheet.
    Continued,
    /// Like that but for notes that are elements, which `EntityImageNote` draws through a stencil.
    ContinuedOutsideElements,
    /// As a shape of its own.
    Anew,
}

/// Whether the document asks for this look.
pub(super) fn is_wanted(preamble: &Preamble, wrapper: Wrapper) -> bool {
    let option = preamble
        .options
        .iter()
        .rfind(|(name, _)| name == "handwritten");
    // A list of files has no parameters.
    let parameter = preamble
        .parameters
        .get("handwritten")
        .filter(|_| wrapper != Wrapper::Files);
    let values = [option.map(|(_, value)| value), parameter];
    values
        .into_iter()
        .flatten()
        .any(|value| value.trim().eq_ignore_ascii_case("true"))
}

/// The picture with all shapes but the letters drawn by hand; nothing changes its place.
pub(super) fn redraw(
    scene: Scene,
    folds: Folds,
    budget: &mut Budget,
) -> Result<Scene, RenderError> {
    let elements = scene
        .elements
        .into_iter()
        .map(|element| redraw_element(element, folds, budget));
    Ok(Scene {
        elements: elements.collect::<Result<_, _>>()?,
        ..scene
    })
}

fn redraw_element(
    element: Element,
    folds: Folds,
    budget: &mut Budget,
) -> Result<Element, RenderError> {
    let mut shapes = Vec::with_capacity(element.shapes.len());
    let mut random = Random::new();
    let mut sheet = None;
    for shape in element.shapes {
        let shape = match shape {
            Shape::Text(at, label) => {
                let (rules, label) = redraw_label(at, &label, budget)?;
                shapes.extend(rules.into_iter().map(Shape::Drawn));
                shapes.push(Shape::Text(at, label));
                continue;
            }
            shape => resolve_shape(shape),
        };
        for shape in shape {
            if sheet
                .as_ref()
                .is_some_and(|circle| is_letter(circle, &shape))
            {
                shapes.push(Shape::Drawn(shape));
                continue;
            }
            // The original starts its random numbers again for nearly every shape.
            if !is_fold(sheet.as_ref(), &shape, (folds, element.kind)) {
                random = Random::new();
            }
            let mut hand = Hand {
                random,
                budget,
                lines: Lines::of_kind(element.kind),
            };
            shapes.push(Shape::Drawn(hand.trace(&shape)?));
            random = hand.random;
            sheet = Some(shape);
        }
    }
    Ok(Element { shapes, ..element })
}

/// Whether `shape` is the outline of the letter in `circle`, which is text in the original.
fn is_letter(circle: &Drawn, shape: &Drawn) -> bool {
    let (Drawn::Ellipse { bounds, .. }, Drawn::Path(letter)) = (circle, shape) else {
        return false;
    };
    let is_inside = |point: Point| {
        let across = (bounds.x..=bounds.x + bounds.width).contains(&point.x);
        across && (bounds.y..=bounds.y + bounds.height).contains(&point.y)
    };
    let ends = letter.segments.iter().filter_map(Segment::end);
    letter.style.stroke.is_none() && ends.into_iter().all(is_inside)
}

/// Whether `shape` is the folded corner of the note `sheet`, drawn by the same hand.
fn is_fold(sheet: Option<&Drawn>, shape: &Drawn, (folds, kind): (Folds, &str)) -> bool {
    /// Of a fold with a round corner.
    const MOST: usize = 7;
    let (Some(Drawn::Path(sheet)), Drawn::Path(fold)) = (sheet, shape) else {
        return false;
    };
    let is_same_hand = match folds {
        Folds::Continued => true,
        Folds::ContinuedOutsideElements => kind != "note",
        Folds::Anew => false,
    };
    let sides = fold
        .segments
        .strip_suffix(&[Segment::Close])
        .unwrap_or(&fold.segments);
    let [Segment::MoveTo(start), .., Segment::LineTo(end)] = *sides else {
        return false;
    };
    is_same_hand
        && start == end
        && sides.len() <= MOST
        && sheet.segments.contains(&Segment::LineTo(start))
}

/// The rules of a label, and the label with its pictures redrawn and without rules.
fn redraw_label(
    at: Point,
    label: &Label,
    budget: &mut Budget,
) -> Result<(Vec<Drawn>, Label), RenderError> {
    let is_plain =
        |line: &MeasuredLine| line.rule.is_none() && line.runs.iter().all(|run| run.art.is_none());
    if label.lines.iter().all(is_plain) {
        return Ok((Vec::new(), label.clone()));
    }
    let mut rules = Vec::new();
    let mut lines = Vec::with_capacity(label.lines.len());
    let mut top = at.y;
    for line in label.lines.iter() {
        for rule in line
            .rule
            .iter()
            .flat_map(|rule| draw_rule(rule, line, Point { x: at.x, y: top }))
        {
            rules.push(redraw_shape(&rule, budget)?);
        }
        top += line.height;
        let runs = line.runs.iter().map(|run| redraw_run(run, budget));
        lines.push(MeasuredLine {
            runs: runs.collect::<Result<_, _>>()?,
            ..line.clone()
        });
    }
    Ok((
        rules,
        Label {
            lines: lines.into(),
            ..label.clone()
        },
    ))
}

fn redraw_run(run: &MeasuredRun, budget: &mut Budget) -> Result<MeasuredRun, RenderError> {
    let Some(art) = &run.art else {
        return Ok(run.clone());
    };
    let art = art.iter().map(|shape| match is_raster(shape) {
        true => Ok(shape.clone()),
        false => redraw_shape(shape, budget),
    });
    let art = art.collect::<Result<_, _>>()?;
    let mut redrawn = run.clone();
    redrawn.art = Some(art);
    Ok(redrawn)
}

fn redraw_shape(shape: &Drawn, budget: &mut Budget) -> Result<Drawn, RenderError> {
    let is_grid = matches!(shape, Drawn::Path(Path { style, .. }) if style.fill.is_none());
    let lines = if is_grid {
        Lines::Separate
    } else {
        Lines::Joined
    };
    Hand {
        random: Random::new(),
        budget,
        lines,
    }
    .trace(shape)
}

/// Whether it is a sprite, whose dots ours joins to a path. The original leaves pictures as they are.
fn is_raster(shape: &Drawn) -> bool {
    let Drawn::Path(path) = shape else {
        return false;
    };
    let is_upright = |((from, to), segment): ((Point, Point), &Segment)| match segment {
        Segment::LineTo(_) => from.x == to.x || from.y == to.y,
        Segment::CubicTo { .. } => false,
        Segment::MoveTo(_) | Segment::Close => true,
    };
    let count = path
        .segments
        .iter()
        .filter(|segment| matches!(segment, Segment::MoveTo(_)))
        .count();
    count > 1
        && path.style.stroke.is_none()
        && list_ends(&path.segments)
            .into_iter()
            .zip(&path.segments)
            .all(is_upright)
}
