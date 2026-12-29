//! The shapes of an SVG picture in a form that does not depend on how its painter wrote them.
use crate::look::{self, Look};
use base64::Engine;
use roxmltree::{Document, Node};

/// Numbers closer than this belong to the same place: PlantUML writes three decimals.
const SAME: f64 = 0.002;
/// Above and below the baseline in Noto Sans, for a font of size 1.
const ASCENT: f64 = 1.069;
const DESCENT: f64 = 0.293;
/// A corner this many pixels or less away from the straight line between its neighbours is not a corner.
const FLAT: f64 = 0.02;

/// What two drawings of one icon may differ by at its edges.
const ICON_EDGE: f64 = 1.;

/// An outline with so many corners is drawn by hand: whether one of them is flat is chance.
const HAND_DRAWN: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// What two pictures match shapes by: the kind and, for texts, the words.
    pub key: String,
    pub place: Vec<f64>,
    pub size: Vec<f64>,
    /// `None` where the picture does not tell.
    pub look: Option<Look>,
}

impl Item {
    pub fn is_image(&self) -> bool {
        self.key == "image"
    }

    /// Whether the text is one letter and `outline` a shape of its size at its place.
    pub fn is_letter_of(&self, outline: &Self) -> bool {
        let is_letter = self
            .key
            .strip_prefix("text ")
            .is_some_and(|words| words.chars().count() == 1);
        let ([x, baseline], [size, ..], Some([left, top, right, bottom])) = (
            self.place.as_slice(),
            self.size.as_slice(),
            outline.bounds(),
        ) else {
            return false;
        };
        let slack = size / 4.;
        let is_outline = outline.key == "curve" || outline.key.starts_with("polygon");
        let is_near = (left - x).abs() < slack && (bottom - baseline).abs() < slack;
        is_letter && is_outline && is_near && right - left < *size && bottom - top < *size
    }

    /// Whether the shape lies in the box of an image.
    pub fn is_inside(&self, image: &Self) -> bool {
        let (Some(inner), Some(outer)) = (self.bounds(), image.bounds()) else {
            return false;
        };
        let is_after = |axis: usize| inner[axis] >= outer[axis] - ICON_EDGE;
        let is_before = |axis: usize| inner[axis] <= outer[axis] + ICON_EDGE;
        is_after(0) && is_after(1) && is_before(2) && is_before(3)
    }

