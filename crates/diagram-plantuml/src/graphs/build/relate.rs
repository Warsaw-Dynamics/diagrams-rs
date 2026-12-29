//! Links between elements.
//! Based on PlantUML MIT CommandLinkLollipop. Copyright 2009-2024 Arnaud Roques.
use super::{Builder, Labels, Outcome, kind_of_history, refuse};
use crate::graphs::{
    model::{End, Entity, Family, Form, Kind, Link, Pointer},
    reader::{Item, read_statement},
    syntax::{
        Arrow, Attribute, Head, Line, Name, Point, Pseudo, Quoting, Relation, Statement, Turn,
    },
};

/// Which side of the arrow an element stands at.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Source,
    Target,
}

impl Builder<'_> {
    pub(super) fn relate(&mut self, relation: &Relation<'_>, line: usize) -> Outcome<()> {
        if self.diagram.family == Family::State && is_written_backwards(&relation.arrow) {
            return self.relate(&read_backwards(relation), line);
        }
        let is_backwards = relation.arrow.tail != Head::None && relation.arrow.head == Head::None;
        let (first, second) = match is_backwards {
            true => (Role::Target, Role::Source),
            false => (Role::Source, Role::Target),
        };
        if let Some(ends) = self.find_couples(relation) {
            return self.relate_couples(ends, relation, line);
        }
        if self.diagram.family == Family::Class
            && let Some(side) = find_lollipop(relation)
        {
            return self.relate_lollipop(side, relation, line);
        }
        let tail = self.read_end(&relation.before, first, line)?;
        let after: Vec<_> = relation.after.iter().rev().copied().collect();
        let head = self.read_end(&after, second, line)?;
        let link = self.dress(
            Link::new(tail, head, line).with_arrow(&relation.arrow),
            relation,
        );
        if self.diagram.family == Family::State && self.stands_apart(&link) {
            return self.relate_through_label(link, relation.arrow.turn);
        }
        let link = turn(link, relation.arrow.turn);
        self.last_link = Some(self.add_link(link)?);
        Ok(())
    }

    /// Every lollipop is a new element, even if another one has its name.
    fn relate_lollipop(
        &mut self,
        (side, title): (Role, &str),
        relation: &Relation<'_>,
        line: usize,
    ) -> Outcome<()> {
        let after: Vec<_> = relation.after.iter().rev().copied().collect();
        let owner = match side {
            Role::Source => self.read_end(&after, Role::Target, line)?,
            Role::Target => self.read_end(&relation.before, Role::Source, line)?,
        };
        let name = self.new_name("lollipop");
        let entity = self.create_in(self.group(), &name, (Kind::Lollipop, line))?;
        self.diagram.entities[entity].title = title.to_owned();
        let is_crowded = relation.arrow.length == 1 && self.count_flat_lollipops(owner.entity) > 1;
        let lollipop = End {
            entity,
            ..End::default()
        };
        let (tail, head) = match side {
            Role::Source => (lollipop, owner),
            Role::Target => (owner, lollipop),
        };
        let length = relation.arrow.length + usize::from(is_crowded);
        let link = self.dress(
            Link {
                length,
                ..Link::new(tail, head, line)
            },
            relation,
        );
        self.last_link = Some(self.add_link(link)?);
        Ok(())
    }

    fn count_flat_lollipops(&self, owner: usize) -> usize {
        let is_lollipop = |end: &End| self.diagram.entities[end.entity].kind == Kind::Lollipop;
        let links = self.diagram.links.iter().filter(|link| link.length == 1);
        let owned = links.filter(|link| [link.tail.entity, link.head.entity].contains(&owner));
        owned
            .filter(|link| is_lollipop(&link.tail) || is_lollipop(&link.head))
            .count()
    }

    /// Whether the text of a transition is an element of its own.
    fn stands_apart(&self, link: &Link) -> bool {
        let is_wished = self.labels == Labels::AsNodes
            || link.styles.iter().any(|style| style.contains("node"));
        is_wished && link.label.is_some()
    }

    fn relate_through_label(&mut self, link: Link, direction: Option<Turn>) -> Outcome<()> {
        let name = self.new_name("transition");
        let label = self.create_in(self.group(), &name, (Kind::Label, link.source_line))?;
        self.diagram.entities[label].title = link.label.clone().unwrap_or_default();
        let middle = End {
            entity: label,
            ..End::default()
        };
        let whole = Link {
            label: None,
            length: 2,
            ..link
        };
        let halves = [
            Link {
                head: middle.clone(),
                head_mark: Head::None,
                tail_mark: Head::None,
                ..whole.clone()
            },
            Link {
                tail: middle,
                ..whole
            },
        ];
        for half in halves {
            let is_backwards = matches!(direction, Some(Turn::Left | Turn::Up));
            self.last_link =
                Some(self.add_link(if is_backwards { half.reversed() } else { half })?);
        }
        Ok(())
    }

    /// Rows of a map such as `key *--> element`.
    pub(super) fn link_rows(&mut self, map: usize, item: &Item<'_>) -> Outcome<()> {
        for (key, arrow) in item.body.iter().filter_map(|row| row.split_once("*-")) {
            let text = format!("key -{arrow}");
            let Ok(Statement::Relation(relation)) = read_statement(&text) else {
                return refuse("a row of a map that is neither a value nor a link");
            };
            let after: Vec<_> = relation.after.iter().rev().copied().collect();
            let head = self.read_end(&after, Role::Target, item.line)?;
            let member = Some(key.trim().to_owned());
            let tail = End {
                entity: map,
                member,
                ..End::default()
            };
            self.add_link(Link::new(tail, head, item.line).with_arrow(&relation.arrow))?;
        }
        Ok(())
    }

    /// The element first, its labels after it.
    fn read_end(&mut self, points: &[Point<'_>], role: Role, line: usize) -> Outcome<End> {
        let mut end = End::default();
        let mut has_entity = false;
        for point in points {
            match point {
                Point::Name(name) if has_entity && name.quoting == Quoting::Component => {
                    end.qualifier = Some(name.text.to_owned());
                }
                Point::Name(name) if has_entity => end.label = Some(name.text.to_owned()),
                Point::Name(name) => {
                    (end.entity, end.member) = self.mention_member(*name, line)?;
                    has_entity = true;
                }
                Point::Pseudo(pseudo) => {
                    end.entity =
                        self.mention_pseudo(self.group(), kind_of_pseudo(*pseudo, role), line)?;
                    has_entity = true;
                }
                Point::Inner(owner, pseudo) => {
                    end.entity = self.mention_history(owner, *pseudo, line)?;
                    has_entity = true;
                }
                Point::Role(text) => end.role = Some((*text).to_owned()),
                Point::Stereotype(text) => {
                    let entity: &mut Entity = &mut self.diagram.entities[end.entity];
                    entity.stereotypes.push((*text).to_owned());
                }
                Point::Keyword(_) => {}
            }
        }
        Ok(end)
    }

    fn mention_history(&mut self, owner: &str, pseudo: Pseudo, line: usize) -> Outcome<usize> {
        let name = Name {
            text: owner,
            quoting: Quoting::Plain,
        };
        let owner = self.mention(name, line)?;
        self.diagram.entities[owner].form = Form::Group;
        self.mention_pseudo(Some(owner), kind_of_history(pseudo), line)
    }

    /// Reads `Class::member` unless the whole is the name of an element.
    pub(super) fn mention_member(
        &mut self,
        name: Name<'_>,
        line: usize,
    ) -> Outcome<(usize, Option<String>)> {
        let is_whole = self.names.find(self.naming_group(), name.text).is_some()
            || self.names.separator() == Some("::")
            || self.diagram.family == Family::State;
        let split = name
            .text
            .rsplit_once("::")
            .filter(|(owner, member)| !owner.is_empty() && !member.is_empty());
        match split {
            Some((owner, member)) if !is_whole => {
                let owner = Name {
                    text: owner,
                    ..name
                };
                Ok((
                    self.mention(owner, line)?,
                    Some(member.trim_matches('"').to_owned()),
                ))
            }
            _ => Ok((self.mention(name, line)?, None)),
        }
    }

    pub(super) fn dress(&self, link: Link, relation: &Relation<'_>) -> Link {
        let mut link = link;
        link.weight = relation
            .weight
            .and_then(|weight| weight.parse::<f64>().ok())
            .map(|weight| weight as u32);
        for attribute in &relation.attributes {
            match attribute {
                Attribute::Text(text) if self.diagram.family == Family::State => {
                    link.label = Some((*text).trim().to_owned()).filter(|label| !label.is_empty());
                }
                Attribute::Text(text) => link = with_label(link, text),
                Attribute::Stereotype(text) => link.stereotypes.push((*text).to_owned()),
                Attribute::Link(address) => link.hyperlink = Some((*address).to_owned()),
                Attribute::Color(color) => link.styles.extend(color.split(';').map(name_color)),
                _ => {}
            }
        }
        if self.diagram.family == Family::State {
            link.tail_mark = as_state_mark(link.tail_mark);
            link.head_mark = as_state_mark(link.head_mark);
        }
        link
    }
}

