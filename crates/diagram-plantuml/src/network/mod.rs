//! Network diagrams: buses and the servers between them.
//! Translated from PlantUML MIT nwdiag/NwDiagram, nwdiag/core/* and nwdiag/next/*.
//! Copyright 2009-2024 Arnaud Roques.
mod build;
mod columns;
pub(super) mod lexer;
mod line;
mod symbol;
pub(super) mod syntax;

use super::{
    graphs::symbols::Surrounding,
    kit::{
        Input,
        draw::{Sketch, Words, area, draw_box, look_of, stroke_of},
        report::{Report, list_statements},
    },
    klimt::find_element_limits,
    parser,
    sketch::{Element, Frame, Point, Rect, Shape},
    style::{Alignment, Style},
};
use crate::{
    RenderError,
    scene::{self, Path, Stroke, Style as Look},
};
use build::{Builder, Diagram, Group, Network, Server};
use std::collections::HashMap;

/// Around the whole picture.
const MARGIN: f64 = 5.;
const BUS_HEIGHT: f64 = 5.;
/// What a network without servers and names still shows.
const BLANK: &str = " ";
const LEAST_BUS_WIDTH: f64 = 70.;
const LEAST_ROW_HEIGHT: f64 = 50.;
/// Between a server and its cell.
const SERVER_MARGIN: f64 = 15.;
/// Between an address and its cell.
const ADDRESS_MARGIN: f64 = 10.;
/// Between the links of one server.
const LINK_GAP: f64 = 9.;

pub(super) fn draw(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let mut builder = Builder::default();
    let mut report = Report::default();
    for statement in list_statements(&input.body) {
        sketch.context.budget.checkpoint()?;
        let parts = match parser::nwdiag::parse(statement.text) {
            Ok(parts) => parts,
            Err(reason) => {
                report.leave_out(statement, reason);
                continue;
            }
        };
        for part in parts {
            match part.and_then(|part| builder.apply(part)) {
                Ok(()) => report.understand(),
                Err(reason) => report.leave_out(statement, reason),
            }
        }
    }
    let messages = report.finish(input.body.document)?;
    let diagram = builder.finish();
    let picture = Picture::measure(sketch, &diagram)?;
    picture.draw(sketch)?;
    sketch.scene.reserve(picture.find_corner());
    let drawn = find_element_limits(&sketch.scene.elements, sketch.context.budget)?;
    let all = drawn.union(sketch.scene.space);
    sketch.scene.frame = Some(Frame::new(all.max_x, all.max_y, 0.));
    Ok(messages)
}

/// A server in its cell, and what stands on its links.
struct Card<'m> {
    server: &'m Server,
    row: usize,
    column: usize,
    words: Words,
    outline: Surrounding,
    /// In the order of the networks.
    links: Vec<(usize, Option<Words>)>,
    /// Above and below the box, with room for the title of its group.
    margin: f64,
}

struct Picture<'m> {
    diagram: &'m Diagram,
    cards: Vec<Card<'m>>,
    /// The name and the address beside every network.
    names: Vec<Words>,
    group_titles: Vec<Option<Words>>,
    /// The left edge of every column, and the right edge of the last.
    columns: Vec<f64>,
    /// The top of every row, and the bottom of the last.
    rows: Vec<f64>,
    line: Option<Stroke>,
}

impl<'m> Picture<'m> {
    fn measure(sketch: &mut Sketch<'_, '_>, diagram: &'m Diagram) -> Result<Self, RenderError> {
        let title = sketch.skin.find(&["nwdiagDiagram", "group"]);
        let titles = diagram.groups.iter().map(|group| {
            let text = group.description.as_deref();
            text.map(|text| sketch.words(text, &title)).transpose()
        });
        let group_titles = titles.collect::<Result<Vec<_>, _>>()?;
        let cards = measure_cards(sketch, diagram, &group_titles)?;
        let names = measure_names(sketch, diagram)?;
        let arrow = sketch.skin.find(&["nwdiagDiagram", "arrow"]);
        let widths = names.iter().map(|words| words.width);
        let left = widths.fold(0., f64::max) + 2. * MARGIN;
        let first = names.first().map_or(0., |words| words.height);
        let top = MARGIN + (first - BUS_HEIGHT) / 2.;
        let widths = add_up(
            left,
            cards.iter().map(|card| (card.column, card.width())),
            0.,
        );
        let heights = cards.iter().map(|card| (card.row, card.height()));
        let last = diagram.networks.len().saturating_sub(1);
        let heights = heights.chain([(last, LEAST_ROW_HEIGHT)]);
        Ok(Self {
            diagram,
            columns: widths,
            rows: add_up(top, heights, LEAST_ROW_HEIGHT),
            cards,
            names,
            group_titles,
            line: stroke_of(&arrow),
        })
    }

