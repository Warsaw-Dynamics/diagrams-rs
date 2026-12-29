//! Draws a scope from its finished layout.
//! Based on PlantUML MIT EntityImagePort. Copyright 2009-2024 Arnaud Roques.
use super::{Arrangement, places::Places};
use crate::{
    graphs::{
        figure::{Artist, Figure, Spike, draw_note},
        groups::Head as Title,
        hyperlink::split_link,
        links::{Folder, LinkPlace, Texts},
        model::{Entity, Kind, Link, LinkKind, Presence},
        nudge::spread,
        picture::{Drawing, Picture},
        scopes::Tie,
        syntax::{Keyword, Side},
    },
    scene::{Point, Rect},
};
use std::collections::HashMap;

fn node_id(index: usize) -> String {
    format!("n{index}")
}

/// The box of a qualifier from left to right.
struct KeySpan {
    link: usize,
    span: (f64, f64),
}

impl Arrangement<'_> {
    pub(super) fn draw_layout(
        self,
        places: &Places,
        (insides, artist): (&mut HashMap<usize, Picture>, &Artist<'_, '_>),
    ) -> Vec<Drawing> {
        let spikes = if artist.is_strict() {
            HashMap::new()
        } else {
            self.find_spikes(places, artist)
        };
        let mut drawings = self.draw_frames(places, artist);
        for (index, figure) in &self.nodes {
            let entity = &self.diagram.entities[*index];
            let node = self.draw_node(
                (*index, figure),
                places,
                (spikes.get(index).copied(), artist),
            );
            drawings.push(if entity.is_shown() {
                node
            } else {
                node.unseen()
            });
            if let Some(inside) = insides.remove(index).filter(|_| entity.is_shown()) {
                let centre = places.nodes[index];
                drawings.extend(inside.at(
                    centre.x - figure.block.width / 2.,
                    centre.y - figure.block.height / 2.,
                ));
            }
        }
        let key_moves = self.spread_keys(places);
        for (at, (tie, texts)) in self.ties.iter().enumerate() {
            let link = self.link_of(at);
            let is_spike = [tie.tail, tie.head]
                .iter()
                .any(|end| spikes.contains_key(end));
            if let Some(route) = places.routes[at]
                .as_ref()
                .filter(|_| is_drawn(&link) && !is_spike)
            {
                let ends = [tie.tail, tie.head].into_iter();
                let areas = ends.filter_map(|end| self.area_of(end, places));
                let place = LinkPlace {
                    route,
                    folders: [tie.tail, tie.head].map(|end| self.find_folder(end, places, artist)),
                    around: areas.collect(),
                    key_moves: key_moves[at],
                };
                let line = draw_tie((tie, &link), &place, (texts, artist));
                drawings.push(if link.presence == Presence::Shown {
                    line
                } else {
                    line.unseen()
                });
            }
        }
        drawings
    }

    /// How far the boxes of the qualifiers at both ends of each link move aside for others at the same element.
    fn spread_keys(&self, places: &Places) -> Vec<[f64; 2]> {
        const GAP: f64 = 5.;
        let mut moves = vec![[0.; 2]; self.ties.len()];
        let mut sides: HashMap<(usize, usize), Vec<KeySpan>> = HashMap::new();
        for (at, (tie, texts)) in self.ties.iter().enumerate() {
            let Some(route) = places.routes[at]
                .as_ref()
                .filter(|_| self.diagram.links[tie.link].length != 1)
            else {
                continue;
            };
            let ends = [
                (tie.tail, &texts.tail_key, route.course.start()),
                (tie.head, &texts.head_key, route.course.end()),
            ];
            for (side, (entity, key, end)) in ends.into_iter().enumerate() {
                let half = key.as_ref().map(|key| key.width / 2. + GAP);
                sides
                    .entry((entity, side))
                    .or_default()
                    .extend(half.map(|half| KeySpan {
                        link: at,
                        span: (end.x - half, end.x + half),
                    }));
            }
        }
        for ((_, side), boxes) in sides {
            let spans: Vec<_> = boxes.iter().map(|key| key.span).collect();
            for (key, distance) in boxes.iter().zip(spread(&spans)) {
                moves[key.link][side] = distance;
            }
        }
        moves
    }

    pub(super) fn area_of(&self, index: usize, places: &Places) -> Option<Rect> {
        let (middle, size) = (
            places.nodes.get(&index)?,
            self.nodes.get(&index)?.core_size(),
        );
        let corner = Point::new(middle.x - size.width / 2., middle.y - size.height / 2.);
        Some(Rect::new(corner, size.width, size.height))
    }

    fn find_folder(
        &self,
        index: usize,
        places: &Places,
        artist: &Artist<'_, '_>,
    ) -> Option<Folder> {
        if let Some(tab) = self.nodes.get(&index).and_then(|figure| figure.tab) {
            let Rect { x, y, .. } = self.area_of(index, places)?;
            return Some(Folder {
                corner: Point::new(x, y),
                tab,
            });
        }
        let frame = places.frames.get(&index)?;
        let tab = artist.find_tab(
            &self.diagram.entities[index],
            self.clusters.get(&index)?,
            frame.width,
        )?;
        Some(Folder {
            corner: Point::new(frame.x, frame.y),
            tab,
        })
    }

    fn draw_frames(&self, places: &Places, artist: &Artist<'_, '_>) -> Vec<Drawing> {
        let shown = self.clusters.iter().filter(|(index, _)| {
            let entity = &self.diagram.entities[**index];
            entity.is_shown() && entity.kind != Kind::Together
        });
        shown
            .map(|(index, head)| {
                let frame = places.frames[index];
                let entity = &self.diagram.entities[*index];
                let shapes = artist.draw_group(
                    entity,
                    self.place_title(*index, head),
                    (frame.width, frame.height),
                );
                let shadow = artist.reserve_shadow(entity, (frame.width, frame.height));
                let offset = Point::new(frame.x, frame.y);
                Drawing {
                    counted: artist.count_group(entity, head, frame),
                    shapes: shapes
                        .iter()
                        .chain(&shadow)
                        .map(|shape| shape.translated(offset))
                        .collect(),
                    ..self.describe(*index)
                }
            })
            .collect()
    }

    /// Dot keeps 4 pixels above a title; PlantUML keeps 5 where it moves the border to points on it.
    fn place_title(&self, index: usize, head: &Title) -> Title {
        let mut nodes = self.nodes.keys();
        let has_points = nodes.any(|node| {
            self.cluster_of(*node) == Some(index) && self.port_names.contains_key(node)
        });
        Title {
            title_top: if has_points { 5. } else { 4. },
            ..head.clone()
        }
    }

    fn draw_node(
        &self,
        (index, figure): (usize, &Figure),
        places: &Places,
        (spike, artist): (Option<(Point, Point)>, &Artist<'_, '_>),
    ) -> Drawing {
        let centre = places.nodes[&index];
        let (width, height) = (figure.block.width, figure.block.height);
        let corner = Point::new(centre.x - width / 2., centre.y - height / 2.);
        let entity = &self.diagram.entities[index];
        let block = match spike {
            Some((root, tip)) => {
                let style = artist.note_style(entity);
                let inside = |point: Point| Point::new(point.x - corner.x, point.y - corner.y);
                let spike = aim((inside(root), inside(tip)), (width, height));
                let mut block = figure.block.clone();
                // The first two shapes are the paper and its fold.
                block.shapes.drain(..2.min(block.shapes.len()));
                block.over(draw_note((width, height), spike, &style))
            }
            None if entity.kind == Kind::Tips => self.draw_tips((index, figure), corner, places),
            None => figure.block.clone(),
        };
        let shapes = block.at(corner.x, corner.y).collect::<Vec<_>>();
        let shapes = shapes
            .into_iter()
            .chain(self.draw_port_name(index, places))
            .chain(self.draw_heirs(index, places, artist))
            .collect();
        Drawing {
            shapes,
            ..self.describe(index)
        }
    }

    /// Points on the upper half of a group have their name above them, all others below.
    fn draw_port_name(&self, index: usize, places: &Places) -> Vec<crate::scene::Shape> {
        /// Half the size of a point.
        const HALF: f64 = 6.;
        let is_shown = self.diagram.entities[index].is_shown();
        let Some(name) = self.port_names.get(&index).filter(|_| is_shown) else {
            return Vec::new();
        };
        let centre = places.nodes[&index];
        let frame = self
            .cluster_of(index)
            .and_then(|cluster| places.frames.get(&cluster));
        let is_above = frame.is_some_and(|frame| centre.y - HALF < frame.y + frame.height / 2.);
        let top = match is_above {
            true => centre.y - 3. * HALF - name.height,
            false => centre.y + HALF,
        };
        // PlantUML centres it on a point, also where the element is a wider bar.
        let half = self
            .nodes
            .get(&index)
            .map_or(HALF, |figure| figure.core_size().width / 2.);
        name.clone()
            .at(centre.x - half + HALF - name.width / 2., top)
            .collect()
    }

    /// Notes that show their only link as a spike: where it starts and the point they speak to.
    fn find_spikes(
        &self,
        places: &Places,
        artist: &Artist<'_, '_>,
    ) -> HashMap<usize, (Point, Point)> {
        let notes = self.nodes.keys().filter(|index| self.is_note(**index));
        notes
            .filter_map(|index| Some((*index, self.find_spike(*index, places, artist)?)))
            .collect()
    }

    fn find_spike(
        &self,
        note: usize,
        places: &Places,
        artist: &Artist<'_, '_>,
    ) -> Option<(Point, Point)> {
        let ties = self.ties.iter().enumerate();
        let mut own = ties.filter(|(_, (tie, _))| {
            (tie.tail == note || tie.head == note) && is_seen(&self.diagram.links[tie.link])
        });
        let (Some((at, (tie, _))), None) = (own.next(), own.next()) else {
            return None;
        };
        let other = if tie.tail == note { tie.head } else { tie.tail };
        if self.is_note(other) || !self.nodes.contains_key(&other) {
            return None;
        }
        let course = &places.routes[at]
            .as_ref()
            .filter(|route| route.course.is_single())?
            .course;
        let (start, end) = (course.start(), course.end());
        let centre = places.nodes[&note];
        let distance = |point: Point| (point.x - centre.x).hypot(point.y - centre.y);
        let (root, tip) = if distance(start) > distance(end) {
            (end, start)
        } else {
            (start, end)
        };
        // PlantUML looks for the gap at the end of the line, even if that is at the note.
        let gap = self
            .find_folder(other, places, artist)
            .map_or(0., |folder| folder.find_gap(end).y);
        Some((root, Point::new(tip.x, tip.y + gap)))
    }

    fn is_note(&self, index: usize) -> bool {
        self.diagram.entities[index].kind == Kind::Note
    }

    fn describe(&self, index: usize) -> Drawing {
        let entity = &self.diagram.entities[index];
        let link = entity.hyperlink.as_deref().map(split_link);
        Drawing {
            id: node_id(index),
            kind: kind_name(entity),
            name: entity.name.clone(),
            owner: entity.parent.map(node_id).unwrap_or_default(),
            target: String::new(),
            hyperlink: link
                .as_ref()
                .map(|link| link.address.clone())
                .filter(|address| !address.is_empty()),
            tooltip: link.and_then(|link| link.tooltip),
            shapes: Vec::new(),
            counted: None,
        }
    }
}

