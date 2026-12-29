//! Declarations of elements and groups.
use super::{Builder, Outcome, kind_of_quoting, refuse};
use crate::graphs::{
    model::{End, Entity, Family, Form, Kind, Link, Origin},
    reader::Item,
    syntax::{Attribute, Declaration, Ending, Head, Keyword, Line, Name, Quoting},
};

/// Names of a declaration told apart: what others call the element, and what it shows.
struct Naming<'s> {
    code: Name<'s>,
    title: Option<Name<'s>>,
}

impl<'s> Naming<'s> {
    fn read(declaration: &Declaration<'s>) -> Option<Self> {
        let mut names = declaration.names();
        let first = names.next();
        let second = names.next();
        let (first, second) = match declaration.alias() {
            Some(alias) if first.is_none() => (alias, None),
            Some(alias) => (first?, Some(alias)),
            None => {
                return Some(Self {
                    code: first?,
                    title: second,
                });
            }
        };
        let is_title = |name: Name<'_>| name.quoting != Quoting::Plain;
        match second {
            Some(alias) if is_title(alias) && !is_title(first) => Some(Self {
                code: first,
                title: Some(alias),
            }),
            Some(alias) => Some(Self {
                code: alias,
                title: Some(first),
            }),
            None => Some(Self {
                code: first,
                title: None,
            }),
        }
    }

    fn quoting_kind(&self) -> Option<Kind> {
        self.title
            .and_then(|title| kind_of_quoting(title.quoting))
            .or_else(|| kind_of_quoting(self.code.quoting))
    }
}

impl Entity {
    fn set_title(&mut self, title: &str) {
        let parts = split_generic(title).filter(|_| matches!(self.kind, Kind::Class(_)));
        if let Some((title, generic)) = parts {
            self.title = title.to_owned();
            self.generic = Some(generic.to_owned());
            return;
        }
        self.title = title.to_owned();
    }
}

/// Splits `name<parameters>`.
fn split_generic(title: &str) -> Option<(&str, &str)> {
    let inside = title.strip_suffix('>')?;
    let mut depth = 1;
    let start = inside.rfind(|ch| {
        depth += match ch {
            '>' => 1,
            '<' => -1,
            _ => 0,
        };
        depth == 0
    })?;
    let generic = &inside[start + 1..];
    let is_generic =
        start > 0 && generic.chars().count() > 1 && !generic.starts_with(['<', '>', '/']);
    is_generic.then_some((&title[..start], generic))
}

/// The lines without the indentation of the first one; those of objects without any space around them.
fn shift_lines(lines: &[&str], kind: &Kind) -> Vec<String> {
    let is_space = |ch: &char| matches!(ch, ' ' | '\t');
    if *kind == Kind::Object {
        let lines = lines.iter().map(|line| line.trim());
        return lines
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect();
    }
    let indentation = lines
        .first()
        .map_or(0, |line| line.chars().take_while(is_space).count());
    let shift = |line: &&str| {
        let spaces = line.chars().take_while(is_space).count();
        line[spaces.min(indentation)..].to_owned()
    };
    lines.iter().map(shift).collect()
}