    /// The left, upper, right and lower side of a shape; of texts there is none.
    pub fn bounds(&self) -> Option<[f64; 4]> {
        match (
            self.key.as_str(),
            self.place.as_slice(),
            self.size.as_slice(),
        ) {
            ("rect" | "curve" | "image", [x, y], [width, height, ..]) => {
                Some([*x, *y, x + width, y + height])
            }
            ("ellipse", [x, y], [rx, ry]) => Some([x - rx, y - ry, x + rx, y + ry]),
            (key, place, _) if key == "line" || key.starts_with("polygon") => {
                Some(bound(place.as_chunks::<2>().0))
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// PlantUML's name for the kind of diagram, such as `SEQUENCE`.
    pub kind: Option<String>,
    pub width: f64,
    pub height: f64,
    pub background: Option<String>,
    pub items: Vec<Item>,
}

type Point = [f64; 2];

pub fn read(svg: &str) -> Result<Picture, String> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let document = Document::parse_with_options(svg, options)
        .map_err(|error| format!("not an SVG: {error}"))?;
    let root = document.root_element();
    let mut items = Vec::new();
    for child in root.children() {
        collect(child, &mut items);
    }
    let (width, height) = (number(root, "width"), number(root, "height"));
    let corner = read_corner(root);
    let is_background = |item: &Item| {
        item.key == "rect" && item.place == corner && item.size == [width, height, 0.]
    };
    let page = items.iter().rfind(|item| is_background(item));
    let background = page
        .and_then(|page| page.look.as_ref())
        .map(|look| look.fill.clone());
    let styled = property(root, "background").map(|color| look::describe_color(color, 1.));
    items.retain(|item| !is_background(item));
    for number in items
        .iter_mut()
        .flat_map(|item| item.place.iter_mut().enumerate())
    {
        *number.1 -= corner[number.0 % 2];
    }
    Ok(Picture {
        kind: root.attribute("data-diagram-type").map(String::from),
        width,
        height,
        background: background.or(styled).filter(|color| color != "none"),
        items: join_texts(put_waves_last(remove_repeated(items))),
    })
}

/// Where the visible part of the picture starts.
fn read_corner(root: Node<'_, '_>) -> Point {
    let text = root.attribute("viewBox").unwrap_or_default();
    let mut numbers = text
        .split_ascii_whitespace()
        .map(|value| value.parse().unwrap_or(0.));
    [numbers.next().unwrap_or(0.), numbers.next().unwrap_or(0.)]
}

fn collect(node: Node<'_, '_>, items: &mut Vec<Item>) {
    let before = items.len();
    collect_shapes(node, items);
    let first = before.min(items.len());
    for item in &mut items[first..] {
        let is_beside_text =
            node.is_element() && node.tag_name().name() == "text" && !item.key.starts_with("text ");
        if item.look.is_none() && !item.is_image() && item.key != "wave" && !is_beside_text {
            let look = look::read(node);
            item.look = Some(if item.key == "line" {
                look.unfilled()
            } else {
                look
            });
        }
    }
}

fn collect_shapes(node: Node<'_, '_>, items: &mut Vec<Item>) {
    match node.tag_name().name() {
        "defs" | "title" | "metadata" | "style" | "filter" => {}
        "g" | "a" => node.children().for_each(|child| collect(child, items)),
        "text" if is_invisible(node) => {}
        "text" => {
            if is_single(node) {
                // Nor the size of the ground behind them.
                items.pop_if(|ground| ground.key == "rect" && is_behind(ground, node));
            }
            items.extend(read_highlight(node));
            items.extend(read_wave_of_text(node));
            items.extend(read_text(node));
        }
        "image" if find_drawing(node).is_some() => items.extend(read_drawing(node)),
        "image" | "svg" => items.push(read_box("image", node)),
        _ if is_invisible(node) => {}
        "rect" => items.push(read_rect(node)),
        "ellipse" => items.push(read_ellipse(node, ["rx", "ry"])),
        "circle" => items.push(read_ellipse(node, ["r", "r"])),
        "line" => {
            let ends = [
                [number(node, "x1"), number(node, "y1")],
                [number(node, "x2"), number(node, "y2")],
            ];
            items.extend(describe_outline(&ends, Ending::Open));
        }
        "polygon" => items.extend(describe_outline(&read_points(node), Ending::Closed)),
        "path" | "polyline" if is_wave(node) => items.extend(read_wave(node)),
        "polyline" => {
            let points = read_points(node);
            items.extend(describe_outline(&points, find_ending(node, &points)));
        }
        "path" => items.extend(read_path(node)),
        _ => {}
    }
}

fn number(node: Node<'_, '_>, name: &str) -> f64 {
    let value = node
        .attribute(name)
        .unwrap_or_default()
        .trim()
        .trim_end_matches("px");
    value.parse().unwrap_or(0.)
}

/// An attribute or the CSS property of the same name.
pub fn property<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    let style = node.attribute("style").unwrap_or_default();
    let mut declarations = style
        .split(';')
        .filter_map(|declaration| declaration.split_once(':'));
    let styled = declarations
        .find(|(key, _)| key.trim() == name)
        .map(|(_, value)| value.trim());
    styled.or_else(|| node.attribute(name))
}

fn is_unpainted(node: Node<'_, '_>, role: &str) -> bool {
    let is_clear = |value: &str| value.parse::<f64>().is_ok_and(|opacity| opacity == 0.);
    let default = if role == "fill" { "black" } else { "none" };
    let paint = property(node, role).unwrap_or(default);
    paint == "none"
        || paint == "#00000000"
        || property(node, &format!("{role}-opacity")).is_some_and(is_clear)
}

fn is_invisible(node: Node<'_, '_>) -> bool {
    let thickness = property(node, "stroke-width").and_then(|width| width.parse::<f64>().ok());
    let has_stroke = !is_unpainted(node, "stroke") && thickness != Some(0.);
    let has_fill = node.tag_name().name() != "line" && !is_unpainted(node, "fill");
    !has_fill && !has_stroke
}

/// The SVG of a diagram inside another one.
fn find_drawing(node: Node<'_, '_>) -> Option<String> {
    let link = node
        .attribute(("http://www.w3.org/1999/xlink", "href"))
        .or(node.attribute("href"))?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(link.strip_prefix("data:image/svg+xml;base64,")?)
        .ok()?;
    let text = String::from_utf8(bytes).ok()?;
    (text.starts_with("<svg") && text.contains("lengthAdjust")).then_some(text)
}

/// The shapes of a diagram inside another one.
fn read_drawing(node: Node<'_, '_>) -> Vec<Item> {
    let Some(picture) = find_drawing(node).and_then(|text| read(&text).ok()) else {
        return Vec::new();
    };
    let corner = [number(node, "x"), number(node, "y")];
    let mut items = picture.items;
    for (index, place) in items
        .iter_mut()
        .flat_map(|item| item.place.iter_mut().enumerate())
    {
        *place += corner[index % 2];
    }
    items
}

fn is_single(node: Node<'_, '_>) -> bool {
    node.text()
        .is_some_and(|text| text.trim().chars().count() == 1)
}

/// Whether a text is as wide as `width`, as far as it tells.
fn has_width(node: Node<'_, '_>, width: f64) -> bool {
    node.attribute("textLength").is_none() || (width - number(node, "textLength")).abs() < 0.1
}

/// Whether `ground` is the painted ground of a text.
fn is_behind(ground: &Item, node: Node<'_, '_>) -> bool {
    let (Some(&[x, y]), Some(&[width, height])) =
        (ground.place.first_chunk(), ground.size.first_chunk())
    else {
        return false;
    };
    let size = number(node, "font-size");
    let is_ground = (height - (ASCENT + DESCENT) * size).abs() < 0.1 && has_width(node, width);
    is_ground
        && (x - number(node, "x")).abs() < 0.1
        && (y + ASCENT * size - number(node, "y")).abs() < 0.1
}

/// The original paints the ground of a marked text with a filter, we paint a rectangle.
fn read_highlight(node: Node<'_, '_>) -> Option<Item> {
    let size = number(node, "font-size");
    let is_known = node.attribute("filter").is_some()
        && node.attribute("textLength").is_some()
        && !is_single(node);
    is_known.then(|| Item {
        key: "rect".into(),
        place: vec![number(node, "x"), number(node, "y") - ASCENT * size],
        size: vec![number(node, "textLength"), (ASCENT + DESCENT) * size, 0.],
        look: None,
    })
}

fn read_wave_of_text(node: Node<'_, '_>) -> Option<Item> {
    let is_waved = node
        .attribute("text-decoration")
        .is_some_and(|value| value.contains("wavy"));
    is_waved.then(|| Item {
        key: "wave".into(),
        place: vec![number(node, "x")],
        size: Vec::new(),
        look: None,
    })
}

/// Whether a line only goes up and down by the same short step.
fn is_wave(node: Node<'_, '_>) -> bool {
    let points = read_line(node);
    let mut steps = points
        .windows(2)
        .map(|pair| [pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]]);
    points.len() > 3
        && is_unpainted(node, "fill")
        && steps.all(|[x, y]| is_same([x, y.abs()], [2., 2.]))
}

