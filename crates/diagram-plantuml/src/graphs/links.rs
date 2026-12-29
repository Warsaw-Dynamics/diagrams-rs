//! Draws links: their lines, heads and texts.
//! Follows PlantUML MIT SvekEdge and CommandLinkClass. Copyright 2009-2024 Arnaud Roques.
use super::{
    block::{Block, closed, path, rect, reserve},
    figure::Artist,
    heads::{self, End as LinkEnd, Ink},
    look::{DASHED, DOTTED, Dress},
    members::{MemberKind, find_visibility},
    model::{End, Link, Pointer},
    roles,
    route::Course,
    svek::{plan::Size, solution::Route},
    syntax::{Head, Line, Side},
    typeset::Manner,
};
use crate::{
    RenderError,
    scene::{Brush, Color, Point, Rect, Shape, Stroke, Style as Painted},
    style::{
        Font,
        color::{ColorScheme, parse},
        setting::Alignment,
        sheet::Style,
    },
};

/// The texts of a link, set and measured.
#[derive(Clone, Debug, Default)]
pub(super) struct Texts {
    pub label: Option<Block>,
    pub tail: Option<Block>,
    pub head: Option<Block>,
    /// Roles that stand across the line from the texts of its ends.
    pub tail_role: Option<Block>,
    pub head_role: Option<Block>,
    /// The boxes of qualifiers, which push the ends of the line off the elements.
    pub tail_key: Option<Block>,
    pub head_key: Option<Block>,
    /// The triangle for the reading direction, which turns with the line.
    sign: Option<Sign>,
    pub sizes: TextSizes,
}

/// The triangle beside a label that shows the reading direction.
#[derive(Clone, Debug)]
struct Sign {
    centre: Point,
    pointer: Pointer,
    font: Font,
}

/// The sizes of the texts without room around them.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TextSizes {
    pub label: Option<Size>,
    pub tail: Option<Size>,
    pub head: Option<Size>,
    pub tail_role: Option<Size>,
    pub head_role: Option<Size>,
}

/// An outline that leaves room beside its tab.
#[derive(Clone, Copy, Debug)]
pub(super) struct Folder {
    pub corner: Point,
    pub tab: super::symbols::Tab,
}

impl Folder {
    /// How far a line that ends at `end` has to go on to reach the outline.
    pub fn find_gap(&self, end: Point) -> Point {
        Point::new(
            0.,
            self.tab
                .find_gap(Point::new(end.x - self.corner.x, end.y - self.corner.y)),
        )
    }
}

/// Where a link goes, and the elements at its ends.
pub(super) struct LinkPlace<'a> {
    pub route: &'a Route,
    /// The folders at its start and its end.
    pub folders: [Option<Folder>; 2],
    pub around: Vec<Rect>,
    /// How far the boxes of its qualifiers stand aside.
    pub key_moves: [f64; 2],
}

impl LinkPlace<'_> {
    /// The side next to `point` of the element at the start (0) or the end (1).
    fn side_at(&self, end: usize, point: Point) -> Option<Side> {
        let [tail, head] = self.around.as_slice() else {
            return None;
        };
        let area = if end == 0 { tail } else { head };
        let ways = [
            (Side::Top, area.y),
            (Side::Bottom, area.bottom()),
            (Side::Right, area.right()),
            (Side::Left, area.x),
        ];
        let measure = |(side, at): (Side, f64)| match side {
            Side::Top | Side::Bottom => (side, (at - point.y).abs()),
            Side::Left | Side::Right => (side, (at - point.x).abs()),
        };
        ways.map(measure)
            .into_iter()
            .min_by(|one, other| one.1.total_cmp(&other.1))
            .map(|(side, _)| side)
    }

    /// How far the start and the end of `course` go on to reach folders.
    fn find_gaps(&self, course: &Course) -> [Point; 2] {
        let gap = |folder: Option<Folder>, end| {
            folder.map_or(Point::default(), |folder| folder.find_gap(end))
        };
        let [tail, head] = self.folders;
        let start = gap(tail, course.start());
        [start, gap(head, course.with_start_moved(start).end())]
    }
}

