//! Which elements are laid out together. A state whose inside has no links to the outside is laid out on its own and
//! then takes part in the layout around it as one box, which is what makes concurrent regions possible.
//! Based on PlantUML MIT ConcurrentStates and others. Copyright 2009-2024 Arnaud Roques.
use super::model::{Diagram, Entity, Family, Kind};
use std::collections::{BTreeMap, HashSet};

/// The inside of a state, or of the diagram, and the number of the concurrent region there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Scope {
    pub group: Option<usize>,
    pub region: usize,
}

/// A link between elements of one scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Tie {
    pub link: usize,
    pub tail: usize,
    pub head: usize,
}

/// What is laid out together, in the order of the source.
#[derive(Clone, Debug, Default)]
pub(super) struct Members {
    /// The group they are the inside of.
    pub scope: Option<usize>,
    pub entities: Vec<usize>,
    pub ties: Vec<Tie>,
}

#[derive(Debug)]
pub(super) struct Scopes {
    own: Vec<bool>,
    /// Groups, or the diagram, whose regions are tied together and thus drawn as one.
    merged: HashSet<Option<usize>>,
    members: BTreeMap<Scope, Members>,
}

impl Scopes {
    pub fn new(diagram: &Diagram) -> Self {
        let own = find_own(diagram);
        let mut scopes = Self {
            own,
            merged: HashSet::new(),
            members: BTreeMap::new(),
        };
        scopes.merged = scopes.find_merged(diagram);
        for (index, entity) in diagram.entities.iter().enumerate() {
            if entity.is_present() {
                let home = scopes.home(&diagram.entities, index);
                scopes.members.entry(home).or_default().entities.push(index);
            }
        }
        for (index, link) in diagram
            .links
            .iter()
            .enumerate()
            .filter(|(_, link)| link.presence != super::model::Presence::Gone)
        {
            if let Some((scope, tail, head)) =
                scopes.meet(&diagram.entities, (link.tail.entity, link.head.entity))
            {
                scopes.members.entry(scope).or_default().ties.push(Tie {
                    link: index,
                    tail,
                    head,
                });
            }
        }
        scopes
    }

    /// Whether the inside of a group is a drawing of its own.
    pub fn is_own(&self, group: usize) -> bool {
        self.own[group]
    }

    pub fn members(&self, scope: Scope) -> Members {
        Members {
            scope: scope.group,
            ..self.members.get(&scope).cloned().unwrap_or_default()
        }
    }

    fn has_regions(&self, group: Option<usize>) -> bool {
        !self.merged.contains(&group)
    }

    /// How many drawings the inside of a group, or of the diagram, consists of.
    pub fn count_regions(&self, diagram: &Diagram, group: Option<usize>) -> usize {
        let separators = group.map_or(&diagram.regions, |group| &diagram.entities[group].regions);
        match self.has_regions(group) {
            true => separators.len() + 1,
            false => 1,
        }
    }

    fn home(&self, entities: &[Entity], index: usize) -> Scope {
        let mut inner = index;
        while let Some(parent) = entities[inner].parent
            && !self.own[parent]
        {
            inner = parent;
        }
        let group = entities[inner].parent;
        let region = if self.has_regions(group) {
            entities[inner].region
        } else {
            0
        };
        Scope { group, region }
    }

    /// The scopes around an element, each with what stands for the element there.
    fn climb(&self, entities: &[Entity], index: usize) -> Vec<(Scope, usize)> {
        let mut steps = Vec::new();
        let mut next = Some(index);
        while let Some(index) = next {
            let home = self.home(entities, index);
            steps.push((home, index));
            next = home.group;
        }
        steps
    }

    fn meet(
        &self,
        entities: &[Entity],
        (tail, head): (usize, usize),
    ) -> Option<(Scope, usize, usize)> {
        let heads = self.climb(entities, head);
        self.climb(entities, tail)
            .into_iter()
            .find_map(|(scope, tail)| {
                let (_, head) = heads.iter().find(|(other, _)| *other == scope)?;
                Some((scope, tail, *head))
            })
    }

    fn find_merged(&self, diagram: &Diagram) -> HashSet<Option<usize>> {
        let mut merged = HashSet::new();
        for link in &diagram.links {
            let tails = self.climb(&diagram.entities, link.tail.entity);
            let heads = self.climb(&diagram.entities, link.head.entity);
            let crossing = tails.iter().find_map(|(tail, _)| {
                let head = heads.iter().find(|(head, _)| head.group == tail.group)?.0;
                Some((tail.group, head.region != tail.region))
            });
            if let Some((group, true)) = crossing {
                merged.insert(group);
            }
        }
        merged
    }
}

/// Groups strictly around an element, innermost first.
fn groups_around(entities: &[Entity], index: usize) -> Vec<usize> {
    let mut groups = Vec::new();
    let mut next = entities[index].parent;
    while let Some(group) = next {
        groups.push(group);
        next = entities[group].parent;
    }
    groups
}

fn find_own(diagram: &Diagram) -> Vec<bool> {
    let entities = &diagram.entities;
    let is_state = |entity: &Entity| {
        diagram.family == Family::State && entity.is_group() && entity.kind == Kind::State
    };
    let filled: HashSet<_> = entities.iter().filter_map(|entity| entity.parent).collect();
    let mut own: Vec<_> = entities
        .iter()
        .enumerate()
        .map(|(index, entity)| is_state(entity) && filled.contains(&index))
        .collect();
    for link in &diagram.links {
        let tails = groups_around(entities, link.tail.entity);
        let heads = groups_around(entities, link.head.entity);
        let crossed = tails
            .iter()
            .filter(|group| !heads.contains(group))
            .chain(heads.iter().filter(|group| !tails.contains(group)));
        for group in crossed.filter(|group| entities[**group].regions.is_empty()) {
            own[*group] = false;
        }
    }
    own
}
