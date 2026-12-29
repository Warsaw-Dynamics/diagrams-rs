//! Classes that describe the association between two others: `(A, B) .. C`.
//! Follows PlantUML MIT AbstractClassOrObjectDiagram.Association. Copyright 2009-2024 Arnaud Roques.
use super::{Builder, Outcome, refuse};
use crate::graphs::{
    model::{End, Family, Kind, Link, LinkKind, Presence},
    syntax::{Head, Name, Point, Quoting, Relation},
};

/// What stands at one side of an arrow to or from an association.
pub(super) enum Party<'s> {
    Couple(&'s str, &'s str),
    Class(Name<'s>),
}

/// The start and the end of a link between a point and a class.
type Order = fn(usize, usize) -> (usize, usize);

/// An association that a class describes, with a point halfway.
#[derive(Clone, Copy, Debug)]
pub(super) struct Association {
    couple: (usize, usize),
    point: usize,
    class: usize,
}

impl Builder<'_> {
    /// Both sides, when at least one is an association.
    pub(super) fn find_couples<'s>(&self, relation: &Relation<'s>) -> Option<[Party<'s>; 2]> {
        if self.diagram.family != Family::Class {
            return None;
        }
        let parties = [
            read_party(relation.before.first()?)?,
            read_party(relation.after.last()?)?,
        ];
        let is_couple = |party: &Party<'_>| matches!(party, Party::Couple(..));
        parties.iter().any(is_couple).then_some(parties)
    }

    pub(super) fn relate_couples(
        &mut self,
        parties: [Party<'_>; 2],
        relation: &Relation<'_>,
        line: usize,
    ) -> Outcome<()> {
        let link = Link::new(End::default(), End::default(), line).with_arrow(&relation.arrow);
        let link = self.dress(link, relation);
        match parties {
            [Party::Couple(a, b), Party::Couple(c, d)] => {
                let (first, second) = (self.find_couple(a, b)?, self.find_couple(c, d)?);
                let points = (
                    self.create_point(first, line)?,
                    self.create_point(second, line)?,
                );
                self.insert_point(first, (points.0, line))?;
                self.insert_point(second, (points.1, line))?;
                self.tie((points.0, points.1, 1), link)
            }
            [Party::Couple(a, b), Party::Class(class)] => {
                let couple = self.find_couple(a, b)?;
                let class = self.mention(class, line)?;
                self.describe_couple(couple, class, (link, |point, class| (point, class)))
            }
            [Party::Class(class), Party::Couple(a, b)] => {
                let couple = self.find_couple(a, b)?;
                let class = self.mention(class, line)?;
                self.describe_couple(couple, class, (link, |point, class| (class, point)))
            }
            [Party::Class(_), Party::Class(_)] => Ok(()),
        }
    }

    fn find_couple(&self, first: &str, second: &str) -> Outcome<(usize, usize)> {
        let group = self.naming_group();
        let find = |name: &str| self.names.find(group, name);
        match (find(first), find(second)) {
            (Some(first), Some(second)) => Ok((first, second)),
            _ => refuse(format!(
                "an association between unknown classes: {first:?}, {second:?}"
            )),
        }
    }

    /// Ties `class` to the association; `order` tells the start of the link from its end.
    fn describe_couple(
        &mut self,
        couple: (usize, usize),
        class: usize,
        (link, order): (Link, Order),
    ) -> Outcome<()> {
        let is_same = |other: &&Association| {
            other.couple == couple || (other.couple.1, other.couple.0) == couple
        };
        let same: Vec<_> = self.associations.iter().filter(is_same).copied().collect();
        let line = link.source_line;
        match same.as_slice() {
            [] => {
                let point = self.create_point(couple, line)?;
                self.associations.push(Association {
                    couple,
                    point,
                    class,
                });
                let whole = self.insert_point(couple, (point, line))?;
                let is_level = whole == 1 && couple.0 != couple.1;
                let length = if is_level || (whole == 2 && couple.0 == couple.1) {
                    2
                } else {
                    1
                };
                let (tail, head) = order(point, class);
                self.tie((tail, head, length), link)
            }
            [first] => self.describe_again(*first, class, link),
            _ => refuse("more than two classes for the same association"),
        }
    }

    /// The second class of an association gets a point of its own beside the first one.
    fn describe_again(&mut self, first: Association, class: usize, link: Link) -> Outcome<()> {
        let line = link.source_line;
        let point = self.create_point(first.couple, line)?;
        self.associations.push(Association {
            point,
            class,
            ..first
        });
        self.steepen(first);
        self.insert_point(first.couple, (point, line))?;
        self.turn_to_class(first);
        self.tie((point, class, 1), link)?;
        let hidden = Link {
            kind: LinkKind::Unseen,
            presence: Presence::Invisible,
            ..Link::new(End::default(), End::default(), line)
        };
        self.tie((first.point, point, 1), hidden)
    }

    /// An association in one rank gets steep once it needs room for a second point.
    fn steepen(&mut self, association: Association) {
        let Association {
            couple,
            point,
            class,
        } = association;
        let halves = [couple.0, couple.1].map(|end| self.find_link(end, point));
        let is_level = halves[0].is_some_and(|half| self.diagram.links[half].length == 1);
        if !is_level {
            return;
        }
        for half in halves.into_iter().flatten() {
            self.diagram.links[half].length = 2;
        }
        if let Some(link) = self.find_link(point, class) {
            self.diagram.links[link].length = 1;
        }
    }

    /// The link of the first class then leads from the class to the point.
    fn turn_to_class(&mut self, association: Association) {
        let Some(at) = self.find_link(association.point, association.class) else {
            return;
        };
        if self.diagram.links[at].tail.entity == association.point {
            let link = self.diagram.links.remove(at);
            self.diagram.links.push(link.reversed());
        }
    }

    fn find_link(&self, first: usize, second: usize) -> Option<usize> {
        self.diagram
            .links
            .iter()
            .rposition(|link| link.joins(first, second))
    }

    /// Puts a point into the link of two classes and returns the length the link had.
    fn insert_point(
        &mut self,
        (first, second): (usize, usize),
        (point, line): (usize, usize),
    ) -> Outcome<usize> {
        let whole = match self.find_link(first, second) {
            Some(index) => self.diagram.links.remove(index),
            None => Link::new(end_at(first), end_at(second), line),
        };
        self.last_link = None;
        let length = whole.length;
        self.add_link(Link {
            head: end_at(point),
            head_mark: Head::None,
            ..whole.clone()
        })?;
        self.add_link(Link {
            tail: end_at(point),
            tail_mark: Head::None,
            label: None,
            pointer: None,
            note: None,
            ..whole
        })?;
        Ok(length)
    }

    fn create_point(&mut self, (first, second): (usize, usize), line: usize) -> Outcome<usize> {
        let parent_of = |entity: usize| self.diagram.entities[entity].parent;
        let parent = match parent_of(first) == parent_of(second) {
            true => parent_of(first),
            false => self.group(),
        };
        let name = self.new_name("junction");
        let point = self.create_in(parent, &name, (Kind::Junction, line))?;
        self.diagram.entities[point].title = String::new();
        Ok(point)
    }

    fn tie(&mut self, (tail, head, length): (usize, usize, usize), link: Link) -> Outcome<()> {
        self.add_link(Link {
            tail: end_at(tail),
            head: end_at(head),
            length,
            ..link
        })?;
        Ok(())
    }
}

fn end_at(entity: usize) -> End {
    End {
        entity,
        ..End::default()
    }
}

fn read_party<'s>(point: &Point<'s>) -> Option<Party<'s>> {
    let Point::Name(name) = point else {
        return None;
    };
    match name.text.split_once(',') {
        Some((first, second)) if name.quoting == Quoting::Usecase => {
            let clean = |text: &'s str| text.trim().trim_matches('"');
            Some(Party::Couple(clean(first), clean(second)))
        }
        _ => Some(Party::Class(*name)),
    }
}
