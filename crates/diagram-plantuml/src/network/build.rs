//! Reads the statements of a network diagram. Follows PlantUML MIT nwdiag.NwDiagram and
//! nwdiag.core. Copyright 2009-2024 Arnaud Roques.
use super::syntax::{Attribute, Key, Statement};
use std::collections::HashMap;

/// A bus, or an unseen one that holds servers without a network.
#[derive(Debug, Default)]
pub(super) struct Network {
    pub name: String,
    pub description: Option<String>,
    pub address: Option<String>,
    pub color: Option<String>,
    pub is_visible: bool,
    pub is_wide: bool,
}

#[derive(Debug)]
pub(super) struct Server {
    pub name: String,
    pub description: String,
    pub shape: Option<String>,
    pub color: Option<String>,
    declared_address: Option<String>,
    /// The networks and the addresses there; the server stands below the first.
    pub links: Vec<(usize, String)>,
    pub is_linked_visibly: bool,
    /// Peers share a column.
    pub bar: usize,
}

/// A part of a column, from its first to its last network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Bar(pub Option<(usize, usize)>);

#[derive(Debug, Default)]
pub(super) struct Group {
    pub name: String,
    pub description: Option<String>,
    pub color: Option<String>,
    pub members: Vec<usize>,
}

#[derive(Debug, Default)]
pub(super) struct Diagram {
    pub networks: Vec<Network>,
    pub servers: Vec<Server>,
    pub groups: Vec<Group>,
    pub bars: Vec<Bar>,
    /// The bars in the order in which they take their columns.
    pub order: Vec<usize>,
}

#[derive(Default)]
pub(super) struct Builder {
    diagram: Diagram,
    names: HashMap<String, usize>,
    network: Option<usize>,
    group: Option<usize>,
    grouped: HashMap<usize, usize>,
}

type Outcome = Result<(), String>;

impl Builder {
    pub fn apply(&mut self, statement: Statement<'_>) -> Outcome {
        match statement {
            Statement::Diagram => Ok(()),
            Statement::Network(name) => self.open_network(name.unwrap_or_default()),
            Statement::Group(name) => self.open_group(name.unwrap_or_default()),
            Statement::Close => {
                if self.group.take().is_none() {
                    self.network = None;
                }
                Ok(())
            }
            Statement::Property(attribute) => self.set(attribute),
            Statement::Server(name, attributes) => self.add_server(name, &attributes),
            Statement::Peers(names) => names
                .windows(2)
                .try_for_each(|pair| self.link(pair[0], pair[1])),
        }
    }

    /// Servers that were never linked stand below the first network.
    pub fn finish(mut self) -> Diagram {
        if self.diagram.networks.is_empty() {
            self.create_network("", Network::default());
        }
        for server in 0..self.diagram.servers.len() {
            self.connect_if_alone(server, 0);
            self.place(server);
        }
        self.diagram
    }

    fn create_network(&mut self, name: &str, network: Network) -> usize {
        self.diagram.networks.push(Network {
            name: name.to_owned(),
            ..network
        });
        self.diagram.networks.len() - 1
    }

    fn open_network(&mut self, name: &str) -> Outcome {
        if self.group.is_some() {
            return Err("a network cannot stand in a group".into());
        }
        if self.network.is_some() {
            return Err("a network cannot stand in a network".into());
        }
        if self.diagram.networks.is_empty() && self.diagram.groups.is_empty() {
            self.gather_lone_servers();
        }
        let network = Network {
            is_visible: true,
            ..Network::default()
        };
        self.network = Some(self.create_network(name, network));
        Ok(())
    }

    /// Puts the servers named before the first network above it.
    fn gather_lone_servers(&mut self) {
        let servers = self.diagram.servers.iter().enumerate();
        let alone: Vec<usize> = servers
            .filter(|(_, server)| server.links.is_empty())
            .map(|(index, _)| index)
            .collect();
        if alone.is_empty() {
            return;
        }
        let network = self.create_network("", Network::default());
        for server in alone {
            self.connect_if_alone(server, network);
        }
    }

    fn open_group(&mut self, name: &str) -> Outcome {
        if self.group.is_some() {
            return Err("a group cannot stand in a group".into());
        }
        self.group = Some(self.diagram.groups.len());
        self.diagram.groups.push(Group {
            name: name.to_owned(),
            ..Group::default()
        });
        Ok(())
    }

    fn set(&mut self, (key, value): Attribute<'_>) -> Outcome {
        let value = || Some(value.to_owned());
        if let Some(group) = self.group {
            let group = &mut self.diagram.groups[group];
            match key {
                Key::Color => group.color = value(),
                Key::Description => group.description = value(),
                _ => return Err("a group has no such property".into()),
            }
            return Ok(());
        }
        let network = self.network.ok_or("no network or group is open")?;
        let network = &mut self.diagram.networks[network];
        match key {
            Key::Color => network.color = value(),
            Key::Description => network.description = value(),
            Key::Address => network.address = value(),
            Key::Width => {
                network.is_wide = value().is_some_and(|value| value.eq_ignore_ascii_case("full"))
            }
            _ => return Err("a network has no such property".into()),
        }
        Ok(())
    }

