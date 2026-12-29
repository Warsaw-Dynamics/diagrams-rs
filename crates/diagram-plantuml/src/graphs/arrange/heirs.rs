//! `skinparam groupInheritance`: many heirs of one class share the triangle.
//! Follows PlantUML MIT dot.DotData, dot.Neighborhood and svek.EntityImageProtected.
//! Copyright 2009-2024 Arnaud Roques.
use super::Arrangement;
use super::places::Places;
use crate::{
    graphs::{
        block::{Block, closed, line},
        figure::{Anchor, Artist, Figure},
        heads::length,
        model::{Diagram, Kind, Link},
        scopes::Tie,
        syntax::Head,
    },
    scene::{Point, Rect, Shape, Stroke, Style},
};
use std::{borrow::Cow, collections::HashMap};

/// Around a class whose heirs share a triangle.
const BORDER: f64 = 20.;
/// Of the triangle.
const LENGTH: f64 = 20.;
const HALF_WIDTH: f64 = 7.;
/// Contacts closer than this are the same.
const SAME: f64 = 0.001;

/// Which ties share the triangle with others: those from an element with at least `fewest` heirs.
pub(super) fn find_heirs(diagram: &Diagram, ties: &[Tie], fewest: Option<f64>) -> Vec<bool> {
    let fewest = fewest
        .filter(|fewest| *fewest > 1.)
        .unwrap_or(f64::INFINITY);
    let is_heir = |tie: &Tie| {
        matches!(
            diagram.links[tie.link].tail_mark,
            Head::Extends | Head::Redefines | Head::DefinedBy
        )
    };
    let mut counts: HashMap<usize, usize> = HashMap::new();
    for tie in ties.iter().filter(|tie| is_heir(tie)) {
        *counts.entry(tie.tail).or_default() += 1;
    }
    ties.iter()
        .map(|tie| is_heir(tie) && counts[&tie.tail] as f64 >= fewest)
        .collect()
}

impl Arrangement<'_> {
    /// Keeps the lines of heirs away from the class, where the triangles go.
    pub(super) fn with_room_for_heirs(self) -> Self {
        let parents: Vec<_> = self.list_heirs().map(|(_, tie)| tie.tail).collect();
        let nodes = self.nodes.into_iter().map(|(index, figure)| {
            let is_parent = parents.contains(&index)
                && matches!(self.diagram.entities[index].kind, Kind::Class(_));
            (index, if is_parent { surround(figure) } else { figure })
        });
        Self {
            nodes: nodes.collect(),
            ..self
        }
    }

    /// The link of a tie; those of heirs have no marks of their own.
    pub(in crate::graphs) fn link_of(&self, at: usize) -> Cow<'_, Link> {
        let link = &self.diagram.links[self.ties[at].0.link];
        match self.heirs[at] {
            true => Cow::Owned(Link {
                tail_mark: Head::None,
                head_mark: Head::None,
                ..link.clone()
            }),
            false => Cow::Borrowed(link),
        }
    }

    fn list_heirs(&self) -> impl Iterator<Item = (usize, &Tie)> {
        let ties = self.ties.iter().enumerate();
        ties.filter(|(at, _)| self.heirs[*at])
            .map(|(at, (tie, _))| (at, tie))
    }

    /// The triangles of an element, and lines from it to where its links end.
    pub(super) fn draw_heirs(
        &self,
        index: usize,
        places: &Places,
        artist: &Artist<'_, '_>,
    ) -> Vec<Shape> {
        let is_parent = matches!(self.diagram.entities[index].kind, Kind::Class(_))
            && self.list_heirs().any(|(_, tie)| tie.tail == index);
        let Some(area) = self.area_of(index, places).filter(|_| is_parent) else {
            return Vec::new();
        };
        let area = Rect::new(
            Point::new(area.x + BORDER, area.y + BORDER),
            area.width - 2. * BORDER,
            area.height - 2. * BORDER,
        );
        let color = artist
            .typesetter
            .look
            .style::<&str>(&[artist.diagram_name()], &[])
            .line_color;
        let style = Style::stroked(Stroke::solid(color, 1.));
        let ends = self.ties.iter().enumerate().filter_map(|(at, (tie, _))| {
            let course = &places.routes[at].as_ref()?.course;
            let link = self.link_of(at);
            match (tie.tail == index, tie.head == index) {
                (true, _) => Some((
                    self.heirs[at],
                    course.reversed().shortened(length(link.tail_mark)).end(),
                )),
                (_, true) => Some((false, course.shortened(length(link.head_mark)).end())),
                _ => None,
            }
        });
        let (heirs, others): (Vec<_>, Vec<_>) = ends.partition(|(is_heir, _)| *is_heir);
        let mut contacts: Vec<Point> = heirs.into_iter().map(|(_, contact)| contact).collect();
        contacts.dedup_by(|one, other| (one.x - other.x).hypot(one.y - other.y) < SAME);
        let triangles = contacts
            .into_iter()
            .filter_map(|contact| draw_triangle(area, contact, &style));
        let lines = others.into_iter().filter_map(|(_, contact)| {
            let border = cross_border(area, contact)?;
            Some(line(
                (border.x, border.y),
                (contact.x, contact.y),
                style.clone(),
            ))
        });
        triangles.flatten().chain(lines).collect()
    }
}

fn surround(figure: Figure) -> Figure {
    let block: Block = figure.block.padded(BORDER, BORDER);
    let anchors = figure.anchors.into_iter().map(|anchor| Anchor {
        reach: (anchor.reach.0 + BORDER, anchor.reach.1 + BORDER),
        y: anchor.y + BORDER,
        ..anchor
    });
    Figure {
        block,
        anchors: anchors.collect(),
        ..figure
    }
}

fn draw_triangle(area: Rect, contact: Point, style: &Style) -> Option<[Shape; 2]> {
    let tip = cross_border(area, contact)?;
    let centre = middle(area);
    let angle = (centre.x - contact.x).atan2(contact.y - centre.y);
    let (sin, cos) = angle.sin_cos();
    let turn = |x: f64, y: f64| (tip.x + x * cos - y * sin, tip.y + x * sin + y * cos);
    let corners = [
        turn(0., 0.),
        turn(HALF_WIDTH, LENGTH),
        turn(-HALF_WIDTH, LENGTH),
    ];
    Some([
        closed(&corners, style.clone()),
        line(turn(0., LENGTH), (contact.x, contact.y), style.clone()),
    ])
}

fn middle(area: Rect) -> Point {
    Point::new(area.x + area.width / 2., area.y + area.height / 2.)
}

/// Where the line from the middle of `area` to a point outside it leaves the area.
fn cross_border(area: Rect, to: Point) -> Option<Point> {
    let from = middle(area);
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let share = f64::min(area.width / 2. / dx.abs(), area.height / 2. / dy.abs());
    (share <= 1.).then(|| Point::new(from.x + dx * share, from.y + dy * share))
}