/// The side and the name of the interface in `Name ()- Class` and `Class -() Name`.
fn find_lollipop<'s>(relation: &Relation<'s>) -> Option<(Role, &'s str)> {
    let (side, points) = match (relation.arrow.tail, relation.arrow.head) {
        (Head::Lollipop, Head::None) => (Role::Source, &relation.before),
        (Head::None, Head::Lollipop) => (Role::Target, &relation.after),
        _ => return None,
    };
    let name = points.iter().find_map(|point| match point {
        Point::Name(name) => Some(name.text),
        _ => None,
    })?;
    Some((side, name))
}

/// `B <-- A` leads from A to B.
fn is_written_backwards(arrow: &Arrow<'_>) -> bool {
    let is_pointed = matches!(arrow.tail, Head::Arrow | Head::ArrowCircle);
    is_pointed && matches!(arrow.head, Head::None | Head::NotNavigable)
}

/// The transition from its start to its end; without a direction it points to the left.
fn read_backwards<'s>(relation: &Relation<'s>) -> Relation<'s> {
    let turned = |points: &[Point<'s>]| points.iter().rev().copied().collect();
    Relation {
        before: turned(&relation.after),
        after: turned(&relation.before),
        arrow: Arrow {
            tail: relation.arrow.head,
            head: relation.arrow.tail,
            turn: relation.arrow.turn.or(Some(Turn::Left)),
            ..relation.arrow.clone()
        },
        ..relation.clone()
    }
}

