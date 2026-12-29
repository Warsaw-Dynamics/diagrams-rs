//! Turns a scope of a diagram into a plan. The order of everything follows PlantUML MIT GraphvizImageBuilder.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    order::pair_up,
    plan::{
        self, Cluster, End, Gap, Line, Node, Numbers, Place, Plan, Position, Pull, Row, Settings,
        Shape, Shield, Sight, Size, Splines, Target, TitleSide, Together,
    },
};
use crate::graphs::{
    arrange::Arrangement,
    figure::{Artist, Figure},
    links::Texts,
    model::{self, Entity, Family, Kind, Link, LinkKind},
    scopes::Tie,
    syntax::{Flow, Head, Keyword},
};
use std::collections::{HashMap, HashSet};

/// Between nodes and between ranks, in pixels.
const USUAL_GAPS: (f64, f64) = (35., 60.);
const ACTIVITY_GAPS: (f64, f64) = (20., 40.);
/// A symbol halfway a line needs this much room around the label.
const MIDDLE_MARGIN: f64 = 7.;

/// A plan with the elements its parts stand for.
#[derive(Debug)]
pub(in crate::graphs) struct Drafted {
    pub plan: Plan,
    /// The element of each node.
    pub nodes: Vec<usize>,
    /// The element of each cluster.
    pub clusters: Vec<usize>,
    /// The tie of each line, by its place in the arrangement.
    pub ties: Vec<usize>,
}

impl Arrangement<'_> {
    pub(in crate::graphs) fn draft(&self, artist: &Artist<'_, '_>) -> Drafted {
        let mut drafter = Drafter::new(self);
        drafter.add_groups();
        drafter.add_lines();
        Drafted {
            plan: Plan {
                settings: self.read_settings(artist),
                clusters: drafter.clusters,
                togethers: drafter.togethers,
                nodes: shape_activities(drafter.nodes, artist),
                lines: drafter.lines,
            },
            nodes: drafter.node_entities,
            clusters: drafter.cluster_entities,
            ties: drafter.line_ties,
        }
    }

    fn read_settings(&self, artist: &Artist<'_, '_>) -> Settings {
        let look = artist.typesetter.look;
        let (nodes, ranks) = match self.diagram.family {
            Family::Activity => ACTIVITY_GAPS,
            _ => USUAL_GAPS,
        };
        let read_gap = |name: &str, usual: f64| match look.number(name).filter(|gap| *gap > 0.) {
            _ if self.is_inner => Gap::Unset,
            Some(gap) => Gap::Exactly(gap),
            None => Gap::AtLeast(usual),
        };
        let line_type = look.parameter("linetype").map(str::to_ascii_lowercase);
        let is_on = |name| {
            look.parameter(name)
                .is_some_and(|value| value.eq_ignore_ascii_case("true"))
        };
        Settings {
            between_nodes: read_gap("nodesep", nodes),
            between_ranks: read_gap("ranksep", ranks),
            title_side: read_title_side(look.parameter("packagetitlealignment")),
            splines: match line_type.as_deref() {
                Some("ortho") => Splines::Orthogonal,
                Some("polyline") => Splines::Polyline,
                _ => Splines::Curved,
            },
            flow: match self.diagram.flow {
                Flow::Down => plan::Flow::Down,
                Flow::Right => plan::Flow::Right,
            },
            extras: read_extras(artist.typesetter.context.pragma("graphattributes")),
            has_swimlanes: self.diagram.family == Family::Activity
                && (is_on("swimlane") || is_on("swimlanes")),
        }
    }
}

struct Drafter<'a, 'd> {
    arrangement: &'a Arrangement<'d>,
    numbers: Numbers,
    clusters: Vec<Cluster>,
    cluster_entities: Vec<usize>,
    togethers: Vec<Together>,
    /// Elements by their places in the lists of the plan.
    places: HashMap<usize, usize>,
    nodes: Vec<Node>,
    node_entities: Vec<usize>,
    lines: Vec<Line>,
    line_ties: Vec<usize>,
    /// The members of each group that is no `together`, in their order.
    members: HashMap<Option<usize>, Vec<usize>>,
}

impl<'a, 'd> Drafter<'a, 'd> {
    fn new(arrangement: &'a Arrangement<'d>) -> Self {
        let mut drafter = Self {
            arrangement,
            numbers: Numbers::new(),
            clusters: Vec::new(),
            cluster_entities: Vec::new(),
            togethers: Vec::new(),
            places: HashMap::new(),
            nodes: Vec::new(),
            node_entities: Vec::new(),
            lines: Vec::new(),
            line_ties: Vec::new(),
            members: HashMap::new(),
        };
        drafter.sort_members();
        drafter
    }