fn is_seen(link: &Link) -> bool {
    link.presence == Presence::Shown && is_drawn(link)
}

/// Whether PlantUML draws the link, be it hidden.
fn is_drawn(link: &Link) -> bool {
    link.kind != LinkKind::Unseen && !link.has_style("hidden")
}

fn draw_tie(
    (tie, link): (&Tie, &Link),
    place: &LinkPlace<'_>,
    (texts, artist): (&Texts, &Artist<'_, '_>),
) -> Drawing {
    let mut shapes = artist.draw_link(link, (texts, place));
    shapes.extend(artist.draw_texts((texts, link), place));
    let address = link.hyperlink.as_deref().map(split_link);
    let is_state = artist.family == crate::graphs::model::Family::State;
    Drawing {
        id: format!("r{}", tie.link),
        kind: if is_state {
            "state-transition"
        } else {
            "relation"
        },
        name: link.label.clone().unwrap_or_default(),
        owner: node_id(tie.tail),
        target: node_id(tie.head),
        hyperlink: address.as_ref().map(|link| link.address.clone()),
        tooltip: address.and_then(|link| link.tooltip),
        counted: None,
        shapes,
    }
}

/// The spike from the border nearest to `root`; all in the coordinates of the box.
fn aim((root, tip): (Point, Point), (width, height): (f64, f64)) -> Option<Spike> {
    let sides = [
        (Side::Left, root.x),
        (Side::Right, root.x - width),
        (Side::Top, root.y),
        (Side::Bottom, root.y - height),
    ];
    let (side, _) = sides
        .into_iter()
        .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
    let root = match side {
        Side::Left | Side::Right => root.y,
        Side::Top | Side::Bottom => root.x,
    };
    Some(Spike {
        side,
        root,
        tip: (tip.x, tip.y),
    })
}

