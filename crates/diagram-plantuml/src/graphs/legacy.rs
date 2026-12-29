//! Activity diagrams in the old syntax are graphs: activities, bars and diamonds with links between them.
//! Follows PlantUML MIT ActivityDiagram, CommandLinkActivity, CommandIf and CommandPartition.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    Model,
    build::relate::NOTE_LINE,
    model::{Diagram, End, Entity, Family, Form, Kind, Link, LinkKind, LinkNote, Origin, Presence},
    syntax::{Flow, Head, Keyword, Line, Side},
    visibility::Visibility,
};
use crate::parser::legacy::syntax::{Arrow, Direction, Look, Place, Shaft, Step, Subject, Target};
use std::collections::HashMap;

type Outcome<T> = Result<T, &'static str>;

/// Nests and connects the statements of a diagram.
#[derive(Default)]
pub(crate) struct LegacyBuilder {
    entities: Vec<Entity>,
    links: Vec<Link>,
    names: HashMap<String, usize>,
    /// The activity an arrow without a start leaves.
    last: Option<usize>,
    /// The diamonds of open conditions.
    tests: Vec<usize>,
    /// The open partitions.
    open: Vec<usize>,
}

/// Which end of an arrow a place is, which tells the two meanings of `(*)` apart.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Tail,
    Head,
}

impl LegacyBuilder {
    pub fn depth(&self) -> usize {
        self.open.len().max(self.tests.len())
    }

    pub fn apply(&mut self, step: Step) -> Outcome<()> {
        match step {
            Step::Link { from, arrow, to } => {
                let tail = self.find_start(from)?;
                let head = self.find(to, Role::Head);
                self.connect(tail, &arrow, end_at(head));
                self.last = Some(head);
            }
            Step::If { from, arrow, test } => self.ask(from, arrow, test)?,
            Step::Else => {
                let test = self.tests.last().ok_or("an else without its if")?;
                self.last = Some(*test);
            }
            Step::EndIf => {
                self.tests.pop().ok_or("an endif without its if")?;
            }
            Step::Open { name, looks } => {
                let partition = self.find_partition(&name);
                self.wear(partition, looks);
                self.open.push(partition);
            }
            Step::Close => {
                self.open.pop().ok_or("the end of nothing open")?;
            }
            Step::Note {
                subject,
                looks,
                text,
            } => self.annotate(subject, looks, &text.unwrap_or_default())?,
        }
        Ok(())
    }

    pub fn finish(self) -> Model {
        Model {
            diagram: Diagram {
                family: Family::Activity,
                flow: Flow::Down,
                entities: self.entities,
                links: self.links,
                regions: Vec::new(),
            },
            visibility: Visibility::read(&[]).0,
            family: "activity",
            problems: Vec::new(),
        }
    }

    fn find_start(&mut self, from: Option<Target>) -> Outcome<usize> {
        match from {
            Some(from) => Ok(self.find(from, Role::Tail)),
            None => self.last.ok_or("an arrow without a start"),
        }
    }

    fn ask(&mut self, from: Option<Target>, arrow: Option<Arrow>, test: String) -> Outcome<()> {
        let tail = self.find_start(from)?;
        let name = format!("?{}", self.entities.len());
        let diamond = self.create(name, Kind::Choice, self.open.last().copied());
        let arrow = arrow.unwrap_or(Arrow {
            shaft: Shaft::Solid,
            length: 2,
            direction: None,
            styles: Vec::new(),
            label: None,
        });
        let head = End {
            // PlantUML keeps the room of a blank for an empty question.
            label: Some(if test.is_empty() {
                " ".to_owned()
            } else {
                test
            }),
            ..end_at(diamond)
        };
        self.connect(tail, &arrow, head);
        self.tests.push(diamond);
        self.last = Some(diamond);
        Ok(())
    }

    fn connect(&mut self, tail: usize, arrow: &Arrow, head: End) {
        let length = match arrow.direction {
            Some(Direction::Left | Direction::Right) => 1,
            Some(Direction::Up | Direction::Down) => arrow.length.max(2),
            None => arrow.length,
        };
        let link = Link {
            head_mark: Head::Arrow,
            line: match arrow.shaft {
                Shaft::Solid => Line::Solid,
                Shaft::Dotted => Line::Dotted,
            },
            length,
            label: arrow.label.as_deref().map(escape_heading),
            styles: arrow.styles.clone(),
            ..Link::new(end_at(tail), head, 0)
        };
        self.links.push(match arrow.direction {
            Some(Direction::Left | Direction::Up) => link.reversed(),
            _ => link,
        });
    }