/// Around the label of a link, and of one from an element to itself.
pub(super) const LABEL_MARGIN: f64 = 1.;
const LOOP_MARGIN: f64 = 6.;
/// In the box of a qualifier.
const KEY_MARGIN: (f64, f64) = (2., 1.);

fn measure(block: &Block) -> Size {
    Size::new(block.width, block.height)
}

/// PlantUML counts the space around a label as drawn.
fn count_whole(label: Block) -> Block {
    let size = (label.width, label.height);
    label.with([reserve((0., 0.), size)])
}

/// The label with the note on the link at one of its sides.
fn join_note(label: Option<Size>, note: Option<(Side, Size)>) -> Option<Size> {
    let Some((side, note)) = note else {
        return label;
    };
    let label = label.unwrap_or_default();
    Some(match side {
        Side::Left | Side::Right => {
            Size::new(label.width + note.width, label.height.max(note.height))
        }
        Side::Top | Side::Bottom => {
            Size::new(label.width.max(note.width), label.height + note.height)
        }
    })
}

impl Artist<'_, '_> {
    pub fn set_link_texts(&mut self, link: &Link) -> Result<Texts, RenderError> {
        let style = self.link_style(link);
        let manner = Manner::of(&style).aligned(Alignment::Center).name();
        let label = self.set_label(link, &manner)?;
        let margin = if link.is_loop() {
            LOOP_MARGIN
        } else {
            LABEL_MARGIN
        };
        let label = label.map(|label| count_whole(label.padded(margin, margin)));
        let (label, sign) = add_sign((label, link.pointer), &manner.font);
        let text = label.as_ref().map(measure);
        let mut note_size = None;
        let label = match &link.note {
            Some(note) => {
                let side = note.side;
                let note = self
                    .draw_link_note(&note.lines, &note.colors)?
                    .padded(5., 5.);
                note_size = Some((side, measure(&note)));
                Some(match (side, label) {
                    (_, None) => note,
                    (Side::Left, Some(label)) => Block::row(vec![note, label]),
                    (Side::Right, Some(label)) => Block::row(vec![label, note]),
                    (Side::Top, Some(label)) => Block::stack(vec![note, label], Alignment::Center),
                    (Side::Bottom, Some(label)) => {
                        Block::stack(vec![label, note], Alignment::Center)
                    }
                })
            }
            None => label,
        };
        let sign = sign.map(|sign| sign.beside_note(text.unwrap_or_default(), note_size));
        let names = [self.diagram_name(), "arrow", "cardinality"];
        let small = self.typesetter.look.style(&names, &link.stereotypes);
        let small = Manner::of(&small).aligned(Alignment::Center);
        let [tail, tail_role, head, head_role] = [
            &link.tail.label,
            &link.tail.role,
            &link.head.label,
            &link.head.role,
        ]
        .map(|text| {
            text.as_ref()
                .map(|text| self.typesetter.set(text, &small))
                .transpose()
        });
        let (tail, tail_role, head, head_role) = (tail?, tail_role?, head?, head_role?);
        let sizes = TextSizes {
            label: join_note(text, note_size),
            tail: tail.as_ref().map(measure),
            head: head.as_ref().map(measure),
            tail_role: tail_role.as_ref().map(measure),
            head_role: head_role.as_ref().map(measure),
        };
        let sides = |text: Option<Block>, role: Option<Block>| match text {
            Some(text) => (Some(text), role),
            None => (role, None),
        };
        let ((tail, tail_role), (head, head_role)) =
            (sides(tail, tail_role), sides(head, head_role));
        Ok(Texts {
            sizes,
            label,
            tail,
            head,
            tail_role,
            head_role,
            tail_key: self.draw_end_key(&link.tail)?,
            head_key: self.draw_end_key(&link.head)?,
            sign,
        })
    }

    fn draw_end_key(&mut self, end: &End) -> Result<Option<Block>, RenderError> {
        end.qualifier
            .as_ref()
            .map(|key| self.draw_key(key))
            .transpose()
    }

    /// The box of a qualifier.
    pub fn draw_key(&mut self, text: &str) -> Result<Block, RenderError> {
        let names = [self.diagram_name(), "class", "qualified"];
        let style = self.typesetter.look.style::<&str>(&names, &[]);
        let text = self.typesetter.set(text, &Manner::of(&style).name())?;
        let text = text.padded(KEY_MARGIN.0, KEY_MARGIN.1);
        let style = Style {
            line_thickness: 0.5,
            ..style
        };
        let size = (text.width, text.height);
        Ok(text.over([rect(0., 0., size, super::look::paint(&style))]))
    }

