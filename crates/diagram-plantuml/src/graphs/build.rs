//! Puts the statements of a diagram together. Defaults follow PlantUML MIT's commands and diagram classes.
//! Copyright 2009-2024 Arnaud Roques.
mod couple;
mod declare;
mod finish;
mod note;
pub(super) mod relate;
mod square;

pub(super) use finish::pack_groups;

use super::{
    Labels,
    model::{Diagram, Entity, Family, Form, Kind, Link, Origin, Presence},
    names::{Names, naming_group},
    reader::{Item, Problem, Script},
    syntax::{
        Attribute, Declaration, Ending, Flow, Keyword, Name, Point, Pseudo, Quoting, Stacking,
        Statement, Subject,
    },
};
use crate::{
    RenderError,
    budget::{Budget, bound},
    parser::error::{FailureKind, ParseFailure},
};
use std::collections::HashMap;

type Outcome<T> = Result<T, ParseFailure>;

/// Builds the diagram; statements that make no sense in it become problems.
pub(super) fn build(
    (script, labels): (&Script<'_>, Labels),
    budget: &mut Budget,
) -> Result<(Diagram, Vec<Problem>), RenderError> {
    let family = find_family(&script.items);
    let mut builder = Builder {
        labels,
        ..Builder::new(family, budget)
    };
    let mut problems = Vec::new();
    for pass in passes_of(builder.diagram.family) {
        builder.start(*pass);
        for (index, item) in script.items.iter().enumerate() {
            if let Err(failure) = builder.visit((index, item), *pass) {
                problems.push(Problem {
                    line: item.line,
                    message: explain(failure)?,
                });
            }
        }
    }
    problems.sort_by_key(|problem| problem.line);
    Ok((builder.finish()?, problems))
}

/// States are read three times, as PlantUML does it, which decides the order of the elements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    /// Everything at once.
    Only,
    Elements,
    Links,
    Notes,
}

fn passes_of(family: Family) -> &'static [Pass] {
    match family {
        Family::State => &[Pass::Elements, Pass::Links, Pass::Notes],
        _ => &[Pass::Only],
    }
}

/// The pass that reads a statement for the first time.
fn pass_of(statement: &Statement<'_>) -> Pass {
    match statement {
        Statement::Relation(_) => Pass::Links,
        Statement::Note(note) => match note.subject {
            Subject::Link(_) => Pass::Links,
            Subject::Named(_) => Pass::Elements,
            Subject::Last(_) | Subject::Of(..) => Pass::Notes,
        },
        _ => Pass::Elements,
    }
}

fn explain(failure: ParseFailure) -> Result<String, RenderError> {
    match failure.kind {
        FailureKind::Terminal(error) => Err(error),
        FailureKind::Syntax(detail) | FailureKind::Unsupported(detail) => Ok(detail.into_owned()),
    }
}

fn refuse<T>(message: impl Into<String>) -> Outcome<T> {
    Err(ParseFailure::owned_syntax(0..0, message.into()))
}

/// What the statements have in common decides what plain names mean.
fn find_family(items: &[Item<'_>]) -> Family {
    // `allowmixing` puts states among classes.
    let is_mixed = items
        .iter()
        .any(|item| item.statement == Statement::Nothing);
    if !is_mixed && items.iter().any(|item| is_of_state(&item.statement)) {
        return Family::State;
    }
    let has_class = items.iter().any(|item| is_of_class(&item.statement));
    let has_symbol = items.iter().any(|item| is_of_description(&item.statement));
    if has_symbol && !has_class && !is_mixed {
        return Family::Description;
    }
    Family::Class
}

fn is_of_state(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::Declaration(declaration) => declaration.keyword == Some(Keyword::State),
        Statement::Relation(relation) => relation
            .before
            .iter()
            .chain(&relation.after)
            .any(|point| matches!(point, Point::Pseudo(_) | Point::Inner(..))),
        _ => false,
    }
}

