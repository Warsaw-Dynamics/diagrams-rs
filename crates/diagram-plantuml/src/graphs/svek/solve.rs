//! What PlantUML changes in the layout that dot gives.
//! Follows PlantUML MIT DotStringFactory, SvekEdge and PositionableUtils. Copyright 2009-2024 Arnaud Roques.
use super::{
    frontier::{Frontier, fit_border},
    plan::{End, Flow, Line, Plan, Position, Size, Target},
    solution::{Route, Solution},
};
use crate::{
    graphs::route::Course,
    scene::{Point, Rect},
};

/// Nodes push the texts at the ends of lines out of the space around them.
const NODE_MARGIN: f64 = 8.;
/// Beside the title of a group with points on its border.
const TITLE_MARGIN: f64 = 10.;

pub(crate) fn settle(plan: &Plan, solution: Solution) -> Solution {
    let nodes = plan.nodes.iter().zip(&solution.nodes);
    let table = Table {
        plan,
        nodes: nodes
            .map(|(node, corner)| place(*corner, node.size))
            .collect(),
        clusters: &solution.clusters,
    };
    let lines = plan.lines.iter().zip(solution.lines);
    let lines = lines.map(|(line, route)| route.map(|route| table.settle_line(line, route)));
    Solution {
        lines: lines.collect(),
        clusters: (0..plan.clusters.len())
            .map(|cluster| table.fit_cluster(cluster))
            .collect(),
        nodes: solution.nodes,
    }
}

fn place(corner: Point, size: Size) -> Rect {
    Rect::new(corner, size.width, size.height)
}

struct Table<'p> {
    plan: &'p Plan,
    nodes: Vec<Rect>,
    clusters: &'p [Rect],
}

impl Table<'_> {
    fn settle_line(&self, line: &Line, route: Route) -> Route {
        let course = self.turn(line, route.course);
        let around = |end: &End| match end.target {
            Target::Cluster(cluster) => Some(self.clusters[cluster]),
            Target::Node(_) => None,
        };
        let is_loop = line.tail.target == line.head.target;
        let group = around(&line.tail).filter(|_| is_loop);
        let route = Route {
            course: course.clipped(around(&line.tail), around(&line.head)),
            tail: self.clear_text(&line.tail, route.tail),
            head: self.clear_text(&line.head, route.head),
            ..route
        };
        // PlantUML draws the loop of a group from its right border.
        match group {
            Some(group) => {
                let start = route.course.start().x;
                route.moved_right(group.right() - start)
            }
            None => route,
        }
    }

    /// Dot may write a line from its end to its start.
    fn turn(&self, line: &Line, course: Course) -> Course {
        let (Target::Node(tail), Target::Node(head)) = (line.tail.target, line.head.target) else {
            return course;
        };
        let (tail, head) = (centre(self.nodes[tail]), centre(self.nodes[head]));
        let reach =
            |first, second| distance(course.start(), first) + distance(course.end(), second);
        if reach(head, tail) < reach(tail, head) {
            return course.reversed();
        }
        course
    }

    /// Moves a text beside the end of a line out of the way of all nodes.
    fn clear_text(&self, end: &End, corner: Option<Point>) -> Option<Point> {
        let size = end.text.or(end.role)?;
        let text = self.nodes.iter().fold(place(corner?, size), |text, node| {
            let node = Rect {
                x: node.x - NODE_MARGIN,
                y: node.y - NODE_MARGIN,
                width: node.width + 2. * NODE_MARGIN,
                height: node.height + 2. * NODE_MARGIN,
            };
            if meet(node, text) {
                push_away(node, text)
            } else {
                text
            }
        });
        Some(Point::new(text.x, text.y))
    }

    /// Moves the border of a group to the points that belong on it.
    fn fit_cluster(&self, cluster: usize) -> Rect {
        let area = self.clusters[cluster];
        let nodes = self.plan.nodes.iter().zip(&self.nodes);
        let own: Vec<_> = nodes
            .filter(|(node, _)| node.place.cluster == Some(cluster))
            .collect();
        let is_inside = |position| position == Position::Inside;
        let points = own.iter().filter(|(node, _)| !is_inside(node.position));
        let points: Vec<_> = points.map(|(_, area)| centre(**area)).collect();
        if points.is_empty() {
            return area;
        }
        let inside = own
            .iter()
            .filter(|(node, _)| is_inside(node.position))
            .map(|(_, area)| **area);
        let children = self.plan.clusters.iter().zip(self.clusters);
        let children = children.filter(|(child, _)| child.place.cluster == Some(cluster));
        let (width, height) = self.plan.clusters[cluster].title;
        fit_border(&Frontier {
            area,
            inside: inside
                .chain(children.map(|(_, area)| *area))
                .reduce(Rect::union),
            points,
            is_across: self.plan.settings.flow == Flow::Right,
            least_width: (width > 0 && height > 0).then_some(width as f64 + TITLE_MARGIN),
        })
    }
}

fn centre(area: Rect) -> Point {
    Point::new((area.x + area.right()) / 2., (area.y + area.bottom()) / 2.)
}

fn distance(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Whether two areas share more than a border.
fn meet(a: Rect, b: Rect) -> bool {
    let has_size = [a.width, a.height, b.width, b.height]
        .iter()
        .all(|side| *side > 0.);
    has_size && a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// Moves `text` away from the middle of `node` until it is about free.
fn push_away(node: Rect, text: Rect) -> Rect {
    const DOUBLINGS: usize = 40;
    const HALVINGS: usize = 5;
    let (from, to) = (centre(node), centre(text));
    let at =
        |share: f64| text.translated(Point::new((to.x - from.x) * share, (to.y - from.y) * share));
    let mut shares = (0..DOUBLINGS).map(|step| 0.1 * 2_f64.powi(step as i32));
    let Some(free) = shares.find(|share| !meet(node, at(*share))) else {
        return text;
    };
    let (taken, free) = (0..HALVINGS).fold((0., free), |(taken, free), _| {
        let middle = (taken + free) / 2.;
        if meet(node, at(middle)) {
            (middle, free)
        } else {
            (taken, middle)
        }
    });
    at((taken + free) / 2.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_push_a_text_just_out_of_a_node() {
        // given
        let node = Rect::new(Point::new(0., 0.), 100., 50.);
        let text = Rect::new(Point::new(40., 40.), 20., 20.);
        // when
        let moved = push_away(node, text);
        // then
        assert_eq!(moved.x, 40.);
        assert!((49.5..50.5).contains(&moved.y), "{moved:?}");
    }
}