fn read_line(node: Node<'_, '_>) -> Vec<Point> {
    match node.tag_name().name() {
        "polyline" => read_points(node),
        _ => split_path(node.attribute("d").unwrap_or_default())
            .into_iter()
            .next()
            .map(|line| line.points)
            .unwrap_or_default(),
    }
}

/// So that they do not come between the words of a line.
fn put_waves_last(items: Vec<Item>) -> Vec<Item> {
    let (waves, others): (Vec<_>, Vec<_>) = items.into_iter().partition(|item| item.key == "wave");
    others.into_iter().chain(waves).collect()
}

/// How far a wave goes and how high it is depends on who shows the original.
fn read_wave(node: Node<'_, '_>) -> Option<Item> {
    let start = read_line(node).first().copied()?;
    Some(Item {
        key: "wave".into(),
        place: vec![start[0]],
        size: Vec::new(),
        look: None,
    })
}

fn read_text(node: Node<'_, '_>) -> Option<Item> {
    let written: String = node
        .descendants()
        .filter_map(|child| child.is_text().then(|| child.text()).flatten())
        .collect();
    let words = written.replace('\u{a0}', " ");
    if words.trim().is_empty() {
        return None;
    }
    // The original leaves out the spaces around a run and moves it past those before it.
    let before = words.len() - words.trim_start().len();
    let around = words.len() - words.trim().len();
    let font_size = number(node, "font-size");
    let space = find_space(node) * font_size;
    let mut size = vec![font_size];
    // The original does not tell the width of single letters.
    let has_length = node.attribute("textLength").is_some() && words.trim().chars().count() > 1;
    size.extend(has_length.then(|| number(node, "textLength") - space * around as f64));
    let x = number(node, "x") + space * before as f64;
    Some(Item {
        key: format!("text {}", words.split_whitespace().collect::<String>()),
        place: vec![x, number(node, "y")],
        size,
        look: None,
    })
}

