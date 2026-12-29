//! Takes the space out that nothing uses, first from left to right and then from top to bottom.
//! Translated from PlantUML MIT klimt/compress/SlotFinder, SlotSet, CompressionTransform, UGraphicCompressOnXorY. Copyright 2009-2024 Arnaud Roques.
use super::canvas::{Drawn, Grip, Ink, Made, Mark};
use crate::{
    budget::Budget,
    klimt::Limits,
    scene::{self as display, Point, Rect, RectShape},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Axis {
    X,
    Y,
}

impl Axis {
    fn ends(self, bounds: Rect) -> (f64, f64) {
        match self {
            Self::X => (bounds.x, bounds.right()),
            Self::Y => (bounds.y, bounds.bottom()),
        }
    }
}

pub(super) fn squeeze(drawn: Vec<Drawn>, axis: Axis, budget: &mut Budget) -> Made<Vec<Drawn>> {
    let mut slots = Vec::new();
    for (_, mark) in &drawn {
        budget.charge(1)?;
        slots.extend(list_slots(mark, axis));
    }
    let gaps = Gaps::between(slots);
    budget.charge(drawn.len() * (1 + gaps.0.len() / 16))?;
    let moved = drawn.into_iter().flat_map(|(owner, mark)| {
        let marks = gaps.squeeze_mark(mark, axis);
        marks.into_iter().map(move |mark| (owner.clone(), mark))
    });
    Ok(moved.collect())
}

/// The room that a mark keeps for itself.
fn list_slots(mark: &Mark, axis: Axis) -> Vec<(f64, f64)> {
    const END: f64 = 2.;
    let is_loose = match mark.grip {
        Grip::Firm => false,
        Grip::Bar | Grip::Head => axis == Axis::X,
        Grip::Backdrop => true,
        Grip::Loose | Grip::Ghost => return Vec::new(),
    };
    let slots = match (&mark.ink, is_loose) {
        (Ink::Shape(display::Shape::Rect(rect)), true) => {
            let (start, end) = axis.ends(rect.bounds);
            vec![(start, start + END), (end - END, end)]
        }
        (_, true) | (Ink::Line(..) | Ink::Title(..), _) => Vec::new(),
        (
            Ink::Shape(
                display::Shape::Rect(RectShape { bounds, .. })
                | display::Shape::Ellipse { bounds, .. },
            ),
            _,
        )
        | (Ink::Space(bounds), _) => vec![axis.ends(*bounds)],
        (Ink::Shape(display::Shape::Path(path)) | Ink::Path(path), _) => path
            .bounds()
            .map(|bounds| axis.ends(bounds))
            .into_iter()
            .collect(),
        (Ink::Shape(_), _) => vec![find_ends(mark.find_limits(), axis)],
    };
    slots
        .into_iter()
        .filter(|(start, end)| start < end)
        .collect()
}

fn find_ends(limits: Limits, axis: Axis) -> (f64, f64) {
    match axis {
        Axis::X => (limits.min_x, limits.max_x),
        Axis::Y => (limits.min_y, limits.max_y),
    }
}

/// What is left out, in order.
struct Gaps(Vec<(f64, f64)>);

impl Gaps {
    fn between(mut slots: Vec<(f64, f64)>) -> Self {
        const KEPT: f64 = 5.;
        slots.sort_by(|one, other| one.0.total_cmp(&other.0));
        let mut gaps = Vec::new();
        let mut reached = f64::INFINITY;
        for (start, end) in slots {
            if start - reached > 2. * KEPT {
                gaps.push((reached + KEPT, start - KEPT));
            }
            reached = if reached == f64::INFINITY {
                end
            } else {
                reached.max(end)
            };
        }
        Self(gaps)
    }

    fn place(&self, value: f64) -> f64 {
        let before = self.0.iter().take_while(|(start, _)| *start <= value);
        value
            - before.fold(0., |sum, (start, end)| {
                sum + if value > *end {
                    end - start
                } else {
                    value - start
                }
            })
    }

    fn move_point(&self, point: Point, axis: Axis) -> Point {
        match axis {
            Axis::X => Point::new(self.place(point.x), point.y),
            Axis::Y => Point::new(point.x, self.place(point.y)),
        }
    }

    fn squeeze_mark(&self, mark: Mark, axis: Axis) -> Vec<Mark> {
        let anchor = self.move_point(mark.anchor, axis);
        match mark.ink {
            Ink::Shape(display::Shape::Rect(rect)) => {
                let bounds = self.squeeze_bounds(rect.bounds, axis);
                let ink = Ink::Shape(display::Shape::Rect(RectShape { bounds, ..rect }));
                vec![Mark {
                    ink,
                    anchor,
                    grip: mark.grip,
                }]
            }
            Ink::Line(ends, stroke) => {
                let [from, to] = ends.map(|end| self.move_point(end, axis));
                let ends = if from.y > to.y {
                    [to, from]
                } else {
                    [from, to]
                };
                vec![Mark::line(ends[0], ends[1], stroke)]
            }
            Ink::Title(label, width) if axis == Axis::X => {
                let room = self.place(mark.anchor.x + width) - anchor.x;
                Mark::list_text(
                    Point::new(anchor.x + (room - label.width) / 2., anchor.y),
                    &label,
                )
            }
            _ => {
                let by = Point::new(anchor.x - mark.anchor.x, anchor.y - mark.anchor.y);
                vec![mark.translated(by)]
            }
        }
    }

    fn squeeze_bounds(&self, bounds: Rect, axis: Axis) -> Rect {
        let (start, end) = axis.ends(bounds);
        let start = self.place(start);
        let length = self.place(end) - start;
        match axis {
            Axis::X => Rect {
                x: start,
                width: length,
                ..bounds
            },
            Axis::Y => Rect {
                y: start,
                height: length,
                ..bounds
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_five_pixels_on_both_sides_of_a_gap() {
        // given
        let gaps = Gaps::between(vec![(0., 10.), (50., 60.), (8., 20.), (70., 80.)]);
        // when
        let places = [0., 20., 25., 40., 50., 70.].map(|place| gaps.place(place));
        // then
        assert_eq!(places, [0., 20., 25., 25., 30., 50.]);
    }
}
