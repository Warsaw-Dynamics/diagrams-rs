//! Places along one axis that are tied by "at least so much further than", and pushed apart until all ties hold.
//! Translated from PlantUML MIT real/*.
//! Copyright 2009-2024 Arnaud Roques.
use crate::{RenderError, budget::Budget};
use std::cell::Cell;

/// A place on an [`Axis`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Real(usize);

/// A distance that may still grow after places were derived from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Margin(usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Before,
    After,
}

#[derive(Debug)]
enum Node {
    Free(f64),
    Shifted(Real, f64),
    /// As far from another place as a margin says when it is read.
    Beside(Real, Margin, Way),
    Middle(Real, Real),
    /// The value found first is kept, as in the original.
    Least(Vec<Real>, Cell<Option<f64>>),
    Most(Vec<Real>, Cell<Option<f64>>),
}

#[derive(Clone, Copy, Debug)]
struct Force {
    fixed: Real,
    moving: Real,
    least: f64,
}

#[derive(Debug, Default)]
pub(super) struct Axis {
    nodes: Vec<Node>,
    margins: Vec<f64>,
    forces: Vec<Force>,
}

impl Axis {
    fn add(&mut self, node: Node) -> Real {
        self.nodes.push(node);
        Real(self.nodes.len() - 1)
    }

    pub fn origin(&mut self) -> Real {
        self.add(Node::Free(0.))
    }

    pub fn value(&self, real: Real) -> f64 {
        match &self.nodes[real.0] {
            Node::Free(value) => *value,
            Node::Shifted(base, by) => self.value(*base) + by,
            Node::Beside(base, margin, way) => self.value(*base) + self.offset(*margin, *way),
            Node::Middle(first, last) => (self.value(*first) + self.value(*last)) / 2.,
            Node::Least(places, known) => self.keep(known, || {
                places
                    .iter()
                    .map(|place| self.value(*place))
                    .fold(f64::INFINITY, f64::min)
            }),
            Node::Most(places, known) => self.keep(known, || {
                places
                    .iter()
                    .map(|place| self.value(*place))
                    .fold(f64::NEG_INFINITY, f64::max)
            }),
        }
    }

    fn keep(&self, known: &Cell<Option<f64>>, find: impl Fn() -> f64) -> f64 {
        let value = known.get().unwrap_or_else(find);
        known.set(Some(value));
        value
    }

    fn offset(&self, margin: Margin, way: Way) -> f64 {
        match way {
            Way::Before => -self.margins[margin.0],
            Way::After => self.margins[margin.0],
        }
    }

    pub fn margin(&mut self) -> Margin {
        self.margins.push(0.);
        Margin(self.margins.len() - 1)
    }

    pub fn margin_size(&self, margin: Margin) -> f64 {
        self.margins[margin.0]
    }

    pub fn widen(&mut self, margin: Margin, least: f64) {
        self.margins[margin.0] = self.margins[margin.0].max(least);
    }

    /// Always `by` further than `base`.
    pub fn shifted(&mut self, base: Real, by: f64) -> Real {
        match self.nodes[base.0] {
            Node::Shifted(inner, first) => self.add(Node::Shifted(inner, first + by)),
            _ => self.add(Node::Shifted(base, by)),
        }
    }

    pub fn beside(&mut self, base: Real, margin: Margin, way: Way) -> Real {
        self.add(Node::Beside(base, margin, way))
    }

    pub fn middle(&mut self, first: Real, last: Real) -> Real {
        self.add(Node::Middle(first, last))
    }

    pub fn least(&mut self, places: Vec<Real>) -> Real {
        self.add(Node::Least(places, Cell::new(None)))
    }

    pub fn most(&mut self, places: Vec<Real>) -> Real {
        self.add(Node::Most(places, Cell::new(None)))
    }

    /// A new place that others can push further than `least` away from `base`.
    pub fn after(&mut self, base: Real, least: f64) -> Real {
        if let Node::Shifted(inner, by) = self.nodes[base.0] {
            let moved = self.after(inner, least);
            return self.shifted(moved, by);
        }
        let moving = self.add(Node::Free(self.value(base) + least));
        self.forces.push(Force {
            fixed: base,
            moving,
            least,
        });
        moving
    }

    /// Keeps `real` from being before `other`.
    pub fn ensure_after(&mut self, real: Real, other: Real) {
        match &self.nodes[real.0] {
            Node::Free(_) | Node::Middle(..) => self.forces.push(Force {
                fixed: other,
                moving: real,
                least: 0.,
            }),
            Node::Shifted(base, by) => {
                let (base, by) = (*base, *by);
                let other = self.shifted(other, -by);
                self.ensure_after(base, other);
            }
            Node::Beside(base, margin, way) => {
                let (base, margin) = (*base, *margin);
                let back = if *way == Way::Before {
                    Way::After
                } else {
                    Way::Before
                };
                let other = self.beside(other, margin, back);
                self.ensure_after(base, other);
            }
            Node::Least(places, _) => {
                for place in places.clone() {
                    self.ensure_after(place, other);
                }
            }
            Node::Most(..) => {}
        }
    }

    fn shift(&mut self, real: Real, by: f64) {
        match &mut self.nodes[real.0] {
            Node::Free(value) => *value += by,
            Node::Shifted(base, _) | Node::Beside(base, ..) => {
                let base = *base;
                self.shift(base, by);
            }
            Node::Middle(first, last) => {
                let (first, last) = (*first, *last);
                self.shift(first, by / 2.);
                self.shift(last, by / 2.);
            }
            Node::Least(..) | Node::Most(..) => {}
        }
    }

    /// Moves what is too close, in the order in which the ties were made, until nothing is.
    pub fn settle(&mut self, budget: &mut Budget) -> Result<(), RenderError> {
        loop {
            budget.charge(self.forces.len() + 1)?;
            let mut is_settled = true;
            for index in 0..self.forces.len() {
                is_settled &= self.apply(self.forces[index]);
            }
            if is_settled {
                return Ok(());
            }
        }
    }

    /// Whether `force` had nothing to move.
    fn apply(&mut self, force: Force) -> bool {
        let (moving, fixed) = (self.value(force.moving), self.value(force.fixed));
        let lack = moving - fixed - force.least;
        let largest = moving.abs().max(fixed.abs());
        let tolerance = (1000. * (largest.next_up() - largest)).max(1e-6);
        if lack >= -tolerance {
            return true;
        }
        self.shift(force.moving, -lack);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RenderOptions;

    #[test]
    fn should_push_everything_behind_a_place_that_moves() {
        // given
        let mut axis = Axis::default();
        let origin = axis.origin();
        let first = axis.after(origin, 10.);
        let second = axis.after(first, 5.);
        let center = axis.middle(first, second);
        // when
        let wall = axis.shifted(origin, 40.);
        axis.ensure_after(first, wall);
        axis.settle(&mut Budget::new(&RenderOptions::default()))
            .unwrap();
        // then
        assert_eq!(
            [first, second, center].map(|real| axis.value(real)),
            [40., 45., 42.5]
        );
    }

    #[test]
    fn should_follow_a_margin_that_grows() {
        // given
        let mut axis = Axis::default();
        let origin = axis.origin();
        let place = axis.after(origin, 0.);
        let margin = axis.margin();
        let edge = axis.beside(place, margin, Way::Before);
        axis.ensure_after(edge, origin);
        // when
        axis.widen(margin, 12.);
        axis.settle(&mut Budget::new(&RenderOptions::default()))
            .unwrap();
        // then
        assert_eq!(axis.value(place), 12.);
    }
}
