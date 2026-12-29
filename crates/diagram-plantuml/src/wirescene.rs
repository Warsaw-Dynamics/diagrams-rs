//! Blocks in blocks, placed by a cursor, and straight wires between them.
//! Translated from PlantUML MIT wire/{WBlock,WLinkHorizontal,WLinkVertical,WPrint,Spot,WireDiagram}.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    kit::{
        Input,
        draw::{Sketch, Words, area, draw_box, draw_ellipse, draw_line, draw_polygon, fill_box},
    },
    parser,
    sketch::{Element, Frame, Point, Shape},
    style::{Style, color::ColorScheme},
    wire::{Direction, Link, LinkType, Orientation, Placement, Position, Size, Wire, WireColor},
};
use crate::{
    RenderError,
    scene::{self, Color, Stroke},
};

const PAGE_MARGIN: f64 = 10.;
/// Around the blocks inside a block, and above and below each of them.
const GAP: f64 = 10.;
/// The side of a block without a size and without blocks inside.
const SIDE: f64 = 100.;
const NAME_SIZE: u16 = 12;
const LABEL_SIZE: u16 = 10;
const NAME_INSET: f64 = 5.;
/// The first wire of a block starts this far from its corner.
const FIRST_WIRE: f64 = 5.;
const HEAD: f64 = 5.;
const BUS: f64 = 10.;
const BUS_HEAD: f64 = 15.;
const SPOT: f64 = 5.;

pub(super) fn draw(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let model = parser::wire::parse(input.body.reborrow(), sketch.context.budget)?;
    draw_wire(&model, sketch)?;
    Ok(Vec::new())
}

fn draw_wire(model: &Wire, sketch: &mut Sketch<'_, '_>) -> Result<(), RenderError> {
    let ink = Ink::of(sketch);
    let board = Board::place(model, sketch, &ink)?;
    for id in 0..model.blocks.len() {
        board.draw_block(sketch, id, &ink)?;
    }
    board.draw_spots(sketch)?;
    board.draw_links(sketch, &ink)?;
    let size = board.sizes[0];
    sketch.scene.frame = Some(Frame::new(size.x, size.y, PAGE_MARGIN));
    Ok(())
}

/// The colours of what has none of its own, and the fonts.
struct Ink {
    line: Color,
    paper: Color,
    name: Style,
    label: Style,
}

impl Ink {
    fn of(sketch: &Sketch<'_, '_>) -> Self {
        let (line, paper) = match sketch.context.budget.color_scheme() {
            ColorScheme::Light => (Color::BLACK, Color::WHITE),
            ColorScheme::Dark => (Color::WHITE, Color::BLACK),
        };
        let style = sketch.skin.find(&["wireDiagram"]);
        Self {
            line,
            paper,
            name: set_font(&style, NAME_SIZE, line),
            label: set_font(&style, LABEL_SIZE, line),
        }
    }

    fn color(&self, color: WireColor) -> Color {
        find_color(color).unwrap_or(self.line)
    }
}

fn find_color(color: WireColor) -> Option<Color> {
    match color {
        WireColor::Default => None,
        WireColor::Rgb(color) => Some(Color::from_rgb(color.0)),
    }
}

fn set_font(style: &Style, size: u16, color: Color) -> Style {
    let font = super::style::Font {
        size,
        color: super::style::Color(u32::from_be_bytes([0, color.red, color.green, color.blue])),
        ..style.font.clone()
    };
    Style {
        font,
        ..style.clone()
    }
}

/// Where everything stands.
struct Board<'a> {
    model: &'a Wire,
    /// Widths and heights.
    sizes: Vec<Point>,
    /// The top left corners on the page.
    corners: Vec<Point>,
    /// The printed texts of each block, from its corner.
    prints: Vec<Vec<(Point, Words)>>,
}

/// The blocks and texts of one block, from its corner.
struct Contents {
    size: Point,
    children: Vec<(usize, Point)>,
    prints: Vec<(Point, Words)>,
}

