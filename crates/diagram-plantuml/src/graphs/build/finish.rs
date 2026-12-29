//! What can only be decided when the whole diagram is known.
use super::{Builder, square};
use crate::{
    RenderError,
    graphs::{
        model::{Diagram, End, Entity, Family, Form, Kind, Link, Origin, Presence},
        syntax::Keyword,
    },
};
use std::collections::{HashMap, HashSet};

impl Builder<'_> {
    pub(super) fn finish(self) -> Result<Diagram, RenderError> {
        let diagram = self.diagram;
        self.budget
            .charge(diagram.entities.len() + diagram.links.len())?;
        let entities = collect_keys(name_unknown(diagram.entities), &diagram.links);
        let links = match diagram.family {
            Family::Class => level_links(diagram.links),
            _ => diagram.links,
        };
        let diagram = Diagram {
            entities,
            links,
            ..diagram
        };
        Ok(sort_parents_first(square::tie_loose(diagram)))
    }
}

/// Names without a keyword are actors beside use cases and interfaces elsewhere.
fn name_unknown(entities: Vec<Entity>) -> Vec<Entity> {
    let is_usecase = entities.iter().any(|entity| {
        matches!(
            entity.kind,
            Kind::Symbol(
                Keyword::Usecase
                    | Keyword::BusinessUsecase
                    | Keyword::Actor
                    | Keyword::BusinessActor
            )
        )
    });
    let default = Kind::Symbol(if is_usecase {
        Keyword::Actor
    } else {
        Keyword::Circle
    });
    entities
        .into_iter()
        .map(|entity| Entity {
            kind: if entity.kind == Kind::Unknown {
                default
            } else {
                entity.kind
            },
            ..entity
        })
        .collect()
}

/// Tells classes about the qualifiers they have to be wide enough for.
fn collect_keys(entities: Vec<Entity>, links: &[Link]) -> Vec<Entity> {
    let mut entities = entities;
    for link in links.iter().filter(|link| link.length != 1) {
        for (side, end) in [&link.tail, &link.head].into_iter().enumerate() {
            entities[end.entity].keys[side].extend(end.qualifier.clone());
        }
    }
    entities
}

/// Shows `a.b.c` as one package when a and b were not declared and hold nothing else.
pub(in crate::graphs) fn pack_groups(diagram: Diagram) -> Diagram {
    let mut entities = diagram.entities;
    let linked: HashSet<_> = diagram
        .links
        .iter()
        .flat_map(|link| [link.tail.entity, link.head.entity])
        .collect();
    let mut children: HashMap<usize, usize> = HashMap::new();
    for parent in entities.iter().filter_map(|entity| entity.parent) {
        *children.entry(parent).or_default() += 1;
    }
    for index in 0..entities.len() {
        let Some(parent) = entities[index].parent else {
            continue;
        };
        let holder = &entities[parent];
        let is_only_child = holder.origin == Origin::Mentioned
            && children[&parent] == 1
            && !linked.contains(&parent);
        if entities[index].form != Form::Group || !is_only_child || holder.kind == Kind::Together {
            continue;
        }
        let title = format!("{}.{}", holder.title, entities[index].title);
        let grandparent = holder.parent;
        entities[parent].presence = Presence::Gone;
        entities[index].title = title;
        entities[index].parent = grandparent;
    }
    Diagram {
        entities,
        ..diagram
    }
}

/// Links between the same two classes all run sideways when one of them does.
fn level_links(links: Vec<Link>) -> Vec<Link> {
    let ends = |link: &Link| {
        let (tail, head) = (link.tail.entity, link.head.entity);
        (tail.min(head), tail.max(head))
    };
    let level: HashSet<_> = links
        .iter()
        .filter(|link| link.length == 1)
        .map(ends)
        .collect();
    links
        .into_iter()
        .map(|link| Link {
            length: if level.contains(&ends(&link)) {
                1
            } else {
                link.length
            },
            ..link
        })
        .collect()
}

/// An element that was mentioned before its group stands before it until now.
fn sort_parents_first(diagram: Diagram) -> Diagram {
    let is_sorted =
        |(index, entity): (usize, &Entity)| entity.parent.is_none_or(|parent| parent < index);
    if diagram.entities.iter().enumerate().all(is_sorted) {
        return diagram;
    }
    let mut order: Vec<_> = (0..diagram.entities.len()).collect();
    order.sort_by_key(|index| diagram.entities[*index].depth);
    let mut places = vec![0; order.len()];
    for (place, index) in order.iter().enumerate() {
        places[*index] = place;
    }
    let entities = order.iter().map(|index| {
        let entity = diagram.entities[*index].clone();
        Entity {
            parent: entity.parent.map(|parent| places[parent]),
            ..entity
        }
    });
    let at = |end: End| End {
        entity: places[end.entity],
        ..end
    };
    Diagram {
        entities: entities.collect(),
        links: diagram
            .links
            .into_iter()
            .map(|link| Link {
                tail: at(link.tail.clone()),
                head: at(link.head.clone()),
                ..link
            })
            .collect(),
        ..diagram
    }
}