    fn entity(&self, index: usize) -> &'d Entity {
        &self.arrangement.diagram.entities[index]
    }

    fn sort_members(&mut self) {
        let arrangement = self.arrangement;
        let mut all: Vec<_> = arrangement
            .nodes
            .keys()
            .chain(arrangement.clusters.keys())
            .copied()
            .collect();
        all.sort_by_key(|index| (self.entity(*index).serial, *index));
        for index in all {
            if self.entity(index).kind == Kind::Together {
                let place = self.togethers.len();
                self.togethers.push(Together { parent: None });
                self.places.insert(index, place);
            } else {
                let group = self.find_group(index);
                self.members.entry(group).or_default().push(index);
            }
        }
        for index in arrangement.clusters.keys().copied() {
            if self.entity(index).kind == Kind::Together {
                let parent = self.find_together(index);
                self.togethers[self.places[&index]].parent = parent;
            }
        }
    }

    /// The cluster around an element, passing over `together`.
    fn find_group(&self, index: usize) -> Option<usize> {
        let mut group = self.arrangement.cluster_of(index);
        while let Some(at) = group
            && self.entity(at).kind == Kind::Together
        {
            group = self.arrangement.cluster_of(at);
        }
        group
    }

    fn find_together(&self, index: usize) -> Option<usize> {
        let around = self.arrangement.cluster_of(index)?;
        (self.entity(around).kind == Kind::Together).then(|| self.places[&around])
    }

    fn place_of(&self, index: usize) -> Place {
        Place {
            cluster: self.find_group(index).map(|group| self.places[&group]),
            together: self.find_together(index),
        }
    }

    /// Groups before the elements beside them, but the elements inside a group before its groups.
    fn add_groups(&mut self) {
        let mut open = self.list_groups(None);
        while let Some(index) = open.pop() {
            if self.arrangement.nodes.contains_key(&index) {
                self.add_node(index);
                continue;
            }
            self.add_cluster(index);
            self.add_leaves(Some(index));
            open.extend(self.list_groups(Some(index)));
        }
        self.add_leaves(None);
    }

    /// The groups inside a group, the first one last.
    fn list_groups(&self, group: Option<usize>) -> Vec<usize> {
        let members = self.members.get(&group).map_or(&[][..], Vec::as_slice);
        let groups = members.iter().rev().copied();
        groups.filter(|index| self.is_group(*index)).collect()
    }

    /// A package without members is written among the groups, though as a node.
    fn is_group(&self, index: usize) -> bool {
        let is_cluster = self.arrangement.clusters.contains_key(&index);
        let is_state = self.arrangement.diagram.family == Family::State;
        is_cluster || (self.entity(index).is_group() && !is_state)
    }

    fn add_leaves(&mut self, group: Option<usize>) {
        let members = self.members.get(&group).cloned().unwrap_or_default();
        for index in members {
            if !self.is_group(index) {
                self.add_node(index);
            }
        }
    }

    fn add_cluster(&mut self, index: usize) {
        let (entity, head) = (self.entity(index), &self.arrangement.clusters[&index]);
        let cluster = Cluster {
            number: self.numbers.for_group_or_line(),
            place: self.place_of(index),
            centre: format!("zaent{index:04}"),
            title: head.room,
            is_packed: false,
            is_node_symbol: entity.kind == Kind::Symbol(Keyword::Node),
        };
        self.places.insert(index, self.clusters.len());
        self.clusters.push(cluster);
        self.cluster_entities.push(index);
    }

    fn add_node(&mut self, index: usize) {
        let entity = self.entity(index);
        let figure = &self.arrangement.nodes[&index];
        let members = self.arrangement.members_of(index);
        let node = Node {
            number: self.numbers.for_node(),
            place: self.place_of(index),
            shape: find_shape(entity, &members),
            size: figure.core_size(),
            shield: self.find_shield(index),
            has_key: self.has_key(index),
            position: self.find_position(index),
            is_component_port: matches!(entity.kind, Kind::Symbol(_)),
            rows: list_rows(figure, &self.list_rows_of(index)),
            name_width: self
                .arrangement
                .port_names
                .get(&index)
                .map_or(0., |name| name.width),
        };
        self.places.insert(index, self.nodes.len());
        self.nodes.push(node);
        self.node_entities.push(index);
    }

    /// Room for texts around icons, unless a line beside or double lines would not get along with it.
    fn find_shield(&self, index: usize) -> Shield {
        if matches!(self.entity(index).kind, Kind::Class(_)) {
            return self.reserve_ends(index);
        }
        let shield = self.arrangement.nodes[&index].shield;
        let links = self
            .arrangement
            .ties
            .iter()
            .map(|(tie, _)| &self.arrangement.diagram.links[tie.link]);
        let mut others = HashSet::new();
        for link in links.filter(|link| link.tail.entity == index || link.head.entity == index) {
            let other = if link.tail.entity == index {
                link.head.entity
            } else {
                link.tail.entity
            };
            let is_level = link.length == 1 && link.kind != LinkKind::Unseen;
            if is_level || !others.insert(other) {
                return Shield::default();
            }
        }
        shield
    }

    /// Room around a class for the qualifiers and roles at the ends of its links.
    fn reserve_ends(&self, index: usize) -> Shield {
        let mut shield = Shield::default();
        for (tie, texts) in &self.arrangement.ties {
            let is_level = self.arrangement.diagram.links[tie.link].length == 1;
            let ends = [
                (
                    tie.tail,
                    &texts.tail_key,
                    texts.sizes.tail_role,
                    Facing::Away,
                ),
                (
                    tie.head,
                    &texts.head_key,
                    texts.sizes.head_role,
                    Facing::Towards,
                ),
            ];
            for (_, key, role, facing) in ends.into_iter().filter(|(node, ..)| *node == index) {
                let key = key.as_ref().map(|key| Size::new(key.width, key.height));
                shield = shield
                    .merge(key.map_or(Shield::default(), |key| reserve_key(key, facing, is_level)))
                    .merge(role.map_or(Shield::default(), reserve_role));
            }
        }
        shield
    }

    /// A map gives a place to each of its rows, other elements to those that lines end at.
    fn list_rows_of(&self, index: usize) -> Vec<String> {
        if self.entity(index).kind == Kind::Map {
            let anchors = &self.arrangement.nodes[&index].anchors;
            return anchors.iter().map(|anchor| anchor.text.clone()).collect();
        }
        self.arrangement.members_of(index)
    }

    fn has_key(&self, index: usize) -> bool {
        let mut ties = self.arrangement.ties.iter();
        ties.any(|(tie, _)| {
            let link = &self.arrangement.diagram.links[tie.link];
            let holds = |node: usize, end: &model::End| node == index && end.qualifier.is_some();
            holds(tie.tail, &link.tail) || holds(tie.head, &link.head)
        })
    }

    fn find_position(&self, index: usize) -> Position {
        if self.find_group(index).is_none() {
            return Position::Inside;
        }
        let entity = self.entity(index);
        match entity.kind {
            Kind::Symbol(Keyword::Port | Keyword::PortIn) | Kind::EntryPoint => Position::Input,
            Kind::Symbol(Keyword::PortOut)
            | Kind::ExitPoint
            | Kind::OutputPin
            | Kind::ExpansionOutput => Position::Output,
            Kind::Pin | Kind::Expansion => Position::Input,
            _ => Position::Inside,
        }
    }

    fn add_lines(&mut self) {
        for at in self.order_ties() {
            let (tie, texts) = &self.arrangement.ties[at];
            let link = self.arrangement.link_of(at);
            let number = self.numbers.for_group_or_line();
            let line = Line {
                number,
                same_tail: self.arrangement.heirs[at].then(|| format!("ent{:04}", tie.tail)),
                ..self.draft_line((tie, &link), texts)
            };
            self.lines.push(line);
            self.line_ties.push(at);
        }
    }

    /// In a whole diagram, links between the same ends stand together.
    fn order_ties(&self) -> Vec<usize> {
        let ties = &self.arrangement.ties;
        if self.arrangement.is_inner {
            return (0..ties.len()).collect();
        }
        let ends = ties.iter().map(|(tie, _)| {
            let link = &self.arrangement.diagram.links[tie.link];
            (link.tail.entity, link.head.entity)
        });
        pair_up(&ends.collect::<Vec<_>>())
    }

    fn draft_line(&self, (tie, link): (&Tie, &Link), texts: &Texts) -> Line {
        let end = |index: usize, end: &model::End, text: Option<Size>, role: Option<Size>| End {
            row: end.member.clone().filter(|_| end.entity == index),
            text,
            role,
            ..End::at(self.target(index))
        };
        let is_between_ports = self.is_between_ports(tie);
        let sizes = &texts.sizes;
        Line {
            number: 0,
            tail: end(tie.tail, &link.tail, sizes.tail, sizes.tail_role),
            head: end(tie.head, &link.head, sizes.head, sizes.head_role),
            length: link.length,
            is_inverted: link.is_inverted,
            head_margin: margin_of(link.tail_mark) + margin_of(link.head_mark),
            label: sizes.label,
            label_margin: if link.middle.is_some() {
                MIDDLE_MARGIN
            } else {
                0.
            },
            shares_label: false,
            sight: match link.kind {
                LinkKind::Unseen => Sight::Hidden,
                _ => Sight::Shown,
            },
            pull: match link.is_free() || is_between_ports {
                true => Pull::Free,
                false => Pull::Ranks,
            },
            same_tail: None,
        }
    }

    fn is_between_ports(&self, tie: &Tie) -> bool {
        let is_port = |index| self.find_position(index) != Position::Inside;
        is_port(tie.tail)
            && is_port(tie.head)
            && self.find_group(tie.tail) == self.find_group(tie.head)
    }

    fn target(&self, index: usize) -> Target {
        let place = self.places[&index];
        if self.arrangement.clusters.contains_key(&index) {
            return Target::Cluster(place);
        }
        Target::Node(place)
    }
}

