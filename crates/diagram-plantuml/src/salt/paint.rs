//! Draws a measured wireframe.
//! Translated from PlantUML MIT salt.*. Copyright 2009-2024 Arnaud Roques.
use super::{
    measure::{
        BUTTON_EDGE, BUTTON_MARGIN, Body, CHOICE_INDENT, DROPLIST_ARROW, Entry, MENU_GAP, MenuLine,
        Panel, Sheet, Size, TAB_MARGINS, TREE_INDENT, TREE_MARGIN, Tab, Tree,
    },
    syntax::{Bars, Border, Choice, End, Mark},
};
use crate::{
    RenderControl,
    kit::draw::{Words, area, draw_box, draw_ellipse, draw_line, draw_polygon, fill_box},
    scene::{Color, Stroke, Style},
    sketch::{Point, Shape},
    style::color::ColorScheme,
};

/// The width of a scroll bar and the length of the arrow box at its ends.
const BAR: (f64, f64) = (15., 12.);
/// Between a scrolled panel and its bars.
const BAR_GAP: f64 = 4.;
const MARK_SIZE: f64 = 10.;
const DOT_SIZE: f64 = 4.;
/// PlantUML's pictures have pixels that do not touch.
const PIXEL: f64 = 0.5;

type Layer = Vec<(&'static str, Vec<Shape>)>;

/// The colours of a wireframe.
struct Palette {
    ink: Color,
    paper: Color,
    skeleton: Color,
    line: Color,
    menu: Color,
    control: Color,
}

impl Palette {
    fn of(scheme: ColorScheme) -> Self {
        let grey = |light: u32, dark: u32| match scheme {
            ColorScheme::Light => Color::from_rgb(light * 0x111111),
            ColorScheme::Dark => Color::from_rgb(dark * 0x111111),
        };
        Self {
            ink: grey(0x0, 0xf),
            paper: grey(0xf, 0x0),
            skeleton: grey(0x8, 0x8),
            line: grey(0xa, 0x6),
            menu: grey(0xd, 0x3),
            control: grey(0xe, 0x2),
        }
    }
}

pub(super) struct Painter {
    /// Once it is cancelled, panels are left out; the caller then drops the picture.
    control: RenderControl,
    palette: Palette,
    base: Layer,
    /// Open lists, which cover what is under them.
    popups: Layer,
}

impl Painter {
    pub fn new(scheme: ColorScheme, control: RenderControl) -> Self {
        Self {
            control,
            palette: Palette::of(scheme),
            base: Vec::new(),
            popups: Vec::new(),
        }
    }

    pub fn into_layers(self) -> impl Iterator<Item = (&'static str, Vec<Shape>)> {
        self.base.into_iter().chain(self.popups)
    }

    fn ink(&self) -> Stroke {
        self.pen(1.)
    }

    fn pen(&self, width: f64) -> Stroke {
        Stroke::solid(self.palette.ink, width)
    }

    fn boxed(&self, fill: Color) -> Style {
        Style {
            fill: Some(fill.into()),
            stroke: Some(self.ink()),
        }
    }

    fn solid(&self) -> Style {
        self.boxed(self.palette.ink)
    }

    fn add(&mut self, kind: &'static str, shapes: Vec<Shape>) {
        self.base.push((kind, shapes));
    }

    /// Draws `panel` at `at`; lines and menus fill `room`.
    pub fn paint(&mut self, panel: &Panel, at: Point, room: Size) {
        if self.control.is_cancelled() {
            return;
        }
        let size = panel.size;
        match &panel.body {
            Body::Blank => {}
            Body::Text(words) => self.add("salt-text", vec![words.at(at)]),
            Body::Button(words) => self.paint_button(words, at, size),
            Body::Field(words) => self.paint_field(words, at, size),
            Body::Choice(choice, mark, words) => self.paint_choice((*choice, *mark), words, at),
            Body::Droplist(words, list) => self.paint_droplist((words, list.as_ref()), at, size),
            Body::Line(mark) => self.paint_line(*mark, at, room),
            Body::Pixels(rows) => self.paint_pixels(rows, at),
            Body::Table(sheet) => self.paint_table(sheet, at),
            Body::Tree(tree) => self.paint_tree(tree, at),
            Body::Tabs(End::Column, tabs) => self.paint_tabs(tabs, at),
            Body::Tabs(End::Row, tabs) => self.paint_side_tabs(tabs, at, size.width),
            Body::Menu(entries) => self.paint_menu(entries, at, (size, room)),
            Body::Compass(sides) => self.paint_compass(sides, at, room),
        }
    }

    fn paint_button(&mut self, words: &Words, at: Point, size: Size) {
        let look = Style {
            fill: Some(self.palette.control.into()),
            stroke: Some(self.pen(BUTTON_EDGE)),
        };
        let bounds = area(
            at.x + BUTTON_EDGE,
            at.y + BUTTON_EDGE,
            size.width - 2. * BUTTON_EDGE,
            size.height - 2. * BUTTON_EDGE,
        );
        let text = Point::new(
            at.x + (size.width - words.width) / 2.,
            at.y + BUTTON_EDGE + BUTTON_MARGIN,
        );
        self.add(
            "salt-button",
            vec![draw_box(bounds, 5., look), words.at(text)],
        );
    }

    fn paint_field(&mut self, words: &Words, at: Point, size: Size) {
        let (left, right) = (at.x + 1., at.x + size.width - 2.);
        let bottom = at.y + words.height;
        let end = |x: f64| [Point::new(x, bottom - 3.), Point::new(x, bottom - 1.)];
        let line = [Point::new(left, bottom), Point::new(right, bottom)];
        let lines = [line, end(left), end(right)].map(|line| draw_line(&line, self.ink()));
        let text = words.at(Point::new(at.x + 3., at.y));
        self.add("salt-field", [text].into_iter().chain(lines).collect());
    }

    fn paint_choice(&mut self, (choice, mark): (Choice, Mark), words: &Words, at: Point) {
        let middle = at.y + words.height / 2.;
        let frame = Style::stroked(self.pen(1.5));
        let solid = Style::filled(self.palette.ink).with_stroke(self.pen(1.5));
        let square = |size: f64| {
            let left = at.x + 2. + (MARK_SIZE - size) / 2.;
            area(left, middle - size / 2., size, size)
        };
        let outline = match choice {
            Choice::Checkbox => draw_box(square(MARK_SIZE), 0., frame),
            Choice::Radio => draw_ellipse(square(MARK_SIZE), frame),
        };
        let check = [(0., 0.), (3., 3.), (10., -6.), (3., 1.)]
            .map(|(x, y)| Point::new(at.x + 3. + x, at.y + 6. + y));
        let (kind, inside) = match (choice, mark) {
            (Choice::Checkbox, Mark::On) => ("salt-checkbox-on", Some(draw_polygon(&check, solid))),
            (Choice::Radio, Mark::On) => {
                ("salt-radio-on", Some(draw_ellipse(square(DOT_SIZE), solid)))
            }
            (Choice::Checkbox, Mark::Off) => ("salt-checkbox-off", None),
            (Choice::Radio, Mark::Off) => ("salt-radio-off", None),
        };
        let text = words.at(Point::new(at.x + CHOICE_INDENT, at.y));
        self.add(kind, [text, outline].into_iter().chain(inside).collect());
    }

    fn paint_droplist(&mut self, (words, list): (&Words, Option<&Words>), at: Point, size: Size) {
        let bounds = area(at.x, at.y, size.width - 1., size.height - 1.);
        let line = at.x + size.width - DROPLIST_ARROW;
        let arrow = [(0., 0.), (6., 0.), (3., words.height - 8.)]
            .map(|(x, y)| Point::new(line + 3. + x, at.y + 6. + y));
        let divider = [
            Point::new(line, at.y),
            Point::new(line, bounds.y + bounds.height),
        ];
        let shapes = vec![
            draw_box(bounds, 0., self.boxed(self.palette.control)),
            words.at(Point::new(at.x + 2., at.y + 2.)),
            draw_line(&divider, self.ink()),
            draw_polygon(&arrow, self.solid()),
        ];
        self.add("salt-droplist", shapes);
        if let Some(list) = list {
            let top = at.y + size.height - 1.;
            let width = list.width.max(size.width - 1.);
            let open = area(at.x, top, width - 1., list.height - 1.);
            let shapes = vec![
                draw_box(open, 0., self.boxed(self.palette.control)),
                list.at(Point::new(at.x, top)),
            ];
            self.popups.push(("salt-list", shapes));
        }
    }

    fn paint_line(&mut self, mark: char, at: Point, room: Size) {
        let middle = at.y + room.height / 2.;
        let stroke = Stroke::solid(self.palette.line, if mark == '~' { 1.5 } else { 1. });
        let (offsets, stroke): (&[f64], _) = match mark {
            '=' => (&[-1., 1.], stroke),
            '.' => (&[0.], stroke.with_dash(vec![1., 2.])),
            _ => (&[0.], stroke),
        };
        let lines = offsets.iter().map(|offset| {
            let y = middle + offset;
            let ends = [Point::new(at.x, y), Point::new(at.x + room.width, y)];
            draw_line(&ends, stroke.clone())
        });
        self.add("salt-line", lines.collect());
    }

    fn paint_pixels(&mut self, rows: &[String], at: Point) {
        let mut shapes = Vec::new();
        for (row, pixels) in rows.iter().enumerate() {
            let black = pixels
                .chars()
                .enumerate()
                .filter(|(_, pixel)| *pixel == 'X');
            shapes.extend(black.map(|(column, _)| {
                let bounds = area(at.x + column as f64, at.y + row as f64, PIXEL, PIXEL);
                fill_box(bounds, self.palette.ink)
            }));
        }
        self.add("salt-image", shapes);
    }

    fn paint_table(&mut self, sheet: &Sheet, at: Point) {
        let grid = &sheet.grid;
        let place = |(row, column): (usize, usize)| {
            Point::new(at.x + grid.columns[column], at.y + grid.rows[row])
        };
        let title_height = sheet.title.as_ref().map_or(0., |title| title.height);
        for (cell, span) in sheet.cells.iter().zip(&grid.spans) {
            let lower = if span.row == 0 { title_height / 2. } else { 0. };
            let corner = place((span.row, span.first));
            let end = place((span.row + 1, span.last + 1));
            let room = Size::new(end.x - corner.x - 1., end.y - corner.y - 1.);
            self.paint(cell, Point::new(corner.x + 1., corner.y + lower + 1.), room);
        }
        let lines = grid.edges(sheet.border).into_iter();
        let lines = lines.map(|edge| draw_line(&edge.map(place), self.ink()));
        self.add("salt-table", lines.collect());
        self.paint_title(sheet, at);
        if let Some((bars, inside)) = sheet.bars {
            self.paint_bars(bars, inside, at);
        }
    }

    /// The title of a box, over its upper edge.
    fn paint_title(&mut self, sheet: &Sheet, at: Point) {
        if let Some(title) = &sheet.title {
            let bounds = area(at.x + 6., at.y, title.width, title.height);
            let shapes = vec![
                draw_box(bounds, 0., Style::inked(self.palette.paper)),
                title.at(Point::new(bounds.x, bounds.y)),
            ];
            self.add("salt-title", shapes);
        }
    }

    fn paint_bars(&mut self, bars: Bars, inside: Size, at: Point) {
        let mut shapes = Vec::new();
        if matches!(bars, Bars::Both | Bars::Vertical) {
            let corner = Point::new(at.x + inside.width + BAR_GAP, at.y);
            shapes.extend(self.draw_bar(inside.height, |along, across| {
                Point::new(corner.x + across, corner.y + along)
            }));
        }
        if matches!(bars, Bars::Both | Bars::Horizontal) {
            let corner = Point::new(at.x, at.y + inside.height + BAR_GAP);
            shapes.extend(self.draw_bar(inside.width, |along, across| {
                Point::new(corner.x + along, corner.y + across)
            }));
        }
        self.add("salt-scrollbar", shapes);
    }

    /// A bar of `length`; `place` turns a distance along and across it into a point.
    fn draw_bar(&self, length: f64, place: impl Fn(f64, f64) -> Point) -> Vec<Shape> {
        let (width, end) = BAR;
        let arrow = |points: [(f64, f64); 4]| {
            draw_polygon(
                &points.map(|(x, y)| place(x, y)),
                Style::filled(self.palette.ink),
            )
        };
        let (start, far_corner) = (place(0., 0.), place(length, width));
        let outline = area(
            start.x,
            start.y,
            far_corner.x - start.x,
            far_corner.y - start.y,
        );
        let stop = |along: f64| draw_line(&[place(along, 0.), place(along, width)], self.ink());
        let far = length - end + 4.;
        vec![
            draw_box(outline, 0., Style::stroked(self.ink())),
            stop(end),
            stop(length - end),
            arrow([(4., 7.), (9., 10.), (9., 4.), (4., 7.)]),
            arrow([(far + 5., 7.), (far, 10.), (far, 4.), (far + 5., 7.)]),
        ]
    }

    fn paint_tree(&mut self, tree: &Tree, at: Point) {
        let mut top = at.y;
        let mut knots = Vec::with_capacity(tree.rows.len());
        for row in &tree.rows {
            let indent = row.level as f64 * TREE_INDENT;
            let label = Point::new(at.x + indent, top);
            self.paint(&row.label, label, row.label.size);
            let mut left = at.x + tree.columns[0] + TREE_MARGIN;
            for (cell, width) in row.cells.iter().zip(&tree.columns[1..]) {
                self.paint(cell, Point::new(left, top), cell.size);
                left += width + TREE_MARGIN;
            }
            knots.push(Point::new(label.x - 7., top + row.height / 2. - 1.));
            top += row.height;
        }
        self.paint_branches(&knots);
        self.paint_tree_border(tree, at);
    }

    /// Lines from every row to the last one before it that is less deep.
    fn paint_branches(&mut self, knots: &[Point]) {
        let stroke = Stroke::solid(self.palette.skeleton, 1.);
        let mut shapes = Vec::new();
        for (index, knot) in knots.iter().enumerate() {
            let opens = knots.get(index + 1).is_some_and(|next| next.x > knot.x);
            if opens {
                let look = Style::stroked(stroke.clone());
                shapes.push(draw_box(area(knot.x, knot.y, 2., 2.), 0., look));
            }
            let parent = knots[..index].iter().rfind(|other| other.x < knot.x);
            if let Some(parent) = parent {
                let corner = Point::new(parent.x + 1., knot.y + 1.);
                let down = [Point::new(corner.x, parent.y + 3.), corner];
                let across = [corner, Point::new(knot.x - 1., corner.y)];
                shapes.extend([down, across].map(|line| draw_line(&line, stroke.clone())));
            }
        }
        self.add("salt-tree", shapes);
    }

    fn paint_tree_border(&mut self, tree: &Tree, at: Point) {
        let columns = running(
            tree.columns.iter().enumerate().map(|(index, width)| {
                width
                    + if index == 0 {
                        TREE_MARGIN / 2.
                    } else {
                        TREE_MARGIN
                    }
            }),
            at.x,
        );
        let rows = running(tree.rows.iter().map(|row| row.height), at.y);
        let (left, right) = (columns[0], columns[columns.len() - 1]);
        let (top, bottom) = (rows[0], rows[rows.len() - 1]);
        let ends = |all: &[f64]| vec![all[0], all[all.len() - 1]];
        let (across, down) = match tree.border {
            Border::None => return,
            Border::Outside | Border::Titled => (ends(&rows), ends(&columns)),
            Border::Horizontal => (rows, Vec::new()),
            Border::Vertical => (Vec::new(), columns),
            Border::All => (rows, columns),
        };
        let stroke = Stroke::solid(self.palette.skeleton, 1.);
        let across = across
            .into_iter()
            .map(|y| [Point::new(left, y), Point::new(right, y)]);
        let down = down
            .into_iter()
            .map(|x| [Point::new(x, top), Point::new(x, bottom)]);
        let lines = across
            .chain(down)
            .map(|ends| draw_line(&ends, stroke.clone()));
        self.add("salt-tree-border", lines.collect());
    }

    fn paint_tabs(&mut self, tabs: &[Tab], at: Point) {
        let [before, after, gap] = TAB_MARGINS;
        let mut left = at.x;
        let mut shapes = Vec::new();
        for tab in tabs {
            let right = left + before + tab.size.width + after;
            let bottom = at.y + tab.size.height;
            let sides = [
                [Point::new(left, at.y), Point::new(left, bottom)],
                [Point::new(left, at.y), Point::new(right, at.y)],
                [Point::new(right, at.y), Point::new(right, bottom)],
                [Point::new(right, bottom), Point::new(right + gap, bottom)],
            ];
            shapes.extend(
                tab.words
                    .as_ref()
                    .map(|words| words.at(Point::new(left + before, at.y))),
            );
            shapes.extend(sides.map(|side| draw_line(&side, self.ink())));
            left = right + gap;
        }
        self.add("salt-tabs", shapes);
    }

    fn paint_side_tabs(&mut self, tabs: &[Tab], at: Point, width: f64) {
        let [before, after, gap] = TAB_MARGINS;
        let right = at.x + width;
        let mut top = at.y;
        let mut shapes = Vec::new();
        for tab in tabs {
            let bottom = top + before + tab.size.height + after;
            let sides = [
                [Point::new(at.x, top), Point::new(right, top)],
                [Point::new(at.x, top), Point::new(at.x, bottom)],
                [Point::new(at.x, bottom), Point::new(right, bottom)],
                [Point::new(right, bottom), Point::new(right, bottom + gap)],
            ];
            shapes.extend(
                tab.words
                    .as_ref()
                    .map(|words| words.at(Point::new(at.x, top + before))),
            );
            shapes.extend(sides.map(|side| draw_line(&side, self.ink())));
            top = bottom + gap;
        }
        self.add("salt-tabs", shapes);
    }

    fn paint_menu(&mut self, entries: &[Entry], at: Point, (size, room): (Size, Size)) {
        let bar = area(at.x, at.y, room.width, room.height);
        let mut shapes = vec![draw_box(bar, 0., self.boxed(self.palette.menu))];
        let mut left = at.x;
        for entry in entries {
            shapes.push(entry.words.at(Point::new(left, at.y)));
            if let Some(list) = &entry.list {
                let list = self.draw_list(list, Point::new(left, at.y + size.height));
                self.popups.push(("salt-list", list));
            }
            left += entry.words.width + MENU_GAP;
        }
        self.add("salt-menu", shapes);
    }

    fn draw_list(&self, lines: &[MenuLine], at: Point) -> Vec<Shape> {
        let sizes = lines.iter().map(MenuLine::size);
        let width = sizes.clone().map(|size| size.width).fold(0., f64::max);
        let height = sizes.map(|size| size.height).sum();
        let look = self.boxed(self.palette.menu);
        let mut shapes = vec![draw_box(area(at.x, at.y, width, height), 0., look)];
        let mut top = at.y;
        for line in lines {
            let height = line.size().height;
            shapes.push(match line {
                MenuLine::Entry(words) => words.at(Point::new(at.x, top)),
                MenuLine::Separator => {
                    let y = top + height / 2.;
                    draw_line(
                        &[Point::new(at.x, y), Point::new(at.x + width, y)],
                        self.ink(),
                    )
                }
            });
            top += height;
        }
        shapes
    }

    fn paint_compass(&mut self, sides: &[Panel; 5], at: Point, room: Size) {
        let [north, south, east, west, center] = sides;
        let middle = at.y + north.size.height;
        self.paint(north, at, room);
        self.paint(
            south,
            Point::new(at.x, at.y + room.height - south.size.height),
            room,
        );
        self.paint(west, Point::new(at.x, middle), room);
        self.paint(
            east,
            Point::new(at.x + room.width - east.size.width, middle),
            room,
        );
        self.paint(center, Point::new(at.x + west.size.width, middle), room);
    }
}

/// The edges between strips of `sizes`, from `start` on.
fn running(sizes: impl Iterator<Item = f64>, start: f64) -> Vec<f64> {
    let ends = sizes.scan(start, |edge, size| {
        *edge += size;
        Some(*edge)
    });
    [start].into_iter().chain(ends).collect()
}