/// The width of a space in the fonts of the reference pictures, for a font of size 1.
fn find_space(node: Node<'_, '_>) -> f64 {
    let family = property(node, "font-family")
        .unwrap_or_default()
        .to_ascii_lowercase();
    if family.starts_with("dejavu sans mono") || family.starts_with("mono") {
        0.602
    } else {
        0.26
    }
}

fn read_box(kind: &str, node: Node<'_, '_>) -> Item {
    Item {
        key: kind.into(),
        place: vec![number(node, "x"), number(node, "y")],
        size: vec![number(node, "width"), number(node, "height")],
        look: None,
    }
}

fn read_rect(node: Node<'_, '_>) -> Item {
    let mut item = read_box("rect", node);
    // A corner cannot be rounder than its side allows.
    let limit = item.size.iter().copied().fold(f64::INFINITY, f64::min) / 2.;
    item.size.push(number(node, "rx").min(limit));
    item
}

fn read_ellipse(node: Node<'_, '_>, radii: [&str; 2]) -> Item {
    let [rx, ry] = radii.map(|name| number(node, name));
    Item {
        key: "ellipse".into(),
        place: vec![number(node, "cx"), number(node, "cy")],
        size: vec![rx, ry],
        look: None,
    }
}

fn describe_line(from: Point, to: Point) -> Item {
    let rounded = |point: Point| point.map(|value| (value * 100.).round() as i64);
    let is_ordered = rounded(from) <= rounded(to);
    let [from, to] = if is_ordered { [from, to] } else { [to, from] };
    Item {
        key: "line".into(),
        place: [from, to].concat(),
        size: Vec::new(),
        look: None,
    }
}

fn read_points(node: Node<'_, '_>) -> Vec<Point> {
    let text = node.attribute("points").unwrap_or_default();
    let numbers: Vec<f64> = text
        .split([',', ' '])
        .filter_map(|value| value.trim().parse().ok())
        .collect();
    numbers.as_chunks::<2>().0.to_vec()
}

#[derive(Clone, Copy, PartialEq)]
enum Ending {
    Closed,
    Open,
}

/// Paint inside an open outline closes it, but not a line that lies in its own paint: the original forgets to unset the
/// fill of some lines, which shows when they are drawn by hand.
fn find_ending(node: Node<'_, '_>, points: &[Point]) -> Ending {
    if is_unpainted(node, "fill") || is_thin(points) {
        Ending::Open
    } else {
        Ending::Closed
    }
}

/// Whether many points stay near the straight line between the ends.
fn is_thin(points: &[Point]) -> bool {
    const REACH: f64 = 2.;
    const FEWEST: usize = 6;
    let [from, .., to] = points else {
        return false;
    };
    let is_open = f64::hypot(to[0] - from[0], to[1] - from[1]) > REACH;
    points.len() >= FEWEST
        && is_open
        && points
            .iter()
            .all(|point| find_distance(*point, *from, *to) <= REACH)
}

/// An open outline is its lines, an upright rectangle a rectangle and anything else a polygon.
fn describe_outline(points: &[Point], ending: Ending) -> Vec<Item> {
    let mut points = points.to_vec();
    points.dedup_by(|one, other| is_same(*one, *other));
    let returns = points.len() > 2 && is_same(points[0], points[points.len() - 1]);
    if ending == Ending::Open && !returns {
        return points
            .windows(2)
            .map(|pair| describe_line(pair[0], pair[1]))
            .collect();
    }
    if returns {
        points.pop();
    }
    if (4..HAND_DRAWN).contains(&points.len()) {
        points = drop_flat_corners(&points);
    }
    if let [from, to] = points[..] {
        return vec![describe_line(from, to)];
    }
    if points.len() < 2 {
        return Vec::new();
    }
    vec![describe_upright(&points).unwrap_or_else(|| describe_polygon(points))]
}

/// The corners of a closed outline at which it turns.
fn drop_flat_corners(points: &[Point]) -> Vec<Point> {
    let count = points.len();
    let turns = |index: &usize| {
        let (before, corner, after) = (
            points[(index + count - 1) % count],
            points[*index],
            points[(index + 1) % count],
        );
        find_distance(corner, before, after) > FLAT
    };
    (0..count)
        .filter(turns)
        .map(|index| points[index])
        .collect()
}