    fn set_label(&mut self, link: &Link, manner: &Manner) -> Result<Option<Block>, RenderError> {
        let text = link.label.as_ref();
        text.map(|label| self.set_marked(label, manner)).transpose()
    }

    /// A label may begin with the visibility of the attribute that the link stands for.
    fn set_marked(&mut self, label: &str, manner: &Manner) -> Result<Block, RenderError> {
        let mark = find_visibility(label).filter(|_| !self.shows_marks_as_text());
        let Some(mark) = mark else {
            return self.typesetter.set(label, manner);
        };
        let icon = self.draw_mark(mark, MemberKind::Field);
        let icon = Block::space(12., 13.).with(icon.at(0., 2.));
        let text = self.typesetter.set(label[1..].trim(), manner)?;
        Ok(Block::row(vec![icon, text]))
    }

    /// The style of a link with what stands in its brackets.
    pub fn link_style(&self, link: &Link) -> Style {
        let names = [self.diagram_name(), "arrow"];
        let style = self.typesetter.look.style(&names, &link.stereotypes);
        let style = match link.line {
            Line::Solid => style,
            Line::Dashed => Style {
                line_style: DASHED.into(),
                ..style
            },
            Line::Dotted => Style {
                line_style: DOTTED.into(),
                ..style
            },
            Line::Bold => Style {
                line_thickness: style.line_thickness.max(2.),
                ..style
            },
        };
        split_styles(link)
            .filter(|(line, word)| *line == 0 || !is_color(word))
            .fold(style, |style, (_, word)| wear_word(style, word))
    }