    fn cell(&self, card: &Card<'_>) -> Rect {
        let (x, y) = (self.columns[card.column], self.rows[card.row]);
        let right = self.columns[card.column + 1];
        area(x, y, right - x, self.rows[card.row + 1] - y)
    }

    /// The outline of a server in the middle of its cell.
    fn place(&self, card: &Card<'_>) -> Rect {
        let cell = self.cell(card);
        let (width, height) = card.outline.size;
        area(
            cell.x + (cell.width - width) / 2.,
            cell.y + (cell.height - height) / 2.,
            width,
            height,
        )
    }

    fn draw(&self, sketch: &mut Sketch<'_, '_>) -> Result<(), RenderError> {
        for index in 0..self.diagram.groups.len() {
            self.draw_group(sketch, index)?;
        }
        let spans: Vec<(f64, f64)> = (0..self.diagram.networks.len())
            .map(|network| self.span_of(network))
            .collect();
        for (index, span) in spans.iter().enumerate() {
            self.draw_network(sketch, index, *span)?;
        }
        for card in &self.cards {
            for link in self.draw_links(card, &spans) {
                sketch.add_element(link)?;
            }
        }
        for card in &self.cards {
            self.draw_server(sketch, card)?;
        }
        Ok(())
    }

    /// From the first to the last server on a network.
    fn span_of(&self, network: usize) -> (f64, f64) {
        let first = self.columns.first().copied().unwrap_or_default();
        let last = self.columns.last().copied().unwrap_or_default();
        if self.diagram.networks[network].is_wide {
            return (first, last);
        }
        // PlantUML looks for the left end from -1 on.
        let unlinked = (first - 1., first);
        let linked = self.cards.iter().filter(|card| card.is_linked_to(network));
        let columns = linked.map(|card| card.column);
        let ends = columns.fold(None, |ends: Option<(usize, usize)>, column| match ends {
            Some((from, to)) => Some((from.min(column), to.max(column))),
            None => Some((column, column)),
        });
        ends.map_or(unlinked, |(from, to)| {
            (self.columns[from], self.columns[to + 1])
        })
    }

    fn draw_network(
        &self,
        sketch: &mut Sketch<'_, '_>,
        index: usize,
        (from, to): (f64, f64),
    ) -> Result<(), RenderError> {
        let network = &self.diagram.networks[index];
        let style = sketch.skin.find(&["nwdiagDiagram", "network"]);
        let style = paint(sketch, style, network.color.as_deref());
        let end = self.columns.first().map_or(0., |x| x - MARGIN);
        let top = self.rows[index] - self.rows[0] + MARGIN;
        let words = &self.names[index];
        let title = words.at(Point::new(end - words.width, top));
        let bounds = area(
            from,
            self.rows[index],
            (to - from).max(LEAST_BUS_WIDTH),
            BUS_HEIGHT,
        );
        let bus = network
            .is_visible
            .then(|| draw_box(bounds, 0., look_of(&style)));
        sketch.add_element(Element {
            name: network.name.clone(),
            shapes: bus.into_iter().chain([title]).collect(),
            ..Element::new(name_network(index), "nwdiag-network")
        })
    }