struct Cursor {
    at: Point,
    /// The height of the block that was put there last.
    passed: f64,
}

impl Cursor {
    fn move_by(self, x: f64, y: f64) -> Self {
        Self {
            at: Point::new(self.at.x + x, self.at.y + y),
            ..self
        }
    }

    fn pass(self) -> Self {
        let passed = self.passed;
        Self { passed: 0., ..self }.move_by(0., passed)
    }
}

impl<'a> Board<'a> {
    fn place(model: &'a Wire, sketch: &mut Sketch<'_, '_>, ink: &Ink) -> Result<Self, RenderError> {
        let count = model.blocks.len();
        sketch.context.budget.charge(count)?;
        let mut sizes = vec![Point::new(0., 0.); count];
        let mut corners = sizes.clone();
        let mut prints = vec![Vec::new(); count];
        // A block comes before the blocks inside it.
        for id in (0..count).rev() {
            let contents = arrange((model, id), &sizes, (sketch, ink))?;
            sizes[id] = contents.size;
            prints[id] = contents.prints;
            for (child, at) in contents.children {
                corners[child] = at;
            }
        }
        for id in 1..count {
            let (at, above) = (corners[id], corners[model.blocks[id].parent]);
            corners[id] = Point::new(above.x + at.x, above.y + at.y);
        }
        Ok(Self {
            model,
            sizes,
            corners,
            prints,
        })
    }

    fn find(&self, block: usize, position: Position) -> Point {
        let (corner, size) = (self.corners[block], self.sizes[block]);
        Point::new(
            corner.x + size.x * position.x.share + position.x.shift,
            corner.y + size.y * position.y.share + position.y.shift,
        )
    }

    fn draw_block(
        &self,
        sketch: &mut Sketch<'_, '_>,
        id: usize,
        ink: &Ink,
    ) -> Result<(), RenderError> {
        let (block, corner, size) = (&self.model.blocks[id], self.corners[id], self.sizes[id]);
        let mut shapes = Vec::new();
        if id > 0 {
            let look = scene::Style {
                fill: find_color(block.color).map(Into::into),
                stroke: Some(Stroke::solid(ink.line, 1.)),
            };
            shapes.push(draw_box(area(corner.x, corner.y, size.x, size.y), 0., look));
        }
        let place =
            |(at, words): &(Point, Words)| words.at(Point::new(corner.x + at.x, corner.y + at.y));
        shapes.extend(self.prints[id].iter().map(place));
        if id > 0 {
            let name = sketch.plain_words(&block.local.replace('_', " "), &ink.name)?;
            shapes.push(name.at(Point::new(corner.x + NAME_INSET, corner.y)));
        }
        let owner = if block.parent > 0 {
            format!("w{}", block.parent)
        } else {
            String::new()
        };
        sketch.add_element(Element {
            name: block.key.clone(),
            owner,
            shapes,
            ..Element::new(format!("w{id}"), "wire-block")
        })
    }

    fn draw_spots(&self, sketch: &mut Sketch<'_, '_>) -> Result<(), RenderError> {
        for spot in &self.model.spots {
            let at = self.find(spot.block, spot.at);
            let color = find_color(spot.color).unwrap_or(Color::from_rgb(0xff0000));
            let look = scene::Style::filled(color).with_stroke(Stroke::solid(color, 1.));
            let circle = draw_ellipse(area(at.x - 2., at.y - 2., SPOT, SPOT), look);
            sketch.add("wire-spot", vec![circle])?;
        }
        Ok(())
    }

