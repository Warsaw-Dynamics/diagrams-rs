//! Mind maps. Follows PlantUML MIT mindmap.MindMap and mindmap.FingerImpl. Copyright 2009-2024 Arnaud Roques.
use super::{
    bubble::Bubble,
    build::Tree,
    syntax::{Axis, Side},
    tetris::{Outline, Packed, pack},
};
use crate::{
    RenderError,
    kit::draw::{Sketch, stroke_of},
    scene::{self as display, Segment},
    sketch::{Element, Frame, Point, Rect, Shape},
    style::{Query, Style, setting::Edges},
};

const DIAGRAM: &str = "mindmapDiagram";

/// An idea with its branches, all growing to one side.
struct Branch {
    idea: usize,
    /// Missing for a root that its other side draws already.
    bubble: Option<Bubble>,
    margin: Edges,
    arrow: Style,
    /// Along and across the branch, the margin across included.
    length: f64,
    width: f64,
    packed: Packed,
    children: Vec<Branch>,
}

impl Branch {
    /// From the node to its children: the part that belongs to the node, and the rest.
    fn gaps(&self, axis: Axis) -> [f64; 2] {
        match axis {
            Axis::Across => [self.margin.left, self.margin.right + 30.],
            Axis::Down => [self.margin.top, self.margin.bottom + 5.],
        }
    }

    fn outline(&self, axis: Axis) -> Outline {
        if self.children.is_empty() {
            return Outline {
                lengths: [self.length, 0.],
                widths: [self.width, 0.],
            };
        }
        let [near, far] = self.gaps(axis);
        Outline {
            lengths: [self.length + near, far + self.packed.length],
            widths: [self.width, self.packed.width],
        }
    }

    /// How far the branch reaches from the middle of the map.
    fn reach(&self, axis: Axis) -> f64 {
        self.length + self.packed.length + self.gaps(axis).iter().sum::<f64>()
    }

    /// The box of the node with its margin across the branch.
    fn spread(&self, bounds: Rect, axis: Axis) -> Rect {
        let spare = match axis {
            Axis::Across => self.width - bounds.height,
            Axis::Down => self.width - bounds.width,
        };
        match axis {
            Axis::Across => Rect {
                y: bounds.y - self.margin.top.min(spare),
                height: self.width,
                ..bounds
            },
            Axis::Down => Rect {
                x: bounds.x - self.margin.left.min(spare),
                width: self.width,
                ..bounds
            },
        }
    }

    fn half_width(&self) -> f64 {
        self.width.max(self.packed.width) / 2.
    }
}

pub(super) fn draw(sketch: &mut Sketch<'_, '_>, tree: &Tree) -> Result<(), RenderError> {
    let (mut top, mut width) = (0., 0_f64);
    for root in &tree.roots {
        let has = |side: Side| {
            let mut children = tree.ideas[*root].children.iter();
            children.any(|child| tree.ideas[*child].side == side)
        };
        let mut planter = Planter { sketch, tree };
        let left = has(Side::Left)
            .then(|| planter.grow(*root, Side::Left))
            .transpose()?;
        let right = (left.is_none() || has(Side::Right))
            .then(|| planter.grow(*root, Side::Right))
            .transpose()?;
        // The root stands once, on the side drawn from its near edge.
        let left = match (left, &right) {
            (Some(left), Some(_)) => Some(planter.leave_root_out(left)),
            (left, _) => left,
        };
        let branches: Vec<(Branch, f64)> = [(left, -1.), (right, 1.)]
            .into_iter()
            .filter_map(|(branch, direction)| Some((branch?, direction)))
            .collect();
        let half = branches.iter().map(|(branch, _)| branch.half_width());
        let half = half.fold(0., f64::max);
        let before = branches.iter().find(|(_, direction)| *direction < 0.);
        let before = before.map_or(0., |(branch, _)| branch.reach(tree.axis));
        let after = branches.iter().find(|(_, direction)| *direction > 0.);
        let after = after.map_or(0., |(branch, _)| branch.reach(tree.axis));
        let (across, height) = match tree.axis {
            Axis::Across => (before + after, 2. * half),
            Axis::Down => (2. * half, before + after),
        };
        width = width.max(across);
        for (branch, direction) in &branches {
            let place = Place {
                axis: tree.axis,
                direction: *direction,
                origin: match tree.axis {
                    Axis::Across => Point::new(before, top + half),
                    Axis::Down => Point::new(half, top + before),
                },
            };
            draw_branch(sketch, tree, (branch, &place), (0., 0.))?;
        }
        top += height;
    }
    sketch.scene.frame = Some(Frame::new(width + 10., top, 10.));
    Ok(())
}

struct Planter<'s, 'c, 'b, 't> {
    sketch: &'s mut Sketch<'c, 'b>,
    tree: &'t Tree,
}

