//! Where dot puts everything of a plan.
//! Based on PlantUML MIT SvgResult, PointListIterator. Copyright 2009-2024 Arnaud Roques.
use crate::{
    graphs::route::Course,
    scene::{Point, Rect},
};

/// The places of nodes, groups and lines, by their places in the lists of the plan.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Solution {
    /// The upper left corners of the nodes themselves, without the space they keep free.
    pub nodes: Vec<Point>,
    pub clusters: Vec<Rect>,
    /// Lines that are not seen have none.
    pub lines: Vec<Option<Route>>,
}

/// The course of a line and the upper left corners of its texts.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Route {
    pub course: Course,
    pub label: Option<Point>,
    pub tail: Option<Point>,
    pub head: Option<Point>,
}

impl Route {
    pub fn moved_right(self, distance: f64) -> Self {
        let shift =
            |point: Option<Point>| point.map(|point| Point::new(point.x + distance, point.y));
        Self {
            course: self.course.moved(Point::new(distance, 0.)),
            label: shift(self.label),
            tail: shift(self.tail),
            head: shift(self.head),
        }
    }
}