    fn draw_links(&self, sketch: &mut Sketch<'_, '_>, ink: &Ink) -> Result<(), RenderError> {
        let count = self.model.blocks.len();
        let mut next: [Vec<Option<Point>>; 2] = [vec![None; count], vec![None; count]];
        for (id, link) in self.model.links.iter().enumerate() {
            let slot =
                &mut next[usize::from(link.style.orientation == Orientation::Vertical)][link.from];
            let start = self.find_start(link, *slot);
            *slot = Some(step_aside(start, link));
            let run = Run {
                link,
                start,
                end: self.corners[link.to],
                color: ink.color(link.color),
                paper: ink.paper,
            };
            let mut shapes = run.draw();
            shapes.extend(run.label(sketch, ink)?);
            let orientation = match link.style.orientation {
                Orientation::Horizontal => "horizontal",
                Orientation::Vertical => "vertical",
            };
            sketch.add_element(Element {
                name: orientation.into(),
                owner: format!("w{}", link.from),
                target: format!("w{}", link.to),
                shapes,
                ..Element::new(format!("wl{id}"), "wire-link")
            })?;
        }
        Ok(())
    }

    fn find_start(&self, link: &Link, next: Option<Point>) -> Point {
        if let Some(anchor) = link.anchor {
            return self.find(link.from, anchor);
        }
        let (corner, size) = (self.corners[link.from], self.sizes[link.from]);
        next.unwrap_or(match link.style.orientation {
            Orientation::Horizontal => Point::new(corner.x + size.x, corner.y + FIRST_WIRE),
            Orientation::Vertical => Point::new(corner.x + FIRST_WIRE, corner.y + size.y),
        })
    }
}

/// Where the next wire of the same block starts.
fn step_aside(start: Point, link: &Link) -> Point {
    let step = match link.style.kind {
        LinkType::Normal => 15.,
        LinkType::Bus => 25.,
    };
    match link.style.orientation {
        Orientation::Horizontal => Point::new(start.x, start.y + step),
        Orientation::Vertical => Point::new(start.x + step, start.y),
    }
}

fn arrange(
    (model, id): (&Wire, usize),
    sizes: &[Point],
    (sketch, ink): (&mut Sketch<'_, '_>, &Ink),
) -> Result<Contents, RenderError> {
    let block = &model.blocks[id];
    let mut cursor = Cursor {
        at: Point::new(GAP, GAP),
        passed: 0.,
    };
    let (mut natural, mut children, mut prints) = (Point::new(0., 0.), Vec::new(), Vec::new());
    for placement in &block.placements {
        sketch.context.budget.charge(1)?;
        cursor = match placement {
            Placement::Child(child) => {
                let there = cursor.move_by(0., GAP).pass();
                let size = sizes[*child];
                children.push((*child, there.at));
                natural = Point::new(
                    natural.x.max(there.at.x + size.x + GAP),
                    natural.y.max(there.at.y + size.y + GAP),
                );
                Cursor {
                    passed: size.y,
                    ..there
                }
                .move_by(0., GAP)
            }
            Placement::Column => Cursor {
                at: Point::new(natural.x + GAP, GAP),
                passed: 0.,
            },
            Placement::Goto(x, y) => Cursor {
                at: Point::new(*x, *y),
                passed: 0.,
            },
            Placement::Move(x, y) => cursor.move_by(*x, *y),
            Placement::Print(text) => {
                let words = sketch.words(text, &ink.label)?;
                let (there, height) = (cursor.pass(), words.height);
                prints.push((there.at, words));
                there.move_by(0., height)
            }
        };
    }
    let size = match block.size {
        Size::Forced(width, height) => Point::new(width as f64, height as f64),
        Size::Auto if children.is_empty() && id > 0 => Point::new(SIDE, SIDE),
        Size::Auto => natural,
    };
    Ok(Contents {
        size,
        children,
        prints,
    })
}

/// A wire from the side of a block to the corner of another.
struct Run<'a> {
    link: &'a Link,
    start: Point,
    end: Point,
    color: Color,
    paper: Color,
}