fn kind_of_pseudo(pseudo: Pseudo, role: Role) -> Kind {
    match (pseudo, role) {
        (Pseudo::Circle, Role::Source) => Kind::Start,
        (Pseudo::Circle, Role::Target) => Kind::End,
        _ => kind_of_history(pseudo),
    }
}

fn as_state_mark(mark: Head) -> Head {
    match mark {
        Head::NotNavigable => Head::CircleCross,
        other => other,
    }
}

/// The parts of `#red;line.dashed;text:blue` as they would stand in the arrow's brackets.
fn name_color(part: &str) -> String {
    match part.trim() {
        "line.dashed" => "dashed".into(),
        "line.dotted" => "dotted".into(),
        "line.bold" => "bold".into(),
        part if part.starts_with("text:") => part.into(),
        part => format!(
            "#{}",
            part.trim_start_matches("line:").trim_start_matches('#')
        ),
    }
}

/// Arrows to the left and up are arrows to the right and down that are read backwards.
fn turn(link: Link, turn: Option<Turn>) -> Link {
    let length = match turn {
        Some(Turn::Left | Turn::Right) => 1,
        Some(Turn::Up | Turn::Down) => link.length.max(2),
        None => link.length,
    };
    let link = Link { length, ..link };
    match turn {
        Some(Turn::Left | Turn::Up) => link.reversed(),
        _ => link,
    }
}

/// What PlantUML takes for quotation marks.
const QUOTES: [char; 3] = ['"', '“', '”'];
/// What it takes away around a whole text.
const OUTER_QUOTES: [char; 5] = ['"', '“', '”', '«', '»'];

/// Reads `: "1" owns "many"`, unless the ends have their labels already.
fn with_label(link: Link, text: &str) -> Link {
    let mut link = link;
    let text = text.trim();
    let is_free = link.tail.label.is_none() && link.head.label.is_none();
    let Some((first, label, second)) = split_quantities(text).filter(|_| is_free) else {
        // Quotation marks keep the blanks inside them.
        let label = strip_quotes(strip_quotes(text));
        (link.label, link.pointer) = read_label(label);
        if label.is_empty() && !text.is_empty() {
            // A label without text takes the room of a blank, no label takes none.
            link.label = Some(" ".to_owned());
        }
        return link;
    };
    let quantity = |text: &str| Some(text.to_owned()).filter(|text| !text.is_empty());
    link.tail.label = quantity(first);
    link.head.label = quantity(second);
    (link.label, link.pointer) = read_label(label.trim());
    link
}

/// The labels at the first end, in the middle and at the second end.
fn split_quantities(text: &str) -> Option<(&str, &str, &str)> {
    let parts: Vec<_> = text.split(QUOTES).collect();
    let (first, label, second) = match parts.as_slice() {
        ["", first, label] => (*first, *label, ""),
        [label, second, ""] => ("", *label, *second),
        ["", first, label, second, ""] if !second.is_empty() => (*first, *label, *second),
        _ => return None,
    };
    let is_whole = !label.is_empty() && !(first.is_empty() && second.is_empty());
    is_whole.then_some((first, label, second))
}

fn strip_quotes(text: &str) -> &str {
    let inner = text
        .strip_prefix(OUTER_QUOTES)
        .and_then(|rest| rest.strip_suffix(OUTER_QUOTES));
    inner.unwrap_or(text)
}

/// Splits the triangle that shows the reading direction off a label.
fn read_label(text: &str) -> (Option<String>, Option<Pointer>) {
    let marks = [('<', Pointer::ToTail), ('>', Pointer::ToHead)];
    let found = marks.into_iter().find_map(|(mark, pointer)| {
        let double = [mark, mark].iter().collect::<String>();
        let rest = text
            .strip_prefix(mark)
            .filter(|_| !text.starts_with(&double) && text[1..].starts_with(' '));
        let rest = rest.or_else(|| {
            text.strip_suffix(mark)
                .filter(|rest| rest.is_empty() || rest.ends_with(' '))
        });
        Some((rest?.trim(), pointer))
    });
    let (label, pointer) = match found {
        Some((label, pointer)) => (label, Some(pointer)),
        None => (text, None),
    };
    (
        Some(label.to_owned()).filter(|label| !label.is_empty()),
        pointer,
    )
}

/// The line of a link that ties a note to its subject.
pub(in crate::graphs) const NOTE_LINE: Line = Line::Dashed;
