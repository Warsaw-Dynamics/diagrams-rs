//! Finds which element a name means. Follows PlantUML MIT CucaDiagram.quarkInContext and Plasma.
//! Copyright 2009-2024 Arnaud Roques.
use super::model::{Entity, Kind};
use std::collections::HashMap;

/// Where an element belongs, before it exists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Address {
    /// The group that is known already.
    pub group: Option<usize>,
    /// Groups to create inside it.
    pub path: Vec<String>,
    pub name: String,
}

#[derive(Debug)]
pub(super) struct Names {
    separator: Option<String>,
    /// By the group for naming and the name inside it.
    children: HashMap<(Option<usize>, String), usize>,
    by_last_name: HashMap<String, Vec<usize>>,
}

impl Names {
    pub fn new(separator: Option<&str>) -> Self {
        Self {
            separator: separator.map(str::to_owned),
            children: HashMap::new(),
            by_last_name: HashMap::new(),
        }
    }

    /// Changes the text between the parts of a name; `none` ends the splitting.
    pub fn set_separator(&mut self, separator: &str) {
        self.separator = Some(separator)
            .filter(|separator| !separator.eq_ignore_ascii_case("none"))
            .map(str::to_owned);
    }

    pub fn separator(&self) -> Option<&str> {
        self.separator.as_deref()
    }

    pub fn insert(&mut self, group: Option<usize>, name: &str, entity: usize) {
        self.children
            .insert((self.group_key(group), name.to_owned()), entity);
        self.by_last_name
            .entry(name.to_owned())
            .or_default()
            .push(entity);
    }

    /// Without a separator all names share one space.
    fn group_key(&self, group: Option<usize>) -> Option<usize> {
        self.separator.as_ref().and(group)
    }

    pub fn child(&self, group: Option<usize>, name: &str) -> Option<usize> {
        self.children
            .get(&(self.group_key(group), name.to_owned()))
            .copied()
    }

    /// The only element with this last name.
    fn find_single(&self, name: &str) -> Option<usize> {
        match self.by_last_name.get(name).map(Vec::as_slice) {
            Some([only]) => Some(*only),
            _ => None,
        }
    }

    /// The element a mention in `group` means, if it exists.
    pub fn find(&self, group: Option<usize>, name: &str) -> Option<usize> {
        let address = self.locate(group, name);
        if address.path.is_empty() {
            let is_simple = address.name == name;
            return self
                .child(address.group, &address.name)
                .or_else(|| is_simple.then(|| self.find_single(name)).flatten());
        }
        None
    }

    /// Splits a name written in `group`.
    pub fn locate(&self, group: Option<usize>, name: &str) -> Address {
        let whole = |group| Address {
            group,
            path: Vec::new(),
            name: name.to_owned(),
        };
        let Some(separator) = self
            .separator
            .as_deref()
            .filter(|separator| !separator.is_empty())
        else {
            return whole(group);
        };
        let from_root = name.strip_prefix(separator);
        let parts: Vec<_> = from_root
            .unwrap_or(name)
            .split(separator)
            .filter(|part| !part.is_empty())
            .collect();
        let Some((last, path)) = parts.split_last() else {
            return whole(group);
        };
        let starts_at_root = from_root.is_some()
            || path
                .first()
                .is_some_and(|first| self.child(None, first).is_some());
        self.descend(group.filter(|_| !starts_at_root), path, last)
    }

    fn descend(&self, group: Option<usize>, path: &[&str], last: &str) -> Address {
        let mut group = group;
        let mut known = 0;
        for part in path {
            let Some(child) = self.child(group, part) else {
                break;
            };
            group = Some(child);
            known += 1;
        }
        Address {
            group,
            path: path[known..].iter().map(ToString::to_string).collect(),
            name: last.to_owned(),
        }
    }
}

/// The group whose name goes before the names of its members.
pub(super) fn naming_group(entities: &[Entity], group: Option<usize>) -> Option<usize> {
    let mut group = group;
    while let Some(index) = group
        && entities[index].kind == Kind::Together
    {
        group = entities[index].parent;
    }
    group
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_look_from_the_root_then_from_the_group() {
        // given
        let mut names = Names::new(Some("."));
        names.insert(None, "net", 0);
        names.insert(Some(0), "Server", 1);
        names.insert(None, "app", 2);
        // when
        let found = ["net.Server", "Server", "Client"].map(|name| names.find(Some(2), name));
        let address = names.locate(Some(2), "inner.Part");
        // then
        assert_eq!(found, [Some(1), Some(1), None]);
        assert_eq!(address.group, Some(2));
        assert_eq!(
            (address.path, address.name),
            (vec!["inner".to_owned()], "Part".to_owned())
        );
    }

    #[test]
    fn should_not_split_names_without_a_separator() {
        // given
        let mut names = Names::new(None);
        names.insert(Some(4), "a.b", 5);
        // when
        let found = names.find(Some(1), "a.b");
        // then
        assert_eq!(found, Some(5));
    }
}
