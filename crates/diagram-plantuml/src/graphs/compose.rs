//! Draws the insides of states before the states around them.
//! The order follows PlantUML MIT dot.CucaDiagramSimplifierState. Copyright 2009-2024 Arnaud Roques.
use super::{
    arrange::Arrangement,
    figure::{Artist, Figure},
    groups,
    model::{Diagram, Entity},
    picture::Picture,
    scopes::{Scope, Scopes},
};
use crate::{RenderError, scene::Point};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap},
};

/// A way from the outside to a group: elements by their numbers, and concurrent regions after the first, which
/// PlantUML keeps in groups of their own behind the elements of the first one.
type Path = Vec<(usize, usize)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// The members of a region.
    Region(Scope),
    /// The state around its regions, once they are drawn.
    Group(usize),
}

pub(super) fn compose(
    diagram: &Diagram,
    artist: &mut Artist<'_, '_>,
) -> Result<Picture, RenderError> {
    let scopes = Scopes::new(diagram);
    let mut workshop = Workshop {
        diagram,
        scopes: &scopes,
        regions: BTreeMap::new(),
        ready: HashMap::new(),
        insides: HashMap::new(),
    };
    for step in list_steps(diagram, &scopes) {
        match step {
            Step::Region(scope) => workshop.draw_region(scope, artist)?,
            Step::Group(group) => workshop.draw_group(group, artist)?,
        }
    }
    let mut regions = workshop.take_regions(None);
    match regions.len() {
        1 => Ok(regions.pop().unwrap_or_default()),
        _ => Ok(groups::join_regions(regions, &diagram.regions)),
    }
}

/// The deepest first, and those of the same depth as they stand in the source.
fn list_steps(diagram: &Diagram, scopes: &Scopes) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut add_regions = |group: Option<usize>, path: &Path| {
        let count = scopes.count_regions(diagram, group);
        for region in 0..count {
            let mut path = path.clone();
            path.extend(find_region_step(region));
            steps.push((path, Step::Region(Scope { group, region })));
        }
    };
    add_regions(None, &Path::new());
    let groups = diagram.entities.iter().enumerate();
    let groups = groups.filter(|(index, entity)| scopes.is_own(*index) && entity.is_present());
    let groups: Vec<_> = groups
        .map(|(index, _)| (find_path(diagram, index), index))
        .collect();
    for (path, index) in &groups {
        add_regions(Some(*index), path);
    }
    steps.extend(
        groups
            .into_iter()
            .map(|(path, index)| (path, Step::Group(index))),
    );
    steps.sort_by(|(first, _), (second, _)| {
        let key = |path: &Path| (Reverse(path.len()), path.clone());
        key(first).cmp(&key(second))
    });
    steps.into_iter().map(|(_, step)| step).collect()
}

fn find_region_step(region: usize) -> Option<(usize, usize)> {
    (region > 0).then_some((1, region))
}

fn find_path(diagram: &Diagram, index: usize) -> Path {
    let mut path = Path::new();
    let mut next = Some(index);
    while let Some(at) = next {
        let entity: &Entity = &diagram.entities[at];
        path.push((0, entity.serial));
        path.extend(find_region_step(entity.region));
        next = entity.parent;
    }
    path.reverse();
    path
}

struct Workshop<'d> {
    diagram: &'d Diagram,
    scopes: &'d Scopes,
    /// Drawn, but not yet part of a state.
    regions: BTreeMap<Scope, Picture>,
    ready: HashMap<usize, Figure>,
    insides: HashMap<usize, Picture>,
}

impl Workshop<'_> {
    fn draw_region(
        &mut self,
        scope: Scope,
        artist: &mut Artist<'_, '_>,
    ) -> Result<(), RenderError> {
        let members = self.scopes.members(scope);
        let arrangement = Arrangement::new(self.diagram, &members, (&mut self.ready, artist))?;
        let picture = arrangement.draw(&mut self.insides, artist)?;
        self.regions.insert(scope, picture);
        Ok(())
    }

    fn draw_group(&mut self, group: usize, artist: &mut Artist<'_, '_>) -> Result<(), RenderError> {
        let regions = self.take_regions(Some(group));
        let (figure, places) = artist.draw_composite(&self.diagram.entities[group], &regions)?;
        let inside = regions.into_iter().zip(places);
        let inside = Picture {
            width: figure.block.width,
            height: figure.block.height,
            corner: Point::new(0., 0.),
            margin: None,
            drawings: inside
                .flat_map(|(region, (x, y))| region.at(x, y))
                .collect(),
        };
        self.insides.insert(group, inside);
        self.ready.insert(group, figure);
        Ok(())
    }

    fn take_regions(&mut self, group: Option<usize>) -> Vec<Picture> {
        let count = self.scopes.count_regions(self.diagram, group);
        let regions = (0..count).map(|region| Scope { group, region });
        regions
            .filter_map(|scope| self.regions.remove(&scope))
            .collect()
    }
}