/// From `point` to the straight line through `from` and `to`.
fn find_distance(point: Point, from: Point, to: Point) -> f64 {
    let [away, along] = [point, to].map(|end| [end[0] - from[0], end[1] - from[1]]);
    let length = along[0].hypot(along[1]);
    if length < SAME {
        return away[0].hypot(away[1]);
    }
    cross(along, away).abs() / length
}

fn is_same(one: Point, other: Point) -> bool {
    (one[0] - other[0]).abs() < SAME && (one[1] - other[1]).abs() < SAME
}

fn describe_upright(points: &[Point]) -> Option<Item> {
    let [a, b, c, d] = points else {
        return None;
    };
    let is_side = |one: &Point, other: &Point, axis: usize| (one[axis] - other[axis]).abs() < SAME;
    let turns = |axis: usize| {
        is_side(a, b, axis)
            && is_side(b, c, 1 - axis)
            && is_side(c, d, axis)
            && is_side(d, a, 1 - axis)
    };
    let [x0, y0, x1, y1] = bound(points);
    (turns(0) || turns(1)).then(|| Item {
        key: "rect".into(),
        place: vec![x0, y0],
        size: vec![x1 - x0, y1 - y0, 0.],
        look: None,
    })
}

/// Starts at the topmost corner, so that the order of the corners does not matter.
fn describe_polygon(points: Vec<Point>) -> Item {
    let area: f64 = (0..points.len())
        .map(|index| cross(points[index], points[(index + 1) % points.len()]))
        .sum();
    let mut points = points;
    if area < 0. {
        points.reverse();
    }
    /// So that of corners at the same height the left one is first.
    const SLANT: f64 = 0.01;
    let advance = |index: &usize| points[*index][1] + points[*index][0] * SLANT;
    let first = (0..points.len())
        .min_by(|one, other| advance(one).total_cmp(&advance(other)))
        .unwrap_or(0);
    points.rotate_left(first);
    Item {
        key: format!("polygon {}", points.len()),
        place: points.concat(),
        size: Vec::new(),
        look: None,
    }
}

fn cross(one: Point, other: Point) -> f64 {
    one[0] * other[1] - one[1] * other[0]
}

fn bound(points: &[Point]) -> [f64; 4] {
    let start = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    points.iter().fold(start, |[x0, y0, x1, y1], [x, y]| {
        [x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y)]
    })
}

/// Straight subpaths as outlines, the curved ones by their bounds: painters write arcs in different ways.
fn read_path(node: Node<'_, '_>) -> Vec<Item> {
    let describe = |subpath: Subpath| {
        let ending = if subpath.is_closed {
            Ending::Closed
        } else {
            find_ending(node, &subpath.points)
        };
        if subpath.is_straight {
            return describe_outline(&subpath.points, ending);
        }
        let [x0, y0, x1, y1] = bound(&subpath.points);
        let is_curve = [x0, y0, x1, y1].iter().all(|value| value.is_finite());
        let item = Item {
            key: "curve".into(),
            place: vec![x0, y0],
            size: vec![x1 - x0, y1 - y0],
            look: None,
        };
        if is_curve { vec![item] } else { Vec::new() }
    };
    split_path(node.attribute("d").unwrap_or_default())
        .into_iter()
        .flat_map(describe)
        .collect()
}

struct Subpath {
    points: Vec<Point>,
    is_straight: bool,
    is_closed: bool,
}

fn split_path(data: &str) -> Vec<Subpath> {
    let mut subpaths: Vec<Subpath> = Vec::new();
    let mut at = [0., 0.];
    for (command, numbers) in split_commands(data) {
        let relative = command.is_ascii_lowercase();
        for values in chunk(command, &numbers) {
            if command.eq_ignore_ascii_case(&'M') || subpaths.is_empty() {
                subpaths.push(Subpath {
                    points: Vec::new(),
                    is_straight: true,
                    is_closed: false,
                });
            }
            let Some(subpath) = subpaths.last_mut() else {
                continue;
            };
            let origin = if relative { at } else { [0., 0.] };
            at = extend(
                subpath,
                at,
                (
                    command.to_ascii_uppercase(),
                    &shift(command, values, origin),
                ),
            );
        }
        if command.eq_ignore_ascii_case(&'Z')
            && let Some(subpath) = subpaths.last_mut()
        {
            subpath.is_closed = true;
            at = subpath.points.first().copied().unwrap_or(at);
        }
    }
    subpaths.retain(|subpath| subpath.points.len() > 1);
    subpaths
}

