//! Where the nodes and lines of a Chen diagram are.
//! Follows PlantUML MIT svek. Copyright 2009-2024 Arnaud Roques.
use super::{
    Figure, Words,
    build::{Diagram, Link},
    syntax::{Flow, Kind},
};
pub(super) use crate::graphs::route::Course;
use crate::{
    RenderError,
    budget::Budget,
    graphs::svek::{
        lay_out, pair_up,
        plan::{self, End, Gap, Line, Numbers, Plan, Target, TitleSide},
        settle,
        solution::Solution,
    },
    sketch::Point,
};

/// Between nodes and between ranks, in pixels.
const GAPS: (f64, f64) = (35., 60.);
/// Around the label of a line.
const LABEL_MARGIN: f64 = 1.;

/// The middles of the nodes; the courses of the lines with the upper left corners of their labels.
pub(super) struct Places {
    pub nodes: Vec<Point>,
    pub routes: Vec<(Course, Option<Point>)>,
}

/// A diagram with the measured nodes and labels.
type Measured<'d> = (&'d Diagram, &'d [Figure], &'d [Option<Words>]);

pub(super) fn find_places(
    measured: Measured<'_>,
    budget: &mut Budget,
) -> Result<Places, RenderError> {
    let (plan, order) = draft(measured);
    if plan.nodes.len() == 1 && plan.lines.is_empty() {
        let size = plan.nodes[0].size;
        let nodes = vec![Point::new(size.width / 2., size.height / 2.)];
        return Ok(Places {
            nodes,
            routes: Vec::new(),
        });
    }
    let solution = settle(&plan, lay_out(&plan, budget)?);
    read_places((&plan, &order), solution).map_err(RenderError::Backend)
}

/// The graph for dot, and the link behind each of its lines.
fn draft((diagram, figures, labels): Measured<'_>) -> (Plan, Vec<usize>) {
    let mut numbers = Numbers::new();
    let nodes: Vec<_> = figures
        .iter()
        .map(|figure| draft_node(figure, numbers.for_node()))
        .collect();
    let ends: Vec<_> = diagram.links.iter().map(|link| link.ends).collect();
    let order = pair_up(&ends);
    let lines = order.iter().map(|at| {
        let label = labels[*at]
            .as_ref()
            .map(|words| plan::Size::new(words.width, words.height).grown(LABEL_MARGIN));
        draft_line(&diagram.links[*at], label, numbers.for_group_or_line())
    });
    let plan = Plan {
        settings: draft_settings(diagram.flow),
        clusters: Vec::new(),
        togethers: Vec::new(),
        nodes,
        lines: lines.collect(),
    };
    (plan, order)
}

fn draft_settings(flow: Flow) -> plan::Settings {
    plan::Settings {
        title_side: TitleSide::Centre,
        between_nodes: Gap::AtLeast(GAPS.0),
        between_ranks: Gap::AtLeast(GAPS.1),
        splines: plan::Splines::Curved,
        flow: match flow {
            Flow::Down => plan::Flow::Down,
            Flow::Right => plan::Flow::Right,
        },
        has_swimlanes: false,
        extras: Vec::new(),
    }
}

fn draft_node(figure: &Figure, number: usize) -> plan::Node {
    plan::Node {
        number,
        shape: match figure.kind {
            Kind::Entity => plan::Shape::Rectangle,
            Kind::Relationship => plan::Shape::Diamond,
            Kind::Attribute | Kind::Circle => plan::Shape::Ellipse,
        },
        size: plan::Size::new(figure.size.0, figure.size.1),
        ..plan::Node::default()
    }
}

fn draft_line(link: &Link, label: Option<plan::Size>, number: usize) -> Line {
    Line {
        number,
        tail: End::at(Target::Node(link.ends.0)),
        head: End::at(Target::Node(link.ends.1)),
        length: link.length as usize + 1,
        is_inverted: false,
        head_margin: 0.,
        label,
        label_margin: 0.,
        shares_label: false,
        sight: plan::Sight::Shown,
        pull: plan::Pull::Ranks,
        same_tail: None,
    }
}

fn read_places((plan, order): (&Plan, &[usize]), solution: Solution) -> Result<Places, String> {
    let nodes = plan.nodes.iter().zip(&solution.nodes);
    let nodes = nodes.map(|(node, corner)| {
        Point::new(
            corner.x + node.size.width / 2.,
            corner.y + node.size.height / 2.,
        )
    });
    let mut routes = Vec::new();
    for (link, route) in order.iter().zip(solution.lines) {
        let route = route.ok_or_else(|| format!("the layout has no line {link}"))?;
        let corner = route
            .label
            .map(|at| Point::new(at.x + LABEL_MARGIN, at.y + LABEL_MARGIN));
        routes.push((*link, (route.course, corner)));
    }
    routes.sort_by_key(|(link, _)| *link);
    Ok(Places {
        nodes: nodes.collect(),
        routes: routes.into_iter().map(|(_, route)| route).collect(),
    })
}