fn is_of_class(statement: &Statement<'_>) -> bool {
    let Statement::Declaration(declaration) = statement else {
        return false;
    };
    let is_open = declaration.ending != Ending::None;
    declaration.keyword.is_some_and(|keyword| match keyword {
        Keyword::Interface | Keyword::Entity => is_open,
        Keyword::Json => false,
        Keyword::Diamond => true,
        _ => keyword.has_members(),
    })
}

fn is_of_description(statement: &Statement<'_>) -> bool {
    let is_symbol = |name: &Name<'_>| {
        matches!(
            name.quoting,
            Quoting::Component
                | Quoting::Usecase
                | Quoting::BusinessUsecase
                | Quoting::Actor
                | Quoting::BusinessActor
        ) && !(name.quoting == Quoting::Usecase && name.text.contains(','))
    };
    match statement {
        Statement::Declaration(declaration) => {
            let is_container = declaration.ending == Ending::Open;
            declaration.names().any(|name| is_symbol(&name))
                || declaration
                    .keyword
                    .is_some_and(|keyword| is_description_word(keyword) && !is_container)
        }
        Statement::Relation(relation) => {
            let first = relation.before.first();
            let ends = first.into_iter().chain(relation.after.last());
            ends.into_iter()
                .any(|point| matches!(point, Point::Name(name) if is_symbol(name)))
        }
        _ => false,
    }
}

fn is_description_word(keyword: Keyword) -> bool {
    !keyword.has_members()
        && !matches!(
            keyword,
            Keyword::Circle
                | Keyword::Diamond
                | Keyword::Package
                | Keyword::Namespace
                | Keyword::Together
        )
}

pub(super) struct Builder<'b> {
    budget: &'b mut Budget,
    diagram: Diagram,
    names: Names,
    /// The groups that are open, outermost first.
    open: Vec<usize>,
    last: Option<usize>,
    last_link: Option<usize>,
    unnamed: usize,
    labels: Labels,
    /// The elements that the declarations of the script made, by the places of these.
    declared: HashMap<usize, usize>,
    /// The associations that classes describe.
    associations: Vec<couple::Association>,
    /// How many regions of a group are over.
    passed: HashMap<Option<usize>, usize>,
}

impl<'b> Builder<'b> {
    fn new(family: Family, budget: &'b mut Budget) -> Self {
        Self {
            budget,
            diagram: Diagram {
                family,
                flow: Flow::Down,
                entities: Vec::new(),
                links: Vec::new(),
                regions: Vec::new(),
            },
            names: Names::new(match family {
                Family::Description => None,
                _ => Some("."),
            }),
            open: Vec::new(),
            last: None,
            last_link: None,
            unnamed: 0,
            labels: Labels::BesideLines,
            declared: HashMap::new(),
            associations: Vec::new(),
            passed: HashMap::new(),
        }
    }

    fn start(&mut self, pass: Pass) {
        if pass != Pass::Only {
            self.open.clear();
            self.passed.clear();
        }
    }