fn split_commands(data: &str) -> Vec<(char, Vec<f64>)> {
    let starts: Vec<usize> = data
        .match_indices(|ch: char| ch.is_ascii_alphabetic() && !ch.eq_ignore_ascii_case(&'e'))
        .map(|(at, _)| at)
        .collect();
    let ends = starts.iter().skip(1).copied().chain([data.len()]);
    let pattern =
        regex::Regex::new(r"[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?").expect("a number pattern");
    let numbers = |text: &str| {
        pattern
            .find_iter(text)
            .filter_map(|found| found.as_str().parse().ok())
            .collect()
    };
    starts
        .iter()
        .zip(ends)
        .map(|(start, end)| {
            (
                char::from(data.as_bytes()[*start]),
                numbers(&data[start + 1..end]),
            )
        })
        .collect()
}

fn chunk(command: char, numbers: &[f64]) -> impl Iterator<Item = &[f64]> {
    let count = match command.to_ascii_uppercase() {
        'A' => 7,
        'C' => 6,
        'S' | 'Q' => 4,
        'H' | 'V' => 1,
        _ => 2,
    };
    numbers.chunks_exact(count)
}

/// The absolute numbers of a command.
fn shift(command: char, values: &[f64], origin: Point) -> Vec<f64> {
    let add = |(index, value): (usize, &f64)| match command.to_ascii_uppercase() {
        'A' if index < 5 => *value,
        'A' => value + origin[index - 5],
        'V' => value + origin[1],
        _ => value + origin[index % 2],
    };
    values.iter().enumerate().map(add).collect()
}

/// Adds the points that bound a segment and returns its end.
fn extend(subpath: &mut Subpath, from: Point, (command, values): (char, &[f64])) -> Point {
    let point = |index: usize| [values[index], values[index + 1]];
    let (points, to) = match command {
        'H' => (vec![], [values[0], from[1]]),
        'V' => (vec![], [from[0], values[0]]),
        'C' => (bound_curve([from, point(0), point(2), point(4)]), point(4)),
        'S' => (bound_curve([from, from, point(0), point(2)]), point(2)),
        'Q' => {
            let toward = |end: Point| {
                [
                    end[0] + (values[0] - end[0]) * 2. / 3.,
                    end[1] + (values[1] - end[1]) * 2. / 3.,
                ]
            };
            (
                bound_curve([from, toward(from), toward(point(2)), point(2)]),
                point(2),
            )
        }
        'A' => (bound_arc(from, values), point(5)),
        _ => (vec![], point(0)),
    };
    // PlantUML writes the square corners of a path as arcs without a radius.
    subpath.is_straight &=
        matches!(command, 'M' | 'L' | 'H' | 'V') || (command == 'A' && values[0] == 0.);
    subpath.points.extend(points);
    subpath.points.push(to);
    to
}

/// The points where a Bézier curve turns back.
fn bound_curve(curve: [Point; 4]) -> Vec<Point> {
    let turns = [0, 1].into_iter().flat_map(|axis| {
        let [p0, p1, p2, p3] = curve.map(|point| point[axis]);
        let (a, b, c) = (
            p3 - 3. * p2 + 3. * p1 - p0,
            2. * (p2 - 2. * p1 + p0),
            p1 - p0,
        );
        solve(a, b, c)
    });
    turns
        .filter(|t| (0. ..=1.).contains(t))
        .map(|t| evaluate(curve, t))
        .collect()
}

fn solve(a: f64, b: f64, c: f64) -> Vec<f64> {
    if a.abs() < 1e-9 {
        return if b.abs() < 1e-9 {
            Vec::new()
        } else {
            vec![-c / b]
        };
    }
    let square = b * b - 4. * a * c;
    if square < 0. {
        return Vec::new();
    }
    [-1., 1.]
        .map(|sign| (-b + sign * square.sqrt()) / (2. * a))
        .to_vec()
}

fn evaluate(curve: [Point; 4], t: f64) -> Point {
    let s = 1. - t;
    let weights = [s * s * s, 3. * s * s * t, 3. * s * t * t, t * t * t];
    [0, 1].map(|axis| {
        curve
            .iter()
            .zip(weights)
            .map(|(point, weight)| point[axis] * weight)
            .sum()
    })
}