    fn add_server(&mut self, name: &str, attributes: &[Attribute<'_>]) -> Outcome {
        let known = self.names.get(name).copied();
        let server = known.unwrap_or_else(|| self.create_server(name));
        if let Some(group) = self.group {
            if *self.grouped.entry(server).or_insert(group) != group {
                return Err(format!("{name:?} is in another group already"));
            }
            let members = &mut self.diagram.groups[group].members;
            if members.last() != Some(&server) {
                members.push(server);
            }
        }
        let find = |wanted: Key| {
            let found = attributes.iter().rev().find(|(key, _)| *key == wanted);
            found.map(|(_, value)| (*value).to_owned())
        };
        let address = find(Key::Address).unwrap_or_default();
        match self.network {
            Some(network) => {
                self.connect(server, network, address.clone());
                self.place(server);
            }
            None if self.group.is_none() => self.diagram.servers[server].learn(&address),
            None => {}
        }
        let server = &mut self.diagram.servers[server];
        if let Some(description) = find(Key::Description) {
            server.description = description;
        }
        server.color = find(Key::Color).or(server.color.take());
        server.shape = find(Key::Shape).or(server.shape.take());
        server.declared_address = find(Key::Address).or(server.declared_address.take());
        Ok(())
    }

    fn create_server(&mut self, name: &str) -> usize {
        self.diagram.bars.push(Bar(None));
        self.create_server_at(name, self.diagram.bars.len() - 1)
    }

    fn create_server_at(&mut self, name: &str, bar: usize) -> usize {
        let index = self.diagram.servers.len();
        self.names.insert(name.to_owned(), index);
        self.diagram.servers.push(Server {
            name: name.to_owned(),
            description: name.to_owned(),
            shape: None,
            color: None,
            declared_address: None,
            links: Vec::new(),
            is_linked_visibly: true,
            bar,
        });
        index
    }

    fn connect_if_alone(&mut self, server: usize, network: usize) {
        if self.diagram.servers[server].links.is_empty() {
            self.connect(server, network, String::new());
            self.diagram.servers[server].is_linked_visibly =
                self.diagram.networks[network].is_visible;
        }
    }

    fn connect(&mut self, server: usize, network: usize, address: String) {
        let server = &mut self.diagram.servers[server];
        match server.links.iter_mut().find(|(known, _)| *known == network) {
            Some(_) if address.is_empty() => return,
            Some(link) => link.1 = address,
            None => server.links.push((network, address)),
        }
        let Bar(span) = &mut self.diagram.bars[server.bar];
        // The bar ends above a further network.
        let above = network.saturating_sub(1);
        *span = match *span {
            None => Some((network, network)),
            Some(span) if server.links[0].0 == network => Some(span),
            Some((start, end)) => Some((start.min(above), end.max(above))),
        };
    }

    /// Gives the server's bar the next place.
    fn place(&mut self, server: usize) {
        let bar = self.diagram.servers[server].bar;
        if !self.diagram.order.contains(&bar) {
            self.diagram.order.push(bar);
        }
    }

    fn link(&mut self, first: &str, second: &str) -> Outcome {
        let Some(from) = self.names.get(first).copied() else {
            if self.diagram.networks.is_empty() {
                return self.link_network(first, second);
            }
            return Err(format!("no server is called {first:?}"));
        };
        if self.diagram.servers[from].links.is_empty() {
            if self.diagram.networks.is_empty() {
                self.create_network("", Network::default());
            }
            self.connect_if_alone(from, 0);
        }
        let below = self.diagram.servers[from].links[0].0 + 1;
        let is_unseen = |network: &Network| !network.is_visible;
        let network = match self.diagram.networks.get(below).is_some_and(is_unseen) {
            true => below,
            false => self.create_network("", Network::default()),
        };
        match self.names.get(second).copied() {
            Some(to) => {
                if let Some(link) = self.diagram.servers[from].links.first_mut() {
                    link.1.clear();
                }
                let own = self.diagram.servers[from].some_address();
                self.connect(from, network, own);
                let own = self.diagram.servers[to].some_address();
                self.connect(to, network, own);
                self.place(to);
            }
            None => {
                let to = self.create_peer(second, (from, network));
                self.connect(from, network, String::new());
                self.connect(to, network, String::new());
                self.place(to);
            }
        }
        Ok(())
    }

    /// The peer stands below the server, unless another one is there.
    fn create_peer(&mut self, name: &str, (from, network): (usize, usize)) -> usize {
        let bar = self.diagram.servers[from].bar;
        let is_there = |server: &Server| {
            server.bar == bar && server.links.first().is_some_and(|link| link.0 == network)
        };
        if self.diagram.servers.iter().any(is_there) {
            return self.create_server(name);
        }
        self.create_server_at(name, bar)
    }

    /// `a -- b` at the very start makes `a` a network.
    fn link_network(&mut self, name: &str, server: &str) -> Outcome {
        let network = Network {
            is_visible: true,
            ..Network::default()
        };
        let network = self.create_network(name, network);
        let known = self.names.get(server).copied();
        let server = known.unwrap_or_else(|| self.create_server(server));
        self.connect(server, network, String::new());
        self.place(server);
        Ok(())
    }
}

impl Server {
    /// The address belongs to the first network without one.
    fn learn(&mut self, address: &str) {
        let blank = self.links.iter_mut().find(|(_, known)| known.is_empty());
        if let Some((_, known)) = blank {
            address.clone_into(known);
        }
    }

    fn some_address(&self) -> String {
        let first = self.links.first().map(|(_, address)| address);
        let first = first.filter(|address| !address.is_empty());
        first
            .or(self.declared_address.as_ref())
            .cloned()
            .unwrap_or_default()
    }

    pub fn address_in(&self, network: usize) -> Option<&str> {
        let link = self.links.iter().find(|(known, _)| *known == network);
        link.map(|(_, address)| address.as_str())
    }
}
