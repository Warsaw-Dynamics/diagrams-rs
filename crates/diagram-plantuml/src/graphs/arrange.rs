//! Lays out the elements of one scope and draws them where they end up.
//! Based on PlantUML MIT MethodsOrFieldsArea, USymbols, USymbolRectangle and others. Copyright 2009-2024 Arnaud Roques.
mod draw;
mod heirs;
mod places;
mod tips;

use super::{
    block::Block,
    figure::{Artist, Figure},
    groups::Head,
    links::Texts,
    model::{Diagram, Entity, Family, Kind},
    picture::Picture,
    scopes::{Members, Tie},
    syntax::Keyword,
};
use crate::RenderError;
use std::collections::{BTreeMap, HashMap};

/// Everything in a scope with its size, ready for the layout.
pub(super) struct Arrangement<'d> {
    pub(super) diagram: &'d Diagram,
    pub(super) nodes: BTreeMap<usize, Figure>,
    pub(super) clusters: BTreeMap<usize, Head>,
    pub(super) ties: Vec<(Tie, Texts)>,
    /// Whether it is the inside of a state.
    pub(super) is_inner: bool,
    /// Drawn beside the ports once their places are known.
    pub(super) port_names: HashMap<usize, Block>,
    /// Whether each tie shares its triangle with others.
    pub(super) heirs: Vec<bool>,
}

/// Groups that hold something to lay out, by index.
pub(super) fn find_filled(entities: &[Entity]) -> Vec<bool> {
    let mut filled = vec![false; entities.len()];
    for entity in entities.iter().rev().zip((0..entities.len()).rev()) {
        let (entity, index) = entity;
        let counts = entity.is_present() && (entity.kind != Kind::Together || filled[index]);
        if let Some(parent) = entity.parent.filter(|_| counts) {
            filled[parent] = true;
        }
    }
    filled
}

impl<'d> Arrangement<'d> {
    /// `ready` holds the figures of elements that were drawn before, such as states with an inside of their own.
    pub fn new(
        diagram: &'d Diagram,
        members: &Members,
        (ready, artist): (&mut HashMap<usize, Figure>, &mut Artist<'_, '_>),
    ) -> Result<Self, RenderError> {
        let filled = find_filled(&diagram.entities);
        let mut nodes = BTreeMap::new();
        let mut clusters = BTreeMap::new();
        for &index in &members.entities {
            let entity = &diagram.entities[index];
            if let Some(figure) = ready.remove(&index) {
                nodes.insert(index, figure);
            } else if entity.is_group() && filled[index] {
                clusters.insert(index, artist.draw_group_head(entity)?);
            } else if entity.is_group() && entity.kind != Kind::Together {
                nodes.insert(index, artist.draw_empty_group(entity)?);
            } else if entity.kind != Kind::Together {
                nodes.insert(index, artist.draw(entity)?);
            }
        }
        let ties = members.ties.iter().map(|tie| {
            let texts = artist.set_link_texts(&diagram.links[tie.link])?;
            Ok((*tie, texts))
        });
        let ties = ties.collect::<Result<_, RenderError>>()?;
        let mut port_names = HashMap::new();
        for &index in nodes.keys() {
            let entity = &diagram.entities[index];
            let name = match entity.kind {
                Kind::Symbol(symbol @ (Keyword::Port | Keyword::PortIn | Keyword::PortOut)) => {
                    artist.draw_symbol_text(entity, symbol)?
                }
                Kind::EntryPoint
                | Kind::ExitPoint
                | Kind::Pin
                | Kind::OutputPin
                | Kind::Expansion
                | Kind::ExpansionOutput => artist.draw_border_name(entity)?,
                _ => continue,
            };
            port_names.insert(index, name);
        }
        let fewest = artist.typesetter.look.number("groupinheritance");
        let arrangement = Self {
            heirs: heirs::find_heirs(diagram, &members.ties, fewest),
            is_inner: members.scope.is_some(),
            port_names,
            diagram,
            nodes,
            clusters,
            ties,
        };
        Ok(arrangement.with_room_for_heirs())
    }

    /// `insides` holds what goes on top of the figures of states with an inside of their own.
    pub fn draw(
        self,
        insides: &mut HashMap<usize, Picture>,
        artist: &mut Artist<'_, '_>,
    ) -> Result<Picture, RenderError> {
        if self.nodes.is_empty() {
            return Ok(Picture::default());
        }
        let places = self.find_places(artist)?;
        let is_single = self.is_single();
        let size = self
            .nodes
            .values()
            .next()
            .map(Figure::core_size)
            .unwrap_or_default();
        let drawings = self.draw_layout(&places, (insides, artist));
        Ok(if is_single {
            Picture::of_single(drawings, size)
        } else {
            Picture::frame(drawings)
        })
    }

    /// The innermost group around an element that is part of this layout.
    pub(super) fn cluster_of(&self, index: usize) -> Option<usize> {
        self.diagram.entities[index]
            .parent
            .filter(|parent| self.clusters.contains_key(parent))
    }

    /// PlantUML draws an element that is alone in its diagram without asking dot.
    fn is_single(&self) -> bool {
        let [entity] = self.diagram.entities.as_slice() else {
            return false;
        };
        self.diagram.links.is_empty()
            && self.diagram.family != Family::State
            && !entity.is_group()
            && entity.kind != Kind::Symbol(Keyword::Hexagon)
    }

    /// The fields and methods of an element that links end at.
    pub(super) fn members_of(&self, index: usize) -> Vec<String> {
        let ends = self.ties.iter().flat_map(|(tie, _)| {
            let link = &self.diagram.links[tie.link];
            [(tie.tail, &link.tail), (tie.head, &link.head)]
        });
        let mut members: Vec<_> = ends
            .filter(|(node, end)| *node == index && end.entity == index)
            .filter_map(|(_, end)| end.member.clone())
            .collect();
        members.sort_unstable();
        members.dedup();
        members
    }
}