/// What a host calls the element.
fn kind_name(entity: &Entity) -> &'static str {
    match entity.kind {
        Kind::Unknown | Kind::Together => "group",
        Kind::Class(Keyword::Interface) => "interface",
        Kind::Class(Keyword::Enum) => "enum",
        Kind::Class(Keyword::Annotation) => "annotation",
        Kind::Class(_) => "class",
        Kind::Object => "object",
        Kind::Map => "map",
        Kind::Json => "json",
        Kind::Symbol(symbol) => crate::graphs::figure::symbol_names(symbol)[0],
        Kind::State if entity.is_group() => "state-composite",
        Kind::State => "state",
        Kind::Activity => "activity",
        Kind::Start => "state-initial",
        Kind::End => "state-final",
        Kind::Bar => "state-fork-join",
        Kind::Choice => "state-choice",
        Kind::Lollipop => "interface",
        Kind::History => "state-history",
        Kind::DeepHistory => "state-deep-history",
        Kind::EntryPoint
        | Kind::ExitPoint
        | Kind::Pin
        | Kind::OutputPin
        | Kind::Expansion
        | Kind::ExpansionOutput => "state-point",
        Kind::SdlReceive => "state-signal",
        Kind::Note => "note",
        Kind::Tips => "member-note",
        Kind::Junction => "junction",
        Kind::Label => "state-transition-label",
    }
}
