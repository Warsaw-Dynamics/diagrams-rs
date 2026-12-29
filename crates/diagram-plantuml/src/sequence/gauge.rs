//! The vertical places of a tile.
//! Translated from PlantUML MIT sequencediagram/teoz/YGauge.
//! Copyright 2009-2024 Arnaud Roques.
use super::real::{Axis, Real};

#[derive(Clone, Debug)]
pub(super) struct Gauge {
    pub min: Real,
    pub max: Real,
    /// Where the arrows of this row are, and where the row starts.
    row: Option<(Real, Real)>,
    /// The participants that notes of this row already stand at, and on which side.
    pub anchors: Option<Vec<Anchor>>,
}

/// A participant and the side a note has there.
pub(super) type Anchor = (usize, super::tiles::NoteSide);

/// The distance of the arrow from the top of a tile, and the height of the tile.
#[derive(Clone, Copy, Debug)]
pub(super) struct Extent {
    pub contact: f64,
    pub height: f64,
}

impl Gauge {
    pub fn new(min: Real, max: Real) -> Self {
        Self {
            min,
            max,
            row: None,
            anchors: None,
        }
    }

    pub fn of_height(axis: &mut Axis, min: Real, height: f64) -> Self {
        let max = axis.after(min, height);
        Self::new(min, max)
    }

    /// Below `self`, on a row of its own.
    pub fn below(&self, axis: &mut Axis, extent: Extent) -> Self {
        let origin = self.max;
        let contact = axis.after(origin, extent.contact);
        Self::around(axis, extent, (contact, origin))
    }

    fn around(axis: &mut Axis, extent: Extent, row: (Real, Real)) -> Self {
        let min = axis.shifted(row.0, -extent.contact);
        let max = axis.after(row.0, extent.height - extent.contact);
        Self {
            row: Some(row),
            ..Self::new(min, max)
        }
    }

    /// On the row of `self`, with both arrows at one height.
    pub fn parallel(&self, axis: &mut Axis, extent: Extent) -> Self {
        let Some((contact, origin)) = self.row else {
            return Self::of_height(axis, self.min, extent.height);
        };
        let least = axis.shifted(origin, extent.contact);
        axis.ensure_after(contact, least);
        let gauge = Self::around(axis, extent, (contact, origin));
        axis.ensure_after(gauge.max, self.max);
        gauge
    }

    /// Below `self`; what stands beside it later still joins the row of `self`.
    pub fn passing(&self, axis: &mut Axis, height: f64) -> Self {
        Self {
            row: self.row,
            ..Self::of_height(axis, self.max, height)
        }
    }

    /// The same place with another height.
    pub fn resized(&self, axis: &mut Axis, height: f64) -> Self {
        let max = axis.after(self.min, height);
        Self {
            row: self.row,
            ..Self::new(self.min, max)
        }
    }

    pub fn with_anchors(self, anchors: Vec<Anchor>) -> Self {
        Self {
            anchors: Some(anchors),
            ..self
        }
    }
}
