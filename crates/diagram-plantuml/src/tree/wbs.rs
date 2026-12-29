//! Work breakdown structures. Follows PlantUML MIT wbs.Fork, wbs.ITFComposed and wbs.WBSLink.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    bubble::Bubble,
    build::{Arrow, Tree},
    syntax::{Shape as Outline, Side},
};
use crate::{
    RenderError,
    kit::draw::{Sketch, draw_line, draw_polygon, stroke_of},
    scene::{Stroke, Style as Look},
    sketch::{Element, Frame, Point, Rect, Shape},
    style::{Query, Style},
};
use std::collections::HashMap;

const DIAGRAM: &str = "wbsDiagram";
/// Between the first level's columns, and between the root and that level.
const COLUMN_GAP: f64 = 20.;
const ROOT_GAP: f64 = 40.;
/// Around the diagram, inside the page's margin.
const INSET: f64 = 10.;
/// From the stem of a node to the nodes beside it.
const TWIG: f64 = 10.;

/// An idea with the ideas below it on both sides of its stem.
struct Block {
    idea: usize,
    bubble: Bubble,
    arrow: Style,
    /// Above each child.
    gap: f64,
    left: Vec<Block>,
    right: Vec<Block>,
    width: f64,
    height: f64,
    /// From the left edge to the middle of the node, where its stem is.
    stem: f64,
}

impl Block {
    /// The sides of the node, counted from the left edge of the block.
    fn node_left(&self) -> f64 {
        self.stem - self.bubble.width / 2.
    }

    fn node_right(&self) -> f64 {
        self.stem + self.bubble.width / 2.
    }
}

struct Drawer<'s, 'c, 'b, 't> {
    sketch: &'s mut Sketch<'c, 'b>,
    tree: &'t Tree,
    /// Where the nodes are, for the arrows between them.
    places: HashMap<usize, Rect>,
}

pub(super) fn draw(sketch: &mut Sketch<'_, '_>, tree: &Tree) -> Result<(), RenderError> {
    let Some(root) = tree.roots.first() else {
        return Ok(());
    };
    let mut drawer = Drawer {
        sketch,
        tree,
        places: HashMap::new(),
    };
    drawer.draw_root(*root)?;
    for arrow in &tree.arrows {
        drawer.draw_arrow(arrow)?;
    }
    Ok(())
}

impl Drawer<'_, '_, '_, '_> {
    fn measure(&mut self, idea: usize) -> Result<(Bubble, Style), RenderError> {
        let node = &self.tree.ideas[idea];
        let style = super::find_style(self.sketch, self.tree, DIAGRAM, idea);
        let bubble = Bubble::measure(self.sketch, node, style, super::bare_insets(0., 3.))?;
        let arrow = Query::new(&[DIAGRAM, "arrow"])
            .with_stereotypes(&node.stereotypes)
            .at_depth(node.level);
        Ok((bubble, self.sketch.skin.style(&arrow)))
    }

    fn arrange(&mut self, idea: usize) -> Result<Block, RenderError> {
        let node = &self.tree.ideas[idea];
        let gap = match node.shape {
            Outline::Pseudo => 0.,
            _ => {
                let style = super::find_style(self.sketch, self.tree, DIAGRAM, idea);
                style.margin.bottom
            }
        };
        let (bubble, arrow) = self.measure(idea)?;
        let mut arrange = |side: Side| {
            let children = node.children.iter();
            let children = children.filter(|child| self.tree.ideas[**child].side == side);
            children
                .map(|child| self.arrange(*child))
                .collect::<Result<Vec<_>, _>>()
        };
        let (left, right) = (arrange(Side::Left)?, arrange(Side::Right)?);
        let reach = |blocks: &[Block]| {
            let widths = blocks.iter().map(|block| block.width);
            let twig = if node.children.is_empty() { 0. } else { TWIG };
            (twig + widths.fold(0., f64::max)).max(bubble.width / 2.)
        };
        let drop = |blocks: &[Block]| blocks.iter().map(|block| gap + block.height).sum::<f64>();
        let stem = reach(&left);
        Ok(Block {
            idea,
            width: stem + reach(&right),
            height: bubble.height + drop(&left).max(drop(&right)),
            stem,
            bubble,
            arrow,
            gap,
            left,
            right,
        })
    }