/// What a document may ask of dot itself.
const EXTRAS: [&str; 6] = [
    "layout",
    "newrank",
    "ordering",
    "concentrate",
    "clusterrank",
    "ratio",
];

/// Reads `layout=dot; newrank=true;`; other attributes are left out.
fn read_extras(text: Option<&str>) -> Vec<(&'static str, String)> {
    let settings = text.unwrap_or_default().split([';', ',']);
    let pairs = settings.filter_map(|setting| setting.split_once('='));
    let known = pairs.filter_map(|(name, value)| {
        let name = EXTRAS
            .iter()
            .find(|extra| extra.eq_ignore_ascii_case(name.trim()))?;
        Some((*name, value.trim().trim_matches('"').to_owned()))
    });
    known.collect()
}

fn shape_activities(nodes: Vec<Node>, artist: &Artist<'_, '_>) -> Vec<Node> {
    let form = artist.typesetter.look.parameter("activityshape");
    let is_octagon = form.is_some_and(|form| form.eq_ignore_ascii_case("octagon"));
    if !is_octagon || artist.family != Family::Activity {
        return nodes;
    }
    let cut = |node: Node| match node.shape {
        Shape::RoundRectangle => Node {
            shape: Shape::Octagon,
            ..node
        },
        _ => node,
    };
    nodes.into_iter().map(cut).collect()
}