impl Run<'_> {
    /// The point `along` the wire and `beside` it, to the right or below.
    fn point(&self, along: f64, beside: f64) -> Point {
        match self.link.style.orientation {
            Orientation::Horizontal => Point::new(self.start.x + along, self.start.y + beside),
            Orientation::Vertical => Point::new(self.start.x + beside, self.start.y + along),
        }
    }

    fn length(&self) -> f64 {
        match self.link.style.orientation {
            Orientation::Horizontal => self.end.x - self.start.x,
            Orientation::Vertical => self.end.y - self.start.y,
        }
    }

    fn has_head_at_start(&self) -> bool {
        matches!(
            self.link.style.direction,
            Direction::Reverse | Direction::Both
        )
    }

    fn has_head_at_end(&self) -> bool {
        matches!(
            self.link.style.direction,
            Direction::Forward | Direction::Both
        )
    }

    fn draw(&self) -> Vec<Shape> {
        match self.link.style.kind {
            LinkType::Normal => self.draw_arrow(),
            LinkType::Bus => vec![self.draw_bus()],
        }
    }

    fn draw_arrow(&self) -> Vec<Shape> {
        let line = Stroke::solid(self.color, 1.);
        let head = |tip: f64, back: f64| {
            let corners = [
                self.point(tip, 0.),
                self.point(tip + back, -HEAD),
                self.point(tip + back, HEAD),
            ];
            draw_polygon(
                &corners,
                scene::Style::filled(self.color).with_stroke(line.clone()),
            )
        };
        let (from, to) = (1., self.length() - 1.);
        let forward = self.has_head_at_end().then(|| head(to - 1., -HEAD));
        let back = self.has_head_at_start().then(|| head(from, HEAD));
        let shaft = draw_line(&[self.point(from, 0.), self.point(to, 0.)], line.clone());
        forward.into_iter().chain(back).chain([shaft]).collect()
    }

    fn draw_bus(&self) -> Shape {
        let (from, to) = (1., self.length() - 1.);
        let side = |along: f64, tip: f64| {
            [
                (along, BUS),
                (along, BUS + HEAD),
                (tip, BUS / 2.),
                (along, -HEAD),
                (along, 0.),
            ]
        };
        let end = if self.has_head_at_end() {
            side(to - BUS_HEAD, to).to_vec()
        } else {
            vec![(to, BUS), (to, 0.)]
        };
        let start = if self.has_head_at_start() {
            side(from + BUS_HEAD, from).into_iter().rev().collect()
        } else {
            vec![(from, 0.), (from, BUS)]
        };
        let corners: Vec<_> = start
            .into_iter()
            .chain(end)
            .map(|(x, y)| self.point(x, y))
            .collect();
        let look = scene::Style::filled(self.paper).with_stroke(Stroke::solid(self.color, 1.));
        draw_polygon(&corners, look)
    }

    /// The text of a wire; one that goes down shows none.
    fn label(&self, sketch: &mut Sketch<'_, '_>, ink: &Ink) -> Result<Vec<Shape>, RenderError> {
        let is_shown = self.link.style.orientation == Orientation::Horizontal;
        if self.link.label.is_empty() || !is_shown {
            return Ok(Vec::new());
        }
        let words = sketch.words(
            &self.link.label,
            &set_font(&ink.label, LABEL_SIZE, self.color),
        )?;
        let room = self.length() - words.width;
        let x = match self.link.style.direction {
            Direction::Forward => 4.,
            Direction::Reverse => room - 4.,
            Direction::None | Direction::Both => room / 2.,
        };
        let y = match self.link.style.kind {
            LinkType::Normal => -words.height / 2.,
            LinkType::Bus => (BUS - words.height) / 2.,
        };
        let at = self.point(x, y);
        let ground = area(at.x, at.y, words.width, words.height);
        let ground =
            matches!(self.link.style.kind, LinkType::Normal).then(|| fill_box(ground, self.paper));
        Ok(ground.into_iter().chain([words.at(at)]).collect())
    }
}