    fn draw_group(&self, sketch: &mut Sketch<'_, '_>, index: usize) -> Result<(), RenderError> {
        let group: &Group = &self.diagram.groups[index];
        let style = sketch.skin.find(&["nwdiagDiagram", "group"]);
        let style = paint(sketch, style, group.color.as_deref());
        let members: Vec<&Server> = group
            .members
            .iter()
            .map(|server| &self.diagram.servers[*server])
            .collect();
        let inside = self.cards.iter().filter(|card| {
            members
                .iter()
                .any(|member| std::ptr::eq(*member, card.server))
        });
        let around = inside.map(|card| {
            let place = self.place(card);
            [
                place.x - 5.,
                place.y - 5.,
                place.x + place.width + 5.,
                place.y + place.height + 5.,
            ]
        });
        let around = around.reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        });
        let Some([left, top, right, bottom]) = around else {
            return Ok(());
        };
        let title = self.group_titles[index].as_ref();
        let top = top - title.map_or(0., |words| words.height);
        let sheet = draw_box(
            area(left, top, right - left, bottom - top),
            0.,
            look_of(&style),
        );
        let title = title.map(|words| words.at(Point::new(left + 5., top)));
        sketch.add_element(Element {
            name: group.name.clone(),
            shapes: [sheet].into_iter().chain(title).collect(),
            ..Element::new(format!("nwdiag-group-{index}"), "nwdiag-group")
        })
    }

    fn draw_server(&self, sketch: &mut Sketch<'_, '_>, card: &Card<'_>) -> Result<(), RenderError> {
        let place = self.place(card);
        let corner = Point::new(place.x, place.y);
        let outline = card.outline.shapes.iter();
        let outline = outline.map(|shape| Shape::Drawn(shape.clone().translated(corner)));
        let (x, y) = card.outline.text;
        let text = card.words.at(Point::new(place.x + x, place.y + y));
        sketch.add_element(Element {
            name: card.server.name.clone(),
            shapes: outline.chain([text]).collect(),
            ..Element::new(name_server(card.server), "nwdiag-server")
        })
    }

    /// The networks that pass over `x`, seen or not.
    fn list_crossed(&self, x: f64, spans: &[(f64, f64)]) -> Vec<f64> {
        let buses = self.diagram.networks.iter().zip(spans).zip(&self.rows);
        let crossed = buses.filter(|((_, (from, to)), _)| *from < x && x < *to);
        crossed.map(|(_, y)| *y).collect()
    }

    fn draw_links(&self, card: &Card<'_>, spans: &[(f64, f64)]) -> Vec<Element> {
        let (cell, place) = (self.cell(card), self.place(card));
        let middle = cell.x + cell.width / 2.;
        let networks = &self.diagram.networks;
        let link = |network: usize, shapes: Vec<Shape>| Element {
            name: card.server.name.clone(),
            owner: name_server(card.server),
            target: name_network(network),
            shapes,
            ..Element::new("", "nwdiag-link")
        };
        let own = &networks[card.row];
        let x = middle + nudge(own, card.row);
        let top = cell.y + if own.is_visible { BUS_HEIGHT } else { 0. };
        let first = card.server.is_linked_visibly;
        let crossed = self.list_crossed(middle, spans);
        let in_way: &[f64] = if own.is_visible { &crossed } else { &[] };
        let first = first.then(|| self.draw_line(x, (top, place.y), in_way));
        let address = card.words_in(card.row);
        let address = address.map(|words| {
            let above = (place.y - cell.y - card.margin + SERVER_MARGIN) / 2.;
            center(words, x, cell.y + above)
        });
        let first = link(
            card.row,
            first.flatten().into_iter().chain(address).collect(),
        );
        let others = card
            .links
            .iter()
            .filter(|(network, _)| *network != card.row);
        let start = middle - (card.links.len() as f64 - 2.) * LINK_GAP / 2.;
        let others = others.enumerate().map(|(index, (network, words))| {
            let x = start + index as f64 * LINK_GAP - nudge(&networks[*network], *network);
            let end = self.rows[*network];
            let line = self.draw_line(x, (place.y + place.height, end), &crossed);
            let is_beside = index == 0 && card.links.len() > 2;
            let address = words.as_ref().map(|words| {
                let aside = if is_beside { words.width / 2. } else { 0. };
                center(words, x - aside, end - (place.y - cell.y) / 2.)
            });
            link(*network, line.into_iter().chain(address).collect())
        });
        [first].into_iter().chain(others).collect()
    }

    fn draw_line(&self, x: f64, ends: (f64, f64), crossed: &[f64]) -> Option<Shape> {
        let stroke = self.line.clone()?;
        Some(Shape::Drawn(scene::Shape::Path(Path {
            segments: line::trace(x, ends, crossed),
            style: Look::stroked(stroke),
        })))
    }

    /// The point behind the last cell that the page must reach.
    fn find_corner(&self) -> Rect {
        let first = self.columns.first().copied().unwrap_or_default();
        let last = self.columns.last().copied().unwrap_or_default();
        let bottom = self.rows.last().copied().unwrap_or_default();
        let right = first + (last - first).max(LEAST_BUS_WIDTH);
        area(right + MARGIN, bottom + MARGIN, 1., 1.)
    }
}

impl Card<'_> {
    fn words_in(&self, network: usize) -> Option<&Words> {
        let link = self.links.iter().find(|(known, _)| *known == network);
        link.and_then(|(_, words)| words.as_ref())
    }

    fn is_linked_to(&self, network: usize) -> bool {
        self.links.iter().any(|(known, _)| *known == network)
    }

    fn width(&self) -> f64 {
        let addresses = [self.row, self.row + 1]
            .into_iter()
            .filter_map(|row| self.words_in(row));
        let addresses = addresses.map(|words| words.width + 2. * ADDRESS_MARGIN);
        addresses.fold(self.outline.size.0 + 2. * SERVER_MARGIN, f64::max)
    }

    fn height(&self) -> f64 {
        let addresses = [self.row, self.row + 1]
            .into_iter()
            .filter_map(|row| self.words_in(row));
        let addresses: f64 = addresses.map(|words| words.height).sum();
        self.outline.size.1 + addresses + 2. * self.margin + 4. * ADDRESS_MARGIN
    }
}