    fn visit(&mut self, (index, item): (usize, &Item<'_>), pass: Pass) -> Outcome<()> {
        let is_first = pass == Pass::Only || pass == pass_of(&item.statement);
        match &item.statement {
            Statement::Declaration(declaration) if is_first => {
                self.add(item)?;
                let entity = match self.opens_group(declaration) {
                    true => self.group(),
                    false => self.last,
                };
                self.declared.extend(entity.map(|entity| (index, entity)));
                Ok(())
            }
            Statement::Declaration(declaration) => {
                self.revisit(declaration, index);
                Ok(())
            }
            Statement::Close | Statement::Region(_) if !is_first => {
                // The first pass has told what is wrong with it.
                self.close_again(&item.statement);
                Ok(())
            }
            _ if is_first => self.add(item),
            _ => Ok(()),
        }
    }

    /// Goes into the group of a declaration again.
    fn revisit(&mut self, declaration: &Declaration<'_>, index: usize) {
        let Some(entity) = self.declared.get(&index).copied() else {
            return;
        };
        if self.opens_group(declaration) {
            self.open.push(entity);
        } else {
            self.last = Some(entity);
        }
    }

    fn close_again(&mut self, statement: &Statement<'_>) {
        if *statement != Statement::Close {
            *self.passed.entry(self.group()).or_default() += 1;
        } else if let Some(group) = self.open.pop() {
            self.last = Some(group);
        }
    }

    fn add(&mut self, item: &Item<'_>) -> Outcome<()> {
        self.budget.charge(1)?;
        match &item.statement {
            Statement::Declaration(declaration) => self.declare(declaration, item),
            Statement::Close => self.close(),
            Statement::Relation(relation) => self.relate(relation, item.line),
            Statement::Member(name, text) => self.add_member(*name, text, item.line),
            Statement::Restyle(name, attributes) => self.restyle(*name, attributes, item.line),
            Statement::Note(note) => self.annotate(note, item),
            Statement::Region(stacking) => self.split(*stacking),
            Statement::Link(name, address) => self.link(*name, address),
            Statement::Flow(flow) => {
                self.diagram.flow = *flow;
                Ok(())
            }
            Statement::Separator(separator) => {
                self.names.set_separator(separator);
                Ok(())
            }
            Statement::Visibility(..) | Statement::Nothing => Ok(()),
        }
    }

    fn group(&self) -> Option<usize> {
        self.open.last().copied()
    }

    fn naming_group(&self) -> Option<usize> {
        naming_group(&self.diagram.entities, self.group())
    }

    fn close(&mut self) -> Outcome<()> {
        match self.open.pop() {
            Some(group) => {
                self.last = Some(group);
                Ok(())
            }
            None => refuse("a closing brace without an open group"),
        }
    }

    /// Starts the next concurrent region.
    fn split(&mut self, stacking: Stacking) -> Outcome<()> {
        if self.diagram.family != Family::State {
            return refuse("only states have concurrent regions");
        }
        *self.passed.entry(self.group()).or_default() += 1;
        match self.group() {
            Some(group) => self.diagram.entities[group].regions.push(stacking),
            None => self.diagram.regions.push(stacking),
        }
        Ok(())
    }

    fn link(&mut self, name: Name<'_>, address: &str) -> Outcome<()> {
        match self.names.find(self.naming_group(), name.text) {
            Some(entity) => {
                self.diagram.entities[entity].hyperlink = Some(address.to_owned());
                Ok(())
            }
            None => refuse(format!("a link for the unknown element {:?}", name.text)),
        }
    }

    /// Creates an element in the open group.
    fn create(&mut self, name: &str, kind: Kind, line: usize) -> Outcome<usize> {
        let address = self.names.locate(self.naming_group(), name);
        let mut group = address.group;
        let group_kind = match self.diagram.family {
            Family::State => Kind::State,
            _ => Kind::Symbol(Keyword::Package),
        };
        for part in &address.path {
            group = Some(self.create_in(group, part, (group_kind, line))?);
            self.diagram.entities[group.unwrap_or_default()].form = Form::Group;
        }
        if group == self.naming_group() {
            // Together is no part of a name but holds its members.
            group = self.group();
        }
        let entity = self.create_in(group, &address.name, (kind, line))?;
        self.last = Some(entity);
        Ok(entity)
    }

    fn create_in(
        &mut self,
        parent: Option<usize>,
        name: &str,
        (kind, line): (Kind, usize),
    ) -> Outcome<usize> {
        self.budget.item()?;
        let depth = parent.map_or(1, |parent| self.diagram.entities[parent].depth + 1);
        bound("nesting depth", depth, self.budget.limits.nesting_depth)?;
        let naming = naming_group(&self.diagram.entities, parent);
        let full_name = self.full_name(naming, name);
        self.budget.text(full_name.len())?;
        let entity = Entity {
            serial: self.diagram.entities.len(),
            name: full_name,
            short_name: name.to_owned(),
            parent,
            depth,
            region: self.region_in(parent),
            regions: Vec::new(),
            kind,
            form: Form::Leaf,
            presence: Presence::Shown,
            origin: Origin::Mentioned,
            title: name.to_owned(),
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
            line,
        };
        if let Some(parent) = parent {
            self.diagram.entities[parent].form = Form::Group;
        }
        let index = self.diagram.entities.len();
        self.diagram.entities.push(entity);
        self.names.insert(naming, name, index);
        Ok(index)
    }

    fn region_in(&self, parent: Option<usize>) -> usize {
        self.passed.get(&parent).copied().unwrap_or(0)
    }

    fn full_name(&self, group: Option<usize>, name: &str) -> String {
        match (group, self.names.separator()) {
            (Some(group), Some(separator)) => {
                format!("{}{separator}{name}", self.diagram.entities[group].name)
            }
            _ => name.to_owned(),
        }
    }

    /// The element a name means, created when it is new.
    fn mention(&mut self, name: Name<'_>, line: usize) -> Outcome<usize> {
        if let Some(found) = self.names.find(self.naming_group(), name.text) {
            return Ok(found);
        }
        let kind = kind_of_quoting(name.quoting).unwrap_or(self.default_kind());
        self.create(name.text, kind, line)
    }

    fn default_kind(&self) -> Kind {
        match self.diagram.family {
            Family::Class => Kind::Class(Keyword::Class),
            Family::Description => Kind::Unknown,
            Family::State => Kind::State,
            Family::Activity => Kind::Activity,
        }
    }

    /// A start, end or history point: one of each kind for every group.
    fn mention_pseudo(&mut self, group: Option<usize>, kind: Kind, line: usize) -> Outcome<usize> {
        let region = if group == self.group() {
            self.region_in(group)
        } else {
            0
        };
        let name = match region {
            0 => format!("[{kind:?}]"),
            _ => format!("[{kind:?} {region}]"),
        };
        if let Some(found) = self.names.child(group, &name) {
            return Ok(found);
        }
        let created = self.create_in(group, &name, (kind, line))?;
        self.diagram.entities[created].title = String::new();
        self.diagram.entities[created].region = region;
        Ok(created)
    }

    fn new_name(&mut self, prefix: &str) -> String {
        self.unnamed += 1;
        format!("[{prefix} {}]", self.unnamed)
    }

    fn add_link(&mut self, link: Link) -> Outcome<usize> {
        self.budget.item()?;
        self.diagram.links.push(link);
        Ok(self.diagram.links.len() - 1)
    }
}

/// What brackets around a name say about it.
fn kind_of_quoting(quoting: Quoting) -> Option<Kind> {
    match quoting {
        Quoting::Plain | Quoting::Quoted => None,
        Quoting::Component => Some(Kind::Symbol(Keyword::Component)),
        Quoting::Usecase => Some(Kind::Symbol(Keyword::Usecase)),
        Quoting::BusinessUsecase => Some(Kind::Symbol(Keyword::BusinessUsecase)),
        Quoting::Actor => Some(Kind::Symbol(Keyword::Actor)),
        Quoting::BusinessActor => Some(Kind::Symbol(Keyword::BusinessActor)),
        Quoting::Interface => Some(Kind::Symbol(Keyword::Circle)),
        Quoting::Bar => Some(Kind::Bar),
    }
}

fn kind_of_history(pseudo: Pseudo) -> Kind {
    match pseudo {
        Pseudo::DeepHistory => Kind::DeepHistory,
        Pseudo::History | Pseudo::Circle => Kind::History,
    }
}

impl Entity {
    /// Adds what stands behind the name of an element.
    fn apply(&mut self, attributes: &[Attribute<'_>]) {
        let mut names_parent = false;
        for attribute in attributes {
            match attribute {
                Attribute::Stereotype(text) => self.stereotypes.push((*text).to_owned()),
                Attribute::Tag(tag) => self.tags.push((*tag).to_owned()),
                Attribute::Link(address) => self.hyperlink = Some((*address).to_owned()),
                Attribute::Color(color) => self.colors.push((*color).to_owned()),
                Attribute::Outline(outline) => self.outlines.push((*outline).to_owned()),
                Attribute::Generic(generic) if !names_parent => {
                    self.generic = Some((*generic).to_owned())
                }
                _ => {}
            }
            names_parent = matches!(attribute, Attribute::Extends(_) | Attribute::Implements(_));
        }
    }
}

#[cfg(test)]
mod tests;
