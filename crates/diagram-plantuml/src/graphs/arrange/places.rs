//! Where everything of a scope is.
//! Based on PlantUML MIT SvekResult, Oscillator. Copyright 2009-2024 Arnaud Roques.
use super::Arrangement;
use crate::{
    RenderError,
    graphs::{
        figure::Artist,
        model::Kind,
        nudge::align,
        svek::{
            lay_out,
            plan::{Size, Splines},
            settle,
            solution::Route,
        },
    },
    scene::{Point, Rect},
};
use std::collections::HashMap;

/// Every scope in pixels, with any origin.
pub(super) struct Places {
    /// The middles of the nodes.
    pub(super) nodes: HashMap<usize, Point>,
    pub(super) frames: HashMap<usize, Rect>,
    /// The upper left corners of texts are those of their blocks. Hidden links have none.
    pub(super) routes: Vec<Option<Route>>,
}

/// Around the label of a link with a symbol in its middle.
const MIDDLE_MARGIN: f64 = 7.;

fn find_middle(corner: Point, size: Size) -> Point {
    Point::new(corner.x + size.width / 2., corner.y + size.height / 2.)
}

impl Arrangement<'_> {
    pub(super) fn find_places(&self, artist: &mut Artist<'_, '_>) -> Result<Places, RenderError> {
        if self.is_single() {
            return Ok(self.place_single());
        }
        let drafted = self.draft(artist);
        let plan = &drafted.plan;
        let solution = settle(plan, lay_out(plan, artist.typesetter.context.budget)?);
        let nodes = drafted.nodes.iter().zip(&plan.nodes).zip(&solution.nodes);
        let mut routes = vec![None; self.ties.len()];
        for (tie, route) in drafted.ties.iter().zip(solution.lines) {
            routes[*tie] = route.map(|route| self.place_label(*tie, route));
        }
        if plan.settings.splines == Splines::Orthogonal {
            let labels = nodes
                .clone()
                .filter(|((index, _), _)| self.diagram.entities[**index].kind == Kind::Label);
            for ((index, node), corner) in labels {
                self.align_halves(
                    *index,
                    Rect::new(*corner, node.size.width, node.size.height),
                    &mut routes,
                );
            }
        }
        Ok(Places {
            nodes: nodes
                .map(|((index, node), corner)| (*index, find_middle(*corner, node.size)))
                .collect(),
            frames: drafted
                .clusters
                .iter()
                .copied()
                .zip(solution.clusters)
                .collect(),
            routes,
        })
    }

    /// Leads both halves of a transition through the middle of its text.
    fn align_halves(&self, node: usize, label: Rect, routes: &mut [Option<Route>]) {
        let ties = self.ties.iter().enumerate();
        let own: Vec<_> = ties
            .filter(|(_, (tie, _))| tie.tail == node || tie.head == node)
            .map(|(at, _)| at)
            .collect();
        let [first, second] = own[..] else {
            return;
        };
        let courses =
            [first, second].map(|at| routes[at].as_ref().map(|route| route.course.clone()));
        let [Some(one), Some(other)] = courses else {
            return;
        };
        let middle = label.y + label.height / 2.;
        let is_before = (one.end().y - middle).abs() < (one.start().y - middle).abs();
        let (before, after) = if is_before {
            ((first, one), (second, other))
        } else {
            ((second, other), (first, one))
        };
        let Some(aligned) = align([&before.1, &after.1], label) else {
            return;
        };
        for (at, course) in [before.0, after.0].into_iter().zip(aligned) {
            routes[at] = routes[at].take().map(|route| Route { course, ..route });
        }
    }

    /// PlantUML draws a single element without asking dot.
    fn place_single(&self) -> Places {
        let nodes = self
            .nodes
            .iter()
            .map(|(index, figure)| (*index, find_middle(Point::new(0., 0.), figure.core_size())));
        Places {
            nodes: nodes.collect(),
            frames: HashMap::new(),
            routes: Vec::new(),
        }
    }

    fn place_label(&self, tie: usize, route: Route) -> Route {
        let link = &self.diagram.links[self.ties[tie].0.link];
        let margin = if link.middle.is_some() {
            MIDDLE_MARGIN
        } else {
            0.
        };
        Route {
            label: route
                .label
                .map(|corner| Point::new(corner.x + margin, corner.y + margin)),
            ..route
        }
    }
}