impl Planter<'_, '_, '_, '_> {
    fn grow(&mut self, idea: usize, side: Side) -> Result<Branch, RenderError> {
        let node = &self.tree.ideas[idea];
        let style = super::find_style(self.sketch, self.tree, DIAGRAM, idea);
        let margin = style.margin;
        let bare = match side {
            Side::Left => super::bare_insets(0., 3.),
            Side::Right => super::bare_insets(3., 0.),
        };
        let is_boxed = node.shape == super::syntax::Shape::Box;
        let bubble = Bubble::measure(self.sketch, node, style, bare)?;
        let children = node.children.iter();
        let children = children.filter(|child| self.tree.ideas[**child].side == side);
        let children = children
            .map(|child| self.grow(*child, side))
            .collect::<Result<Vec<_>, _>>()?;
        let axis = self.tree.axis;
        let outlines: Vec<_> = children.iter().map(|child| child.outline(axis)).collect();
        let (length, width, spare) = match axis {
            Axis::Across => (bubble.width, bubble.height, margin.top + margin.bottom),
            Axis::Down => (bubble.height, bubble.width, margin.left + margin.right),
        };
        let arrow = Query::new(&[DIAGRAM, "arrow"])
            .with_stereotypes(&node.stereotypes)
            .at_depth(node.level);
        Ok(Branch {
            idea,
            bubble: Some(bubble),
            margin,
            arrow: self.sketch.skin.style(&arrow),
            length,
            width: width + if is_boxed { spare } else { 0. },
            packed: pack(&outlines),
            children,
        })
    }

    fn leave_root_out(&self, root: Branch) -> Branch {
        Branch {
            bubble: None,
            length: 0.,
            width: 0.,
            ..root
        }
    }
}

/// Turns distances along and across a branch into points.
struct Place {
    axis: Axis,
    /// 1 or -1
    direction: f64,
    origin: Point,
}

impl Place {
    fn point(&self, along: f64, across: f64) -> Point {
        let along = along * self.direction;
        let (x, y) = match self.axis {
            Axis::Across => (along, across),
            Axis::Down => (across, along),
        };
        Point::new(self.origin.x + x, self.origin.y + y)
    }

    /// The top left corner of `bubble`, whose near edge is at `along` and whose middle is at `across`.
    fn corner(&self, bubble: &Bubble, along: f64, across: f64) -> Point {
        let near = self.point(along, across);
        let back = |size: f64| if self.direction < 0. { size } else { 0. };
        match self.axis {
            Axis::Across => Point::new(near.x - back(bubble.width), near.y - bubble.height / 2.),
            Axis::Down => Point::new(near.x - bubble.width / 2., near.y - back(bubble.height)),
        }
    }
}

/// Draws `branch` from the point `along` and `across` on.
fn draw_branch(
    sketch: &mut Sketch<'_, '_>,
    tree: &Tree,
    (branch, place): (&Branch, &Place),
    (along, across): (f64, f64),
) -> Result<(), RenderError> {
    if let Some(bubble) = &branch.bubble {
        let corner = place.corner(bubble, along, across);
        sketch
            .scene
            .reserve(branch.spread(bubble.bounds(corner), place.axis));
        let shapes = bubble.draw(corner);
        sketch.add_element(super::name_node(tree, branch.idea, "mindmap-node", shapes))?;
    }
    let start = along + branch.length;
    let end = start + branch.gaps(place.axis).iter().sum::<f64>();
    for (child, middle) in branch.children.iter().zip(&branch.packed.middles) {
        let middle = across + middle;
        draw_branch(sketch, tree, (child, place), (end, middle))?;
        let line = draw_curve(place, (start, across), (end, middle), &branch.arrow);
        sketch.add_element(Element {
            owner: super::name_idea(branch.idea),
            target: super::name_idea(child.idea),
            shapes: line.into_iter().collect(),
            ..Element::new("", "mindmap-branch")
        })?;
    }
    Ok(())
}

fn draw_curve(place: &Place, from: (f64, f64), to: (f64, f64), style: &Style) -> Option<Shape> {
    let (straight, bend) = match place.axis {
        Axis::Across => (10., 25.),
        Axis::Down => (3., 10.),
    };
    let point = |(along, across): (f64, f64), step: f64| place.point(along + step, across);
    let segments = vec![
        Segment::MoveTo(point(from, 0.)),
        Segment::LineTo(point(from, straight)),
        Segment::CubicTo {
            control1: point(from, bend),
            control2: point(to, -bend),
            to: point(to, -straight),
        },
        Segment::LineTo(point(to, 0.)),
    ];
    let style = display::Style::stroked(stroke_of(style)?);
    Some(Shape::Drawn(display::Shape::Path(display::Path {
        segments,
        style,
    })))
}