    fn draw_root(&mut self, root: usize) -> Result<(), RenderError> {
        let (bubble, arrow) = self.measure(root)?;
        let children = &self.tree.ideas[root].children;
        // Every child on the left goes before all others.
        let (left, right): (Vec<usize>, Vec<usize>) = children
            .iter()
            .partition(|child| self.tree.ideas[**child].side == Side::Left);
        let order: Vec<usize> = left.into_iter().rev().chain(right).collect();
        let blocks = order
            .iter()
            .map(|child| self.arrange(*child))
            .collect::<Result<Vec<_>, _>>()?;
        let gaps = COLUMN_GAP * blocks.len().saturating_sub(1) as f64;
        let width = (blocks.iter().map(|block| block.width).sum::<f64>() + gaps).max(bubble.width);
        let height =
            blocks.iter().map(|block| block.height).fold(0., f64::max) + bubble.height + ROOT_GAP;
        self.sketch.scene.frame = Some(Frame::new(width + 2. * INSET, height + 2. * INSET, 10.));
        let (bar, top) = (
            INSET + bubble.height + ROOT_GAP / 2.,
            INSET + bubble.height + ROOT_GAP,
        );
        let mut lines = Vec::new();
        let mut stems = Vec::new();
        let mut x = INSET;
        for block in &blocks {
            let stem = x + block.stem;
            stems.push(stem);
            lines.push([Point::new(stem, bar), Point::new(stem, top)]);
            self.draw_block(block, Point::new(x, top))?;
            x += block.width + COLUMN_GAP;
        }
        let middle = match (stems.first(), stems.last()) {
            (Some(first), Some(last)) if last > first => {
                lines.push([Point::new(*first, bar), Point::new(*last, bar)]);
                f64::midpoint(*first, *last)
            }
            (Some(only), _) => {
                let middle = INSET + width / 2.;
                lines.push([Point::new(*only, bar), Point::new(middle, bar)]);
                middle
            }
            _ => INSET + bubble.width / 2.,
        };
        lines.push([
            Point::new(middle, INSET + bubble.height),
            Point::new(middle, bar),
        ]);
        self.draw_node(root, &bubble, Point::new(middle - bubble.width / 2., INSET))?;
        self.draw_lines(root, &lines, &arrow)
    }

    fn draw_node(&mut self, idea: usize, bubble: &Bubble, at: Point) -> Result<(), RenderError> {
        self.places.insert(idea, bubble.bounds(at));
        let shapes = bubble.draw(at);
        let node = super::name_node(self.tree, idea, "wbs-node", shapes);
        self.sketch.add_element(node)
    }

    fn draw_lines(
        &mut self,
        idea: usize,
        lines: &[[Point; 2]],
        style: &Style,
    ) -> Result<(), RenderError> {
        let Some(stroke) = stroke_of(style) else {
            return Ok(());
        };
        let long = lines.iter().filter(|[from, to]| from != to);
        self.sketch.add_element(Element {
            owner: super::name_idea(idea),
            shapes: long.map(|line| draw_line(line, stroke.clone())).collect(),
            ..Element::new("", "wbs-branch")
        })
    }

    fn draw_block(&mut self, block: &Block, at: Point) -> Result<(), RenderError> {
        let stem = at.x + block.stem;
        let foot = at.y + block.bubble.height;
        self.draw_node(
            block.idea,
            &block.bubble,
            Point::new(at.x + block.node_left(), at.y),
        )?;
        let mut lines = Vec::new();
        let mut lowest = foot;
        for (side, children) in [(Side::Left, &block.left), (Side::Right, &block.right)] {
            let mut top = foot;
            for child in children {
                top += block.gap;
                let left = match side {
                    Side::Left => stem - TWIG - child.width,
                    Side::Right => stem + TWIG,
                };
                let middle = top + child.bubble.height / 2.;
                // From left to right, as the original draws them.
                let (from, to) = match side {
                    Side::Left => (left + child.node_right(), stem),
                    Side::Right => (stem, left + child.node_left()),
                };
                lines.push([Point::new(from, middle), Point::new(to, middle)]);
                lowest = lowest.max(middle);
                self.draw_block(child, Point::new(left, top))?;
                top += child.height;
            }
        }
        lines.push([Point::new(stem, foot), Point::new(stem, lowest)]);
        self.draw_lines(block.idea, &lines, &block.arrow)
    }

    fn draw_arrow(&mut self, arrow: &Arrow) -> Result<(), RenderError> {
        let places = (self.places.get(&arrow.from), self.places.get(&arrow.to));
        let (Some(from), Some(to)) = places else {
            return Ok(());
        };
        let query = Query::new(&[DIAGRAM, "arrow"]).with_stereotypes(&arrow.stereotypes);
        let color = arrow
            .color
            .unwrap_or_else(|| self.sketch.skin.style(&query).line_color);
        let ends = [find_edge(from, to), find_edge(to, from)];
        let look = Look::filled(color).with_stroke(Stroke::solid(color, 1.));
        let shapes = vec![
            draw_line(&ends, Stroke::solid(color, 1.)),
            draw_head(ends, look),
        ];
        self.sketch.add_element(Element {
            owner: super::name_idea(arrow.from),
            target: super::name_idea(arrow.to),
            shapes,
            ..Element::new("", "wbs-link")
        })
    }
}

fn find_middle(rect: &Rect) -> Point {
    Point::new(rect.x + rect.width / 2., rect.y + rect.height / 2.)
}

/// Where the line between the middles of `rect` and `other` leaves `rect`.
fn find_edge(rect: &Rect, other: &Rect) -> Point {
    let (from, to) = (find_middle(rect), find_middle(other));
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let share = |half: f64, step: f64| {
        if step == 0. {
            1.
        } else {
            (half / step.abs()).min(1.)
        }
    };
    let share = share(rect.width / 2., dx).min(share(rect.height / 2., dy));
    Point::new(from.x + dx * share, from.y + dy * share)
}

fn draw_head([from, tip]: [Point; 2], look: Look) -> Shape {
    let angle = (tip.y - from.y).atan2(tip.x - from.x);
    let corners = [(0., 0.), (-9., -4.), (-5., 0.), (-9., 4.)].map(|(x, y): (f64, f64)| {
        Point::new(
            tip.x + x * angle.cos() - y * angle.sin(),
            tip.y + x * angle.sin() + y * angle.cos(),
        )
    });
    draw_polygon(&corners, look)
}