impl Builder<'_> {
    pub(super) fn declare(
        &mut self,
        declaration: &Declaration<'_>,
        item: &Item<'_>,
    ) -> Outcome<()> {
        let is_group = self.opens_group(declaration);
        let kind = self.kind_of(declaration, &item.body);
        let entity = match Naming::read(declaration) {
            Some(naming) => self.declare_named(&naming, kind, item.line)?,
            None if is_group || kind == Kind::Symbol(Keyword::Archimate) => {
                let name = self.new_name("group");
                let entity = self.create(&name, kind, item.line)?;
                self.diagram.entities[entity].title = String::new();
                entity
            }
            None => return refuse("a declaration without a name"),
        };
        self.describe(entity, declaration, item);
        self.extend(entity, declaration, item.line)?;
        if kind == Kind::Map {
            self.link_rows(entity, item)?;
        }
        if is_group {
            self.diagram.entities[entity].form = Form::Group;
            self.open.push(entity);
        } else {
            self.last = Some(entity);
        }
        Ok(())
    }

    pub(super) fn opens_group(&self, declaration: &Declaration<'_>) -> bool {
        let has_members = declaration.keyword.is_some_and(Keyword::has_members);
        declaration.ending == Ending::Open && !has_members
    }

    fn declare_named(&mut self, naming: &Naming<'_>, kind: Kind, line: usize) -> Outcome<usize> {
        let name = naming.code.text;
        let entity = match self.find_declared(name) {
            Some(entity) => {
                self.adopt(entity);
                self.diagram.entities[entity].kind = kind;
                entity
            }
            None => self.create(name, kind, line)?,
        };
        self.diagram.entities[entity].origin = Origin::Declared;
        if let Some(title) = naming.title {
            self.diagram.entities[entity].set_title(title.text);
        } else if self.diagram.entities[entity].kind == Kind::Map {
            // Maps show the packages in their names.
            self.diagram.entities[entity].title = name.to_owned();
        }
        Ok(entity)
    }

    /// The element that a declaration of `name` completes.
    fn find_declared(&self, name: &str) -> Option<usize> {
        let group = self.naming_group();
        if self.diagram.family == Family::State {
            // A state stays where it was first mentioned, but a group may hold a state of its own name.
            return self
                .names
                .find(group, name)
                .filter(|found| Some(*found) != group);
        }
        let address = self.names.locate(group, name);
        address
            .path
            .is_empty()
            .then(|| self.names.child(address.group, &address.name))
            .flatten()
    }

    /// An element that was only mentioned outside moves to the group that declares it.
    fn adopt(&mut self, entity: usize) {
        let group = self.group();
        if self.diagram.family == Family::State {
            return;
        }
        let moved = &self.diagram.entities[entity];
        if moved.origin == Origin::Declared || moved.form == Form::Group || group.is_none() {
            return;
        }
        let region = self.region_in(group);
        let depth = group.map_or(1, |group| self.diagram.entities[group].depth + 1);
        let moved = &mut self.diagram.entities[entity];
        moved.parent = group;
        moved.region = region;
        moved.depth = depth;
    }

    fn kind_of(&self, declaration: &Declaration<'_>, body: &[&str]) -> Kind {
        let quoted = Naming::read(declaration).and_then(|naming| naming.quoting_kind());
        let Some(keyword) = declaration.keyword else {
            return quoted.unwrap_or(self.default_kind());
        };
        let kind = match (kind_of_keyword(keyword, self.diagram.family), quoted) {
            (
                Kind::Symbol(Keyword::BusinessUsecase | Keyword::BusinessActor),
                Some(Kind::Symbol(_)),
            ) => kind_of_keyword(keyword, self.diagram.family),
            // Brackets, colons and the like say more than the word before them.
            (Kind::Symbol(_), Some(Kind::Symbol(quoted))) if declaration.ending != Ending::Open => {
                Kind::Symbol(quoted)
            }
            (kind, _) => kind,
        };
        // Only class diagrams have packages shaped by a stereotype.
        let keeps_shape = self.diagram.family == Family::Description && kind != Kind::State;
        let special = declaration
            .attributes
            .iter()
            .find_map(|attribute| match attribute {
                Attribute::Stereotype(text) if !keeps_shape => kind_of_stereotype(text, kind),
                _ => None,
            });
        match special {
            Some(kind) => kind,
            None if kind == Kind::Symbol(Keyword::Entity) && !body.is_empty() => {
                Kind::Class(Keyword::Entity)
            }
            None => kind,
        }
    }

    fn describe(&mut self, index: usize, declaration: &Declaration<'_>, item: &Item<'_>) {
        let entity = &mut self.diagram.entities[index];
        entity.line = item.line;
        entity.visibility = declaration.visibility.or(entity.visibility);
        if declaration
            .attributes
            .iter()
            .any(|attribute| matches!(attribute, Attribute::Stereotype(_)))
        {
            entity.stereotypes.clear();
        }
        entity.apply(&declaration.attributes);
        match declaration.ending {
            Ending::Bracket(_) | Ending::Quote(_) => {
                entity.title = shift_lines(&item.body, &entity.kind).join("\n")
            }
            _ => entity.body.extend(shift_lines(&item.body, &entity.kind)),
        }
        if let Some(text) = declaration.text() {
            entity.body.push(text.to_owned());
        }
        let shaping: &[Keyword] = match self.diagram.family {
            Family::Description => &[Keyword::State],
            _ => &[Keyword::Package, Keyword::Namespace, Keyword::State],
        };
        if declaration
            .keyword
            .is_some_and(|keyword| shaping.contains(&keyword))
        {
            entity.drop_shape_stereotypes();
        }
    }

    /// Links to the classes after `extends` and `implements`.
    fn extend(&mut self, child: usize, declaration: &Declaration<'_>, line: usize) -> Outcome<()> {
        for attribute in &declaration.attributes {
            match attribute {
                Attribute::Extends(name) => {
                    self.inherit(child, (*name, declaration.keyword), line)?
                }
                Attribute::Implements(name) => {
                    self.inherit(child, (*name, Some(Keyword::Interface)), line)?
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn inherit(
        &mut self,
        child: usize,
        (name, keyword): (Name<'_>, Option<Keyword>),
        line: usize,
    ) -> Outcome<()> {
        let is_interface = keyword == Some(Keyword::Interface);
        let kind = Kind::Class(if is_interface {
            Keyword::Interface
        } else {
            Keyword::Class
        });
        let parent = match self.names.find(self.naming_group(), name.text) {
            Some(found) => found,
            None => self.create(name.text, kind, line)?,
        };
        let is_dashed =
            is_interface && self.diagram.entities[child].kind != Kind::Class(Keyword::Interface);
        let end = |entity| End {
            entity,
            ..End::default()
        };
        self.add_link(Link {
            tail_mark: Head::Extends,
            line: if is_dashed { Line::Dashed } else { Line::Solid },
            ..Link::new(end(parent), end(child), line)
        })?;
        Ok(())
    }

    pub(super) fn add_member(&mut self, name: Name<'_>, text: &str, line: usize) -> Outcome<()> {
        if self.diagram.family == Family::Description && self.names.find(None, name.text).is_none()
        {
            return refuse(format!(
                "a description of the unknown element {:?}",
                name.text
            ));
        }
        let whole = (name, text.to_owned());
        let (name, text) = match name.text.split_once("::") {
            // The code of a state has no colons, so `A::entry: go()` describes `A`.
            Some((state, rest)) if self.diagram.family == Family::State && !state.is_empty() => (
                Name {
                    text: state,
                    ..name
                },
                format!(":{rest}: {text}"),
            ),
            _ => whole,
        };
        let entity = self.mention(name, line)?;
        self.diagram.entities[entity].body.push(text);
        Ok(())
    }

    pub(super) fn restyle(
        &mut self,
        name: Name<'_>,
        attributes: &[Attribute<'_>],
        line: usize,
    ) -> Outcome<()> {
        let entity = self.mention(name, line)?;
        self.diagram.entities[entity].apply(attributes);
        Ok(())
    }
}

fn kind_of_keyword(keyword: Keyword, family: Family) -> Kind {
    let is_description = family == Family::Description;
    match keyword {
        Keyword::Interface if is_description => Kind::Symbol(Keyword::Circle),
        Keyword::Entity if is_description => Kind::Symbol(Keyword::Entity),
        Keyword::Object => Kind::Object,
        Keyword::Map => Kind::Map,
        Keyword::Json => Kind::Json,
        Keyword::Diamond => Kind::Choice,
        Keyword::State => Kind::State,
        Keyword::Frame if family == Family::State => Kind::Symbol(Keyword::Frame),
        Keyword::Together => Kind::Together,
        _ if keyword.is_class() => Kind::Class(keyword),
        _ => Kind::Symbol(keyword),
    }
}

/// Stereotypes that stand for a shape: `state x <<fork>>`, `package p <<Database>>`.
fn kind_of_stereotype(text: &str, kind: Kind) -> Option<Kind> {
    let word = text.trim().to_ascii_lowercase();
    match kind {
        Kind::State => Some(match word.as_str() {
            "fork" | "join" => Kind::Bar,
            "choice" => Kind::Choice,
            "start" => Kind::Start,
            "end" => Kind::End,
            "history" => Kind::History,
            "history*" => Kind::DeepHistory,
            "entrypoint" => Kind::EntryPoint,
            "exitpoint" => Kind::ExitPoint,
            "inputpin" => Kind::Pin,
            "outputpin" => Kind::OutputPin,
            "expansioninput" => Kind::Expansion,
            "expansionoutput" => Kind::ExpansionOutput,
            "sdlreceive" => Kind::SdlReceive,
            _ => return None,
        }),
        Kind::Symbol(Keyword::Package | Keyword::Namespace) => match word.as_str() {
            "package" | "node" | "rectangle" | "folder" | "frame" | "cloud" | "database"
            | "card" | "storage" | "artifact" | "component" | "hexagon" | "stack" | "queue"
            | "file" => Keyword::find(&word).map(Kind::Symbol),
            _ => None,
        },
        _ => None,
    }
}

impl Entity {
    fn drop_shape_stereotypes(&mut self) {
        let is_shape = |text: &String| {
            [Kind::State, Kind::Symbol(Keyword::Package)]
                .iter()
                .any(|kind| kind_of_stereotype(text, *kind) == Some(self.kind))
        };
        let kept: Vec<_> = self
            .stereotypes
            .iter()
            .filter(|text| !is_shape(text))
            .cloned()
            .collect();
        self.is_shaped |= kept.len() < self.stereotypes.len();
        self.stereotypes = kept;
    }
}

#[cfg(test)]
mod generic_tests {
    use super::*;

    #[test]
    fn should_part_a_name_from_its_type_parameters() {
        // given
        let titles = [
            "Callable<Integer>",
            "Map<K, List<V>>",
            "<none>",
            "a < b",
            "plain",
        ];
        // when
        let parts = titles.map(split_generic);
        // then
        assert_eq!(
            parts,
            [
                Some(("Callable", "Integer")),
                Some(("Map", "K, List<V>")),
                None,
                None,
                None
            ]
        );
    }
}