    fn find(&mut self, target: Target, role: Role) -> usize {
        let parent = match &target.partition {
            Some(name) => Some(self.find_partition(name)),
            None => self.open.last().copied(),
        };
        let (name, kind, title) = match target.place {
            Place::Round(name) => match (role, name.as_str()) {
                (Role::Tail, _) | (_, "top") => ("(start)".to_owned(), Kind::Start, None),
                (Role::Head, name) => (format!("(end){name}"), Kind::End, None),
            },
            // `===x===` and `x` are one place.
            Place::Bar(name) => (name, Kind::Bar, None),
            Place::Activity { code, title } => (code, Kind::Activity, Some(title)),
        };
        let index = match self.names.get(&name) {
            Some(index) => *index,
            None => {
                let index = self.create(name, kind, parent);
                self.entities[index].title = title.unwrap_or_default();
                index
            }
        };
        self.wear(index, target.looks);
        index
    }

    fn find_partition(&mut self, name: &str) -> usize {
        let key = format!("{{{name}");
        if let Some(index) = self.names.get(&key) {
            return *index;
        }
        let parent = self.open.last().copied();
        let index = self.create(key, Kind::Symbol(Keyword::Package), parent);
        self.entities[index].title = name.to_owned();
        self.entities[index].form = Form::Group;
        index
    }

    fn create(&mut self, name: String, kind: Kind, parent: Option<usize>) -> usize {
        let index = self.entities.len();
        self.names.insert(name.clone(), index);
        self.entities.push(Entity {
            serial: index,
            short_name: name.clone(),
            name,
            parent,
            depth: parent.map_or(1, |parent| self.entities[parent].depth + 1),
            region: 0,
            regions: Vec::new(),
            kind,
            form: Form::Leaf,
            presence: Presence::Shown,
            origin: Origin::Declared,
            title: String::new(),
            generic: None,
            is_shaped: false,
            stereotypes: Vec::new(),
            tags: Vec::new(),
            colors: Vec::new(),
            outlines: Vec::new(),
            hyperlink: None,
            visibility: None,
            body: Vec::new(),
            tips: Vec::new(),
            keys: Default::default(),
            line: 0,
        });
        index
    }

    fn wear(&mut self, index: usize, looks: Vec<Look>) {
        let entity = &mut self.entities[index];
        for look in looks {
            match look {
                Look::Color(color) => entity.colors.push(color.trim_start_matches('#').to_owned()),
                Look::Stereotype(text) => entity.stereotypes.push(text),
                Look::Link(address) => entity.hyperlink = Some(address),
            }
        }
    }

    fn annotate(&mut self, subject: Subject, looks: Vec<Look>, text: &str) -> Outcome<()> {
        let lines = text.lines().map(str::to_owned).collect();
        let (side, subject) = match subject {
            Subject::Link => return self.annotate_link(lines),
            Subject::Nothing => {
                self.create_note(looks, lines);
                return Ok(());
            }
            Subject::Last(side) => (side, self.last.ok_or("a note without an activity")?),
            Subject::Of(side, place) => {
                let target = Target {
                    place,
                    partition: None,
                    looks: Vec::new(),
                };
                (side, self.find(target, Role::Tail))
            }
        };
        let note = self.create_note(looks, lines);
        let (tail, head) = match side {
            Side::Left | Side::Top => (note, subject),
            Side::Right | Side::Bottom => (subject, note),
        };
        self.links.push(Link {
            kind: LinkKind::Note,
            line: NOTE_LINE,
            length: match side {
                Side::Left | Side::Right => 1,
                Side::Top | Side::Bottom => 2,
            },
            ..Link::new(end_at(tail), end_at(head), 0)
        });
        Ok(())
    }

    fn annotate_link(&mut self, lines: Vec<String>) -> Outcome<()> {
        let is_arrow = |link: &&mut Link| link.kind == LinkKind::Plain;
        let link = self.links.iter_mut().rev().find(is_arrow);
        link.ok_or("a note without a link")?.note = Some(LinkNote {
            lines,
            colors: Vec::new(),
            side: Side::Bottom,
        });
        Ok(())
    }

    fn create_note(&mut self, looks: Vec<Look>, lines: Vec<String>) -> usize {
        let name = format!("[note {}]", self.entities.len());
        let index = self.create(name, Kind::Note, self.open.last().copied());
        self.entities[index].body = lines;
        self.wear(index, looks);
        index
    }
}

/// `=1` is a condition here and no heading.
fn escape_heading(label: &str) -> String {
    match label.trim_start().starts_with('=') {
        true => format!(" {}", label.trim_start()),
        false => label.to_owned(),
    }
}

fn end_at(entity: usize) -> End {
    End {
        entity,
        ..End::default()
    }
}

impl Model {
    /// Whether the diagram has a point, bar or diamond, which only activities have.
    pub fn has_flow_marks(&self) -> bool {
        let marks = [Kind::Start, Kind::End, Kind::Bar, Kind::Choice];
        let mut kinds = self.diagram.entities.iter().map(|entity| entity.kind);
        kinds.any(|kind| marks.contains(&kind))
    }
}