/// Whether a link leaves an element or comes to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Facing {
    Away,
    Towards,
}

/// A qualifier stands beside its element or, on a link between ranks, above or below it.
fn reserve_key(key: Size, facing: Facing, is_level: bool) -> Shield {
    let none = Shield::default();
    match (facing, is_level) {
        (Facing::Away, true) => Shield {
            right: key.width,
            ..none
        },
        (Facing::Towards, true) => Shield {
            left: key.width,
            ..none
        },
        (Facing::Away, false) => Shield {
            bottom: key.height,
            ..none
        },
        (Facing::Towards, false) => Shield {
            top: key.height,
            ..none
        },
    }
}

fn reserve_role(role: Size) -> Shield {
    let width = role.width.ceil() + 2.;
    Shield {
        left: width,
        right: width,
        ..Shield::default()
    }
}

fn read_title_side(name: Option<&str>) -> TitleSide {
    match name.map(str::to_ascii_lowercase).as_deref() {
        Some("left") => TitleSide::Left,
        Some("right") => TitleSide::Right,
        _ => TitleSide::Centre,
    }
}

fn list_rows(figure: &Figure, members: &[String]) -> Vec<Row> {
    let rows = members.iter().filter_map(|member| {
        let anchor = figure.find_anchor(member)?;
        Some(Row {
            port: member.clone(),
            top: anchor.y - anchor.height / 2.,
            height: anchor.height,
        })
    });
    rows.collect()
}

fn find_shape(entity: &Entity, members: &[String]) -> Shape {
    match entity.kind {
        Kind::Map | Kind::Json => Shape::Rows,
        Kind::Class(_) | Kind::Object if !members.is_empty() => Shape::Rows,
        Kind::State | Kind::Activity => Shape::RoundRectangle,
        Kind::Choice => Shape::Diamond,
        Kind::Start
        | Kind::End
        | Kind::History
        | Kind::DeepHistory
        | Kind::Junction
        | Kind::Lollipop => Shape::Circle,
        Kind::EntryPoint | Kind::ExitPoint => Shape::Port,
        Kind::Symbol(Keyword::Port | Keyword::PortIn | Keyword::PortOut) => Shape::Port,
        Kind::Symbol(Keyword::Usecase | Keyword::BusinessUsecase) => Shape::Ellipse,
        Kind::Symbol(Keyword::Hexagon) => Shape::Hexagon,
        _ => Shape::Rectangle,
    }
}

/// How far a head pushes nodes apart.
fn margin_of(head: Head) -> f64 {
    match head {
        Head::None => 2.,
        Head::Extends | Head::Redefines | Head::DefinedBy => 30.,
        Head::Composition | Head::Aggregation => 15.,
        Head::NotNavigable => 1.,
        Head::CircleCrowfoot => 14.,
        Head::DoubleLine => 7.,
        Head::Crowfoot | Head::CircleLine | Head::LineCrowfoot => 10.,
        Head::Arrow | Head::Triangle | Head::ArrowCircle => 10.,
        _ => 0.,
    }
}