/// Of numbers with three decimals.
const ROUNDING: f64 = 0.0015;

/// The outermost points of an upright elliptic arc: the centre as in the SVG specification, F.6.5.
fn bound_arc(from: Point, values: &[f64]) -> Vec<Point> {
    let (large, sweep, to) = (values[3] != 0., values[4] != 0., [values[5], values[6]]);
    let half = [(from[0] - to[0]) / 2., (from[1] - to[1]) / 2.];
    let (rx, ry) = (values[0].abs(), values[1].abs());
    if rx == 0. || ry == 0. || (half[0] == 0. && half[1] == 0.) {
        return Vec::new();
    }
    let scale = ((half[0] / rx).powi(2) + (half[1] / ry).powi(2))
        .sqrt()
        .max(1.);
    let (rx, ry) = (rx * scale, ry * scale);
    let spread = (half[0] / rx).powi(2) + (half[1] / ry).powi(2);
    let sign = if large == sweep { -1. } else { 1. };
    // The rounding of the ends of a half circle would move its centre far.
    let rest = if (1. - spread) * rx.min(ry) < 2. * ROUNDING {
        0.
    } else {
        1. - spread
    };
    let factor = sign * (rest / spread).sqrt();
    let offset = [factor * rx * half[1] / ry, -factor * ry * half[0] / rx];
    let centre = [
        offset[0] + (from[0] + to[0]) / 2.,
        offset[1] + (from[1] + to[1]) / 2.,
    ];
    let angle = |point: Point| ((point[1] - centre[1]) / ry).atan2((point[0] - centre[0]) / rx);
    let turn = std::f64::consts::TAU;
    let (start, end) = if sweep {
        (angle(from), angle(to))
    } else {
        (angle(to), angle(from))
    };
    let length = (end - start).rem_euclid(turn);
    let quarters = (0..4).map(|quarter| f64::from(quarter) * turn / 4.);
    let passed = quarters.filter(|quarter| (quarter - start).rem_euclid(turn) <= length);
    passed
        .map(|quarter| {
            [
                centre[0] + rx * quarter.cos(),
                centre[1] + ry * quarter.sin(),
            ]
        })
        .collect()
}

/// Makes one text of those that follow each other on a line: PlantUML paints every word of a wrapped text on its own.
fn join_texts(items: Vec<Item>) -> Vec<Item> {
    let mut joined: Vec<Item> = Vec::with_capacity(items.len());
    let mut last_start = 0.;
    for item in items {
        let start = item.place.first().copied().unwrap_or(0.);
        match joined
            .last_mut()
            .and_then(|last| join_text((last, last_start), &item))
        {
            Some(both) => *joined.last_mut().expect("there is a last one") = both,
            None => joined.push(item),
        }
        last_start = start;
    }
    joined
}

/// Both texts as one, if the second begins at most two spaces after the last word of the first, which starts at
/// `last_start`. The original gives no width to single letters. The bounds
/// are odd so that no column of a table begins right at them.
fn join_text((first, last_start): (&Item, f64), second: &Item) -> Option<Item> {
    let ([x, y], [second_x, second_y]) = (first.place.as_slice(), second.place.as_slice()) else {
        return None;
    };
    let (words, more) = (
        first.key.strip_prefix("text ")?,
        second.key.strip_prefix("text ")?,
    );
    let (font, second_font) = (first.size.first()?, second.size.first()?);
    let is_next = match first.size.get(1) {
        Some(width) => (-0.01..font * 0.605).contains(&(second_x - x - width)),
        None => (0.01..font * 1.57).contains(&(second_x - last_start)),
    };
    let is_same_line = font == second_font && (y - second_y).abs() < 0.01;
    let width = second.size.get(1).map(|width| second_x + width - x);
    (is_next && is_same_line).then(|| Item {
        key: format!("text {words}{more}"),
        size: [*font].into_iter().chain(width).collect(),
        place: first.place.clone(),
        look: first
            .look
            .clone()
            .zip(second.look.clone())
            .map(|(one, other)| one.join(other)),
    })
}

