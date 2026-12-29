//! Notes beside elements, on links and on their own.
use super::{Builder, Outcome, refuse, relate::NOTE_LINE};
use crate::graphs::{
    model::{End, Entity, Kind, Link, LinkKind, LinkNote, MemberNote, Origin, Presence},
    reader::Item,
    syntax::{Attribute, Flow, Name, Note, Side, Subject},
};

impl Builder<'_> {
    pub(super) fn annotate(&mut self, note: &Note<'_>, item: &Item<'_>) -> Outcome<()> {
        let lines = read_lines(note, item);
        match note.subject {
            Subject::Named(name) => self
                .create_note(name.text, note, (lines, item.line))
                .map(|_| ()),
            Subject::Link(side) => self.annotate_link((note, side), lines),
            Subject::Last(side) => match self.last {
                Some(entity) => self.attach(
                    End {
                        entity,
                        ..End::default()
                    },
                    (note, side),
                    (lines, item.line),
                ),
                None => refuse("a note without an element"),
            },
            Subject::Of(side, name) => {
                let (entity, member) = self.find_subject(name, item.line)?;
                match member {
                    Some(member) => self.attach_tip(
                        (entity, side),
                        read_member_note(member, lines, note),
                        item.line,
                    ),
                    None => {
                        let subject = End {
                            entity,
                            ..End::default()
                        };
                        self.attach(subject, (note, side), (lines, item.line))
                    }
                }
            }
        }
    }

    fn find_subject(&mut self, name: Name<'_>, line: usize) -> Outcome<(usize, Option<String>)> {
        let found = self.names.find(self.naming_group(), name.text);
        match found {
            Some(entity) => Ok((entity, None)),
            None => self.mention_member(name, line),
        }
    }

    fn create_note(
        &mut self,
        name: &str,
        note: &Note<'_>,
        (lines, line): (Vec<String>, usize),
    ) -> Outcome<usize> {
        let index = self.create_in(self.group(), name, (Kind::Note, line))?;
        let entity = &mut self.diagram.entities[index];
        entity.origin = Origin::Declared;
        entity.title = String::new();
        entity.apply(&note.attributes);
        entity.body = lines;
        self.last = Some(index);
        Ok(index)
    }

    fn attach(
        &mut self,
        subject: End,
        (note, side): (&Note<'_>, Side),
        text: (Vec<String>, usize),
    ) -> Outcome<()> {
        let line = text.1;
        let name = self.new_name("note");
        let entity = self.create_note(&name, note, text)?;
        let created = End {
            entity,
            ..End::default()
        };
        let side = turn_side(side, self.diagram.flow);
        let (tail, head) = match side {
            Side::Left | Side::Top => (created, subject),
            Side::Right | Side::Bottom => (subject, created),
        };
        self.add_link(Link {
            kind: LinkKind::Note,
            line: NOTE_LINE,
            length: if matches!(side, Side::Left | Side::Right) {
                1
            } else {
                2
            },
            ..Link::new(tail, head, line)
        })?;
        Ok(())
    }

    /// Notes on members at the same side of an element stand below each other.
    fn attach_tip(
        &mut self,
        (subject, side): (usize, Side),
        note: MemberNote,
        line: usize,
    ) -> Outcome<()> {
        let side = turn_side(side, self.diagram.flow);
        let group = self.naming_group();
        let name = format!("[tips {side:?} {}]", self.diagram.entities[subject].name);
        if let Some(tips) = self.names.child(group, &name) {
            self.diagram.entities[tips].add_tip(note);
            return Ok(());
        }
        let tips = self.create_in(self.group(), &name, (Kind::Tips, line))?;
        self.diagram.entities[tips].title = String::new();
        self.diagram.entities[tips].add_tip(note);
        self.last = Some(tips);
        let end = |entity| End {
            entity,
            ..End::default()
        };
        let (tail, head) = match side {
            Side::Right => (subject, tips),
            _ => (tips, subject),
        };
        self.add_link(Link {
            kind: LinkKind::Unseen,
            presence: Presence::Invisible,
            length: 1,
            ..Link::new(end(tail), end(head), line)
        })?;
        Ok(())
    }

    fn annotate_link(
        &mut self,
        (note, side): (&Note<'_>, Side),
        lines: Vec<String>,
    ) -> Outcome<()> {
        let Some(link) = self.last_link else {
            return refuse("a note without a link");
        };
        let colors = note
            .attributes
            .iter()
            .filter_map(|attribute| match attribute {
                Attribute::Color(color) => Some((*color).to_owned()),
                _ => None,
            });
        self.diagram.links[link].note = Some(LinkNote {
            lines,
            colors: colors.collect(),
            side,
        });
        Ok(())
    }
}

impl Entity {
    /// A later note on the same member replaces the earlier one.
    fn add_tip(&mut self, note: MemberNote) {
        match self.tips.iter_mut().find(|tip| tip.member == note.member) {
            Some(tip) => *tip = note,
            None => self.tips.push(note),
        }
    }
}

fn read_member_note(member: String, lines: Vec<String>, note: &Note<'_>) -> MemberNote {
    let colors = note
        .attributes
        .iter()
        .filter_map(|attribute| match attribute {
            Attribute::Color(color) => Some((*color).to_owned()),
            _ => None,
        });
    let stereotypes = note
        .attributes
        .iter()
        .filter_map(|attribute| match attribute {
            Attribute::Stereotype(text) => Some((*text).to_owned()),
            _ => None,
        });
    MemberNote {
        member,
        lines,
        colors: colors.collect(),
        stereotypes: stereotypes.collect(),
    }
}

/// A note beside an element is above or below it when ranks run from left to right.
fn turn_side(side: Side, flow: Flow) -> Side {
    match (flow, side) {
        (Flow::Down, side) => side,
        (Flow::Right, Side::Left) => Side::Top,
        (Flow::Right, Side::Right) => Side::Bottom,
        (Flow::Right, Side::Top) => Side::Left,
        (Flow::Right, Side::Bottom) => Side::Right,
    }
}

fn read_lines(note: &Note<'_>, item: &Item<'_>) -> Vec<String> {
    let text = note.quoted.or_else(|| {
        note.attributes
            .iter()
            .find_map(|attribute| match attribute {
                Attribute::Text(text) => Some(*text),
                _ => None,
            })
    });
    match text {
        Some(text) => vec![text.to_owned()],
        None => strip_indent(&item.body),
    }
}

/// Removes the indentation the lines share.
fn strip_indent(lines: &[&str]) -> Vec<String> {
    let indent = |line: &&str| line.len() - line.trim_start().len();
    let shared = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(indent)
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| line.get(shared..).unwrap_or("").to_owned())
        .collect()
}
