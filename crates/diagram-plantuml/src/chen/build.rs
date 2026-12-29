//! Puts the statements of a Chen diagram together.
//! Based on PlantUML MIT ChenEerDiagram and others. Copyright 2009-2024 Arnaud Roques.
use super::syntax::{Declaration, Flow, Kind, Middle, Relation, Statement, Target, Weight};
use std::collections::HashMap;

/// How deep attributes may be made of attributes.
const DEEPEST: usize = 64;
/// Every attribute repeats the names of its owners.
const LONGEST_NAME: usize = 4096;

pub(super) struct Node {
    /// Attributes are called `owner/name`.
    pub name: String,
    pub display: String,
    pub kind: Kind,
    pub stereotypes: Vec<String>,
    pub color: Option<String>,
    pub owner: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    Nothing,
    Cardinality(String),
    /// Open towards the start of the line.
    Superset,
    Subset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Ownership,
    Association,
    Subclass,
}

pub(super) struct Link {
    pub role: Role,
    pub ends: (usize, usize),
    pub weight: Weight,
    pub mark: Mark,
    /// How many ranks it spans at least.
    pub length: u32,
    pub color: Option<String>,
}

pub(super) struct Diagram {
    pub flow: Flow,
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
}

pub(super) struct Builder {
    diagram: Diagram,
    names: HashMap<String, usize>,
    owners: Vec<usize>,
}

impl Builder {
    pub fn new() -> Self {
        Self {
            diagram: Diagram {
                flow: Flow::Down,
                nodes: Vec::new(),
                links: Vec::new(),
            },
            names: HashMap::new(),
            owners: Vec::new(),
        }
    }

    pub fn finish(self) -> Diagram {
        self.diagram
    }

    pub fn apply(&mut self, statement: Statement<'_>) -> Result<(), String> {
        match statement {
            Statement::Flow(flow) => self.diagram.flow = flow,
            Statement::Open(_) if self.owners.len() >= DEEPEST => {
                return Err(format!("more than {DEEPEST} levels"));
            }
            Statement::Open(declaration) => {
                let node = self.declare(declaration)?;
                self.owners.push(node);
            }
            Statement::Attribute(declaration) => {
                self.declare(declaration)?;
            }
            Statement::Relation(relation) => self.relate(&relation)?,
            Statement::Close => {
                self.owners.pop().ok_or("nothing is open")?;
            }
        }
        Ok(())
    }

    fn declare(&mut self, declaration: Declaration<'_>) -> Result<usize, String> {
        match declaration.kind {
            Kind::Attribute => self.declare_attribute(declaration),
            _ => Ok(self.declare_element(declaration)),
        }
    }

    /// An element that is there already is opened again.
    fn declare_element(&mut self, declaration: Declaration<'_>) -> usize {
        let name = declaration.name.code.to_owned();
        match self.names.get(&name) {
            Some(node) => *node,
            None => self.add_node(name, declaration, None),
        }
    }

    fn declare_attribute(&mut self, declaration: Declaration<'_>) -> Result<usize, String> {
        let code = declaration.name.code;
        let owner = *self
            .owners
            .last()
            .ok_or("an attribute stands inside an entity, a relationship or an attribute")?;
        let name = format!("{}/{code}", self.diagram.nodes[owner].name);
        if name.len() > LONGEST_NAME {
            let size = name.len();
            return Err(format!("a name of {size} bytes with its owners"));
        }
        if self.names.contains_key(&name) {
            return Err(format!("the attribute {code:?} is there already"));
        }
        let node = self.add_node(name, declaration, Some(owner));
        self.diagram.links.push(Link {
            role: Role::Ownership,
            ends: (node, owner),
            weight: Weight::Plain,
            mark: Mark::Nothing,
            length: 1,
            color: declaration.color.map(str::to_owned),
        });
        Ok(node)
    }

    fn add_node(
        &mut self,
        name: String,
        declaration: Declaration<'_>,
        owner: Option<usize>,
    ) -> usize {
        let node = self.diagram.nodes.len();
        let display = declaration.name.display.unwrap_or(declaration.name.code);
        let stereotypes = declaration.stereotypes.unwrap_or_default();
        self.names.insert(name.clone(), node);
        self.diagram.nodes.push(Node {
            name,
            display: display.to_owned(),
            kind: declaration.kind,
            stereotypes: split_stereotypes(stereotypes),
            color: declaration.color.map(str::to_owned),
            owner,
        });
        node
    }

    fn relate(&mut self, relation: &Relation<'_>) -> Result<(), String> {
        let from = self.find(relation.from)?;
        match &relation.to {
            Target::One(to) => {
                let to = self.find(to)?;
                let mark = match relation.tie.middle {
                    Middle::Nothing => Mark::Nothing,
                    Middle::Cardinality(text) => Mark::Cardinality(text.to_owned()),
                    Middle::Superset => Mark::Superset,
                    Middle::Subset => Mark::Subset,
                };
                let role = match mark {
                    Mark::Superset | Mark::Subset => Role::Subclass,
                    _ => Role::Association,
                };
                self.link(relation, (from, to), (role, mark, 2));
                Ok(())
            }
            Target::Several(symbol, subclasses) => {
                self.divide(relation, from, (symbol, subclasses))
            }
        }
    }

    /// Puts a circle between a class and its subclasses.
    fn divide(
        &mut self,
        relation: &Relation<'_>,
        from: usize,
        (symbol, subclasses): (&str, &[&str]),
    ) -> Result<(), String> {
        if relation.tie.middle != Middle::Superset {
            return Err("subclasses follow ->- or =>=".into());
        }
        if !matches!(symbol, "d" | "o" | "U") {
            return Err(format!("{symbol:?} is none of d, o and U"));
        }
        let subclasses = subclasses
            .iter()
            .map(|name| self.find(name))
            .collect::<Result<Vec<_>, _>>()?;
        let circle = self.diagram.nodes.len();
        self.diagram.nodes.push(Node {
            name: format!("{}/{symbol}{circle}", relation.from),
            display: symbol.to_owned(),
            kind: Kind::Circle,
            stereotypes: Vec::new(),
            color: None,
            owner: None,
        });
        let is_union = symbol == "U";
        let mark = |shown: bool| if shown { Mark::Superset } else { Mark::Nothing };
        self.link(
            relation,
            (from, circle),
            (Role::Subclass, mark(is_union), 1),
        );
        for subclass in subclasses {
            self.diagram.links.push(Link {
                role: Role::Subclass,
                ends: (circle, subclass),
                weight: Weight::Plain,
                mark: mark(!is_union),
                length: 2,
                color: relation.color.map(str::to_owned),
            });
        }
        Ok(())
    }

    fn link(
        &mut self,
        relation: &Relation<'_>,
        ends: (usize, usize),
        (role, mark, length): (Role, Mark, u32),
    ) {
        self.diagram.links.push(Link {
            role,
            ends,
            weight: relation.tie.weight,
            mark,
            length,
            color: relation.color.map(str::to_owned),
        });
    }

    fn find(&self, name: &str) -> Result<usize, String> {
        let node = self.names.get(name).copied();
        node.ok_or_else(|| format!("no entity {name:?}"))
    }
}

fn split_stereotypes(text: &str) -> Vec<String> {
    let parts = text.split("<<").filter_map(|part| part.split_once(">>"));
    parts.map(|(name, _)| name.trim().to_owned()).collect()
}