/// PlantUML paints some shapes twice at the same place.
fn remove_repeated(items: Vec<Item>) -> Vec<Item> {
    let rounded = |item: &Item| {
        let numbers = item
            .place
            .iter()
            .chain(&item.size)
            .map(|value| (value * 100.).round() as i64);
        (item.key.clone(), numbers.collect::<Vec<_>>())
    };
    let mut seen = std::collections::HashMap::new();
    let mut kept: Vec<Item> = Vec::with_capacity(items.len());
    for item in items {
        let index = *seen.entry(rounded(&item)).or_insert(kept.len());
        match kept.get_mut(index) {
            Some(below) => {
                below.look = item
                    .look
                    .into_iter()
                    .chain(below.look.take())
                    .reduce(Look::over)
            }
            None => kept.push(item),
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_shapes(shapes: &str) -> Vec<Item> {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="9px" height="8">{shapes}</svg>"#
        );
        read(&svg).unwrap().items
    }

    fn assert_alike(one: &str, other: &str) {
        let (one, other) = (read_shapes(one), read_shapes(other));
        assert_eq!(one.len(), other.len(), "{one:?} {other:?}");
        for (one, other) in one.iter().zip(&other) {
            assert_eq!(one.key, other.key);
            let numbers = one
                .place
                .iter()
                .chain(&one.size)
                .zip(other.place.iter().chain(&other.size));
            assert!(
                numbers
                    .into_iter()
                    .all(|(one, other)| (one - other).abs() < 0.01),
                "{one:?} {other:?}"
            );
        }
    }

    #[test]
    fn should_read_the_same_shape_from_different_elements() {
        // given
        let pairs = [
            (
                r#"<rect x="1" y="2" width="3" height="4"/>"#,
                r#"<path d="M4,2 L4,6 L1,6 L1,2 Z"/>"#,
            ),
            (
                r#"<polyline points="0,0 5,0 5,5" fill="none" stroke="red"/>"#,
                r#"<line x1="5" x2="0" stroke="red"/><line x1="5" y1="5" x2="5" y2="0" stroke="red"/>"#,
            ),
            (
                r#"<polygon points="0,0 4,2 0,4"/>"#,
                r#"<polygon points="4,2,0,0,0,4,4,2"/>"#,
            ),
            (
                r#"<path d="M0,10 A10,10 0 0 1 20,10 L20,30"/>"#,
                r#"<path d="M0 10C0,4.477 4.477,0 10,0C15.523,0 20,4.477 20,10l0 20"/>"#,
            ),
        ];
        // when, then
        for (one, other) in pairs {
            assert_alike(one, other);
        }
    }

    #[test]
    fn should_read_the_ground_of_a_text_alike_from_a_filter() {
        // given
        let highlights = (
            r##"<text x="1" y="20" font-size="10" textLength="30" filter="url(#b)">marked</text>"##,
            r##"<rect x="1" y="9.31" width="30" height="13.62"/><text x="1" y="20" font-size="10" textLength="30">marked</text>"##,
        );
        // when, then
        assert_alike(highlights.0, highlights.1);
    }

    #[test]
    fn should_take_a_letter_for_an_outline_at_its_place_only() {
        // given
        let letter = read_shapes(r##"<text x="7" y="12" font-size="10">C</text>"##);
        let near = read_shapes(r##"<path d="M7,12 Q8,5 9,12 Z" fill="#000"/>"##);
        let far = read_shapes(r##"<path d="M47,12 Q48,5 49,12 Z" fill="#000"/>"##);
        // when, then
        assert!(letter[0].is_letter_of(&near[0]));
        assert!(!letter[0].is_letter_of(&far[0]));
    }

    #[test]
    fn should_read_the_shapes_of_a_picture_inside() {
        // given
        let inner = r#"<svg xmlns="http://www.w3.org/2000/svg" width="9px" height="9px"><text x="1" y="2" textLength="5" lengthAdjust="spacing">a</text></svg>"#;
        let link = base64::engine::general_purpose::STANDARD.encode(inner);
        let outer = format!(r#"<image x="10" y="20" href="data:image/svg+xml;base64,{link}"/>"#);
        // when, then
        assert_alike(&outer, r#"<text x="11" y="22" textLength="5">a</text>"#);
    }

    #[test]
    fn should_pass_over_what_nobody_sees() {
        // given
        let shapes = r##"<rect width="3" height="3" fill="none"/><rect width="3" height="3" fill="#000" fill-opacity="0"/>
            <line x2="4" style="stroke:none;"/><text x="1" y="1"> </text><defs><rect width="1" height="1"/></defs>"##;
        // when
        let items = read_shapes(shapes);
        // then
        assert_eq!(items, []);
    }
}