    /// The line and heads of a link along its course.
    pub fn draw_link(&self, link: &Link, (texts, place): (&Texts, &LinkPlace<'_>)) -> Vec<Shape> {
        let style = self.link_style(link);
        let ink = Ink {
            color: style.head_color,
            width: style.line_thickness,
            paper: self.paper(),
        };
        let course = find_course((texts, link), place);
        let backwards = course.reversed();
        let from_start = backwards.end_direction();
        let room = heads::length(link.tail_mark);
        let begun = course.with_start_moved(Point::new(-from_start.x * room, -from_start.y * room));
        let end = LinkEnd {
            tip: begun.end(),
            direction: begun.end_direction(),
            side: place.side_at(1, begun.end()),
        };
        let cut = begun.shortened(heads::length(link.head_mark));
        let stroke = Stroke::solid(style.line_color, style.line_thickness)
            .with_dash(style.line_style.to_vec());
        let [tail_gap, head_gap] = place.find_gaps(&cut);
        let line = cut.with_start_moved(tail_gap).with_end_moved(head_gap);
        let mut shapes = vec![path(line.segments(), Painted::stroked(stroke.clone()))];
        let moved = |shape: Shape, by: Point| shape.translated(by);
        let start = LinkEnd {
            tip: course.start(),
            direction: from_start,
            side: place.side_at(0, course.start()),
        };
        let tail = heads::draw(link.tail_mark, &start, &ink);
        shapes.extend(tail.into_iter().map(|shape| moved(shape, tail_gap)));
        let head = heads::draw(link.head_mark, &end, &ink);
        shapes.extend(head.into_iter().map(|shape| moved(shape, head_gap)));
        shapes.extend(find_more_colors(link).zip(1..).map(|(color, at)| {
            let stroke = Stroke {
                brush: color.into(),
                ..stroke.clone()
            };
            let aside = Point::new(2. * f64::from(at), 2. * f64::from(at));
            path(line.segments(), Painted::stroked(stroke)).translated(aside)
        }));
        let symbols = link.middle.into_iter();
        shapes.extend(symbols.flat_map(|symbol| heads::draw_middle(symbol, cut.middle(), &ink)));
        shapes
    }

    /// The colour behind the diagram.
    fn paper(&self) -> Color {
        match self.typesetter.look.chosen_background(&["document"]) {
            Some(Brush::Solid(color)) if color.alpha == 255 => color,
            _ => Color::WHITE,
        }
    }

    pub fn draw_texts(&self, (texts, link): (&Texts, &Link), place: &LinkPlace<'_>) -> Vec<Shape> {
        let route = place.route;
        let tail_role = place_role(
            (&texts.tail, &texts.tail_role),
            route.tail,
            (&route.course, &place.around),
        );
        let backwards = route.course.reversed();
        let head_role = place_role(
            (&texts.head, &texts.head_role),
            route.head,
            (&backwards, &place.around),
        );
        let pairs = [
            (&texts.label, route.label),
            (&texts.tail, route.tail),
            (&texts.tail_role, tail_role),
            (&texts.head, route.head),
            (&texts.head_role, head_role),
        ];
        let mut shapes = place_keys((texts, link), place);
        if let (Some(sign), Some(corner)) = (&texts.sign, route.label) {
            shapes.push(sign.draw(find_way((texts, link), place)).translated(corner));
        }
        for (block, corner) in pairs {
            if let (Some(block), Some(corner)) = (block, corner) {
                shapes.extend(block.clone().at(corner.x, corner.y));
            }
        }
        shapes
    }
}

/// The course between the boxes at its ends, with the heads.
fn find_course((texts, link): (&Texts, &Link), place: &LinkPlace<'_>) -> Course {
    // The start of a line follows the box, its end does not.
    let start = Point::new(place.key_moves[0], 0.);
    push_ends(link, texts, &place.route.course).with_start_moved(start)
}

/// From the start of the line between its heads to its end.
fn find_way((texts, link): (&Texts, &Link), place: &LinkPlace<'_>) -> Point {
    let course = find_course((texts, link), place)
        .shortened(heads::length(link.head_mark))
        .reversed();
    let course = course.shortened(heads::length(link.tail_mark)).reversed();
    if link.is_loop() {
        // PlantUML takes the angle at the start for one from the vertical.
        let back = course.reversed().end_direction();
        return Point::new(-back.y, -back.x);
    }
    let (start, end) = (course.start(), course.end());
    Point::new(end.x - start.x, end.y - start.y)
}

/// The course with its ends moved to the far sides of the qualifiers there.
fn push_ends(link: &Link, texts: &Texts, course: &Course) -> Course {
    let is_level = link.length == 1;
    let way = |key: &Option<Block>, mark: Head, sign: f64| {
        // PlantUML makes room only where the line has a head.
        key.as_ref()
            .filter(|_| mark != Head::None)
            .map_or(Point::default(), |key| match is_level {
                true => Point::new(sign * key.width, 0.),
                false => Point::new(0., sign * key.height),
            })
    };
    course
        .with_start_moved(way(&texts.tail_key, link.tail_mark, 1.))
        .with_end_moved(way(&texts.head_key, link.head_mark, -1.))
}

/// The boxes of qualifiers between the elements and the ends of the line.
fn place_keys((texts, link): (&Texts, &Link), place: &LinkPlace<'_>) -> Vec<Shape> {
    /// The box covers the border of the element.
    const OVERLAP: f64 = 0.5;
    let is_level = link.length == 1;
    let course = &place.route.course;
    let ends = [
        (&texts.tail_key, course.start(), true),
        (&texts.head_key, course.end(), false),
    ];
    let boxes =
        ends.into_iter()
            .zip(place.key_moves)
            .filter_map(|((key, end, is_after), aside)| {
                let key = key.as_ref()?;
                let before = |size: f64| if is_after { 0. } else { OVERLAP - size };
                let (x, y) = match is_level {
                    true => (before(key.width), -key.height / 2.),
                    false => (-key.width / 2., before(key.height)),
                };
                Some(key.clone().at(end.x + x + aside, end.y + y))
            });
    boxes.flatten().collect()
}

/// The corner of a role across the line from the text at the same end, which `course` starts at.
fn place_role(
    (text, role): (&Option<Block>, &Option<Block>),
    corner: Option<Point>,
    (course, around): (&Course, &[Rect]),
) -> Option<Point> {
    let text = Rect::new(corner?, text.as_ref()?.width, text.as_ref()?.height);
    let role = measure(role.as_ref()?);
    Some(roles::find_place(role, text, (course, around)))
}

/// The words of a link's style, each with the number of the line it is for: `[#red,bold;#blue]` draws two.
fn split_styles(link: &Link) -> impl Iterator<Item = (usize, &str)> {
    let lines = link
        .styles
        .iter()
        .flat_map(|styles| styles.split(';').enumerate());
    lines.flat_map(|(line, words)| words.split(',').map(move |word| (line, word.trim())))
}

fn is_color(word: &str) -> bool {
    word.starts_with('#')
}

/// The colours of the lines beside the first.
fn find_more_colors(link: &Link) -> impl Iterator<Item = Color> {
    let more = split_styles(link).filter(|(line, word)| *line > 0 && is_color(word));
    more.filter_map(|(_, word)| parse(word.trim_start_matches('#'), ColorScheme::Light))
}

/// One word of `[#red,dashed,thickness=2]`.
fn wear_word(style: Style, word: &str) -> Style {
    let word = word.trim();
    match word {
        "dashed" => {
            return Style {
                line_style: DASHED.into(),
                ..style
            };
        }
        "dotted" => {
            return Style {
                line_style: DOTTED.into(),
                ..style
            };
        }
        "plain" => {
            return Style {
                line_style: [].into(),
                ..style
            };
        }
        "bold" => {
            return Style {
                line_thickness: 2.,
                ..style
            };
        }
        _ => {}
    }
    if let Some(width) = word
        .strip_prefix("thickness=")
        .and_then(|width| width.parse::<f64>().ok())
        .filter(|width| width.is_finite())
    {
        return Style {
            line_thickness: width.clamp(0., 50.),
            ..style
        };
    }
    if word.starts_with("text:") {
        return Dress::read(&[word.to_owned()], &[]).wear(style);
    }
    match word
        .strip_prefix('#')
        .and_then(|color| parse(color, ColorScheme::Light))
    {
        Some(color) => Style {
            line_color: color,
            head_color: color,
            ..style
        },
        None => style,
    }
}

/// Room for the sign of a `pointer` before the label.
fn add_sign(
    (label, pointer): (Option<Block>, Option<Pointer>),
    font: &Font,
) -> (Option<Block>, Option<Sign>) {
    let Some(pointer) = pointer else {
        return (label, None);
    };
    let size = f64::from(font.size);
    let row = Block::row(vec![Block::space(size, size), label.unwrap_or_default()]);
    let centre = Point::new(find_sign_radius(font), row.height / 2.);
    (
        Some(row),
        Some(Sign {
            centre,
            pointer,
            font: font.clone(),
        }),
    )
}

/// PlantUML counts in whole pixels here.
fn find_sign_radius(font: &Font) -> f64 {
    ((f64::from(font.size) * 0.8).trunc() / 2.).trunc()
}

impl Sign {
    /// The sign of a label of size `label` that got a note at one of its sides.
    fn beside_note(self, label: Size, note: Option<(Side, Size)>) -> Self {
        let Some((side, note)) = note else {
            return self;
        };
        let (across, down) = (
            (note.width - label.width).max(0.) / 2.,
            (note.height - label.height).max(0.) / 2.,
        );
        let (x, y) = match side {
            Side::Left => (note.width, down),
            Side::Right => (0., down),
            Side::Top => (across, note.height),
            Side::Bottom => (across, 0.),
        };
        Self {
            centre: Point::new(self.centre.x + x, self.centre.y + y),
            ..self
        }
    }

    /// Points along a line that leads `forward`.
    fn draw(&self, forward: Point) -> Shape {
        let forward = match self.pointer {
            Pointer::ToHead => forward,
            Pointer::ToTail => Point::new(-forward.x, -forward.y),
        };
        let angle = forward.y.atan2(forward.x);
        let radius = find_sign_radius(&self.font);
        let corner = |turn: f64| {
            let (sin, cos) = (angle + turn.to_radians()).sin_cos();
            (self.centre.x + radius * cos, self.centre.y + radius * sin)
        };
        let color: Color = self.font.color.into();
        let style = Painted::filled(color).with_stroke(Stroke::solid(color, 1.));
        closed(&[corner(0.), corner(-144.), corner(144.)], style)
    }
}