fn measure_cards<'m>(
    sketch: &mut Sketch<'_, '_>,
    diagram: &'m Diagram,
    titles: &[Option<Words>],
) -> Result<Vec<Card<'m>>, RenderError> {
    let columns = columns::arrange(diagram, sketch.context.budget)?;
    let title_heights: HashMap<usize, f64> = diagram
        .groups
        .iter()
        .zip(titles)
        .flat_map(|(group, title)| {
            let height = title.as_ref().map_or(0., |words| words.height);
            group.members.iter().map(move |server| (*server, height))
        })
        .collect();
    let base = sketch.skin.find(&["nwdiagDiagram", "server"]);
    let arrow = sketch.skin.find(&["nwdiagDiagram", "arrow"]);
    let mut cards = Vec::with_capacity(diagram.servers.len());
    for (index, server) in diagram.servers.iter().enumerate() {
        let (Some(column), Some((row, _))) = (columns[server.bar], server.links.first()) else {
            continue;
        };
        sketch.context.budget.item()?;
        let style = paint(sketch, base.clone(), server.color.as_deref());
        let words = sketch.words(&break_lines(&server.description), &style)?;
        let Some(outline) = symbol::enclose(server.shape.as_deref(), &words.block(), &style) else {
            continue;
        };
        let mut links = Vec::with_capacity(server.links.len());
        for network in 0..diagram.networks.len().min(usize::from(u16::MAX)) {
            if let Some(address) = server.address_in(network) {
                links.push((network, measure_address(sketch, address, &arrow)?));
            }
        }
        cards.push(Card {
            server,
            row: *row,
            column,
            words,
            outline,
            links,
            margin: SERVER_MARGIN + title_heights.get(&index).copied().unwrap_or(0.),
        });
    }
    Ok(cards)
}

fn measure_address(
    sketch: &mut Sketch<'_, '_>,
    address: &str,
    style: &Style,
) -> Result<Option<Words>, RenderError> {
    if address.is_empty() {
        return Ok(None);
    }
    sketch.words(&break_lines(address), style).map(Some)
}

fn measure_names(
    sketch: &mut Sketch<'_, '_>,
    diagram: &Diagram,
) -> Result<Vec<Words>, RenderError> {
    let style = Style {
        align: Alignment::Right,
        ..sketch.skin.find(&["nwdiagDiagram", "network"])
    };
    let names = diagram.networks.iter().map(|network| {
        let title = network.description.as_ref().unwrap_or(&network.name);
        let title = if title.is_empty() { BLANK } else { title };
        let address = network.address.iter().map(String::as_str);
        let lines: Vec<&str> = [title].into_iter().chain(address).collect();
        sketch.wrapped_words(&lines.join("\n"), &style)
    });
    names.collect()
}

/// A list stands below each other.
fn break_lines(text: &str) -> String {
    text.replace(", ", "\n")
}

fn paint(sketch: &Sketch<'_, '_>, style: Style, color: Option<&str>) -> Style {
    let background = color.and_then(|color| sketch.brush(color));
    Style {
        background: background.unwrap_or(style.background.clone()),
        ..style
    }
}

/// The edges of rows or columns that are as large as the largest thing in them.
fn add_up(start: f64, sizes: impl Iterator<Item = (usize, f64)>, least: f64) -> Vec<f64> {
    let mut largest: Vec<f64> = Vec::new();
    for (index, size) in sizes {
        if largest.len() <= index {
            largest.resize(index + 1, least);
        }
        largest[index] = largest[index].max(size);
    }
    let ends = largest.iter().scan(start, |end, size| {
        *end += size;
        Some(*end)
    });
    [start].into_iter().chain(ends).collect()
}

/// Links to neighbouring networks do not hide each other.
fn nudge(network: &Network, index: usize) -> f64 {
    match (network.is_visible, index % 2) {
        (false, _) => 0.,
        (true, 0) => 2.,
        (true, _) => -2.,
    }
}

fn center(words: &Words, x: f64, y: f64) -> Shape {
    words.at(Point::new(x - words.width / 2., y - words.height / 2.))
}

fn name_network(index: usize) -> String {
    format!("nwdiag-network-{index}")
}

fn name_server(server: &Server) -> String {
    format!("nwdiag-server-{}", server.name)
}
