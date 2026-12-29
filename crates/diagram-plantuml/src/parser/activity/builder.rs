//! Nests the statements of an activity diagram, as MIT ActivityDiagram3 does.
//! Translated from PlantUML MIT activitydiagram3/ActivityDiagram3, activitydiagram3/Instruction*. Copyright 2009-2024 Arnaud Roques.
use super::syntax::{Core, Extra, Line};
use crate::{
    activity::model::*,
    parser::colors::{read_brush, read_color, read_link},
};

#[derive(Default)]
pub(super) struct Builder {
    root: Block,
    open: Vec<Open>,
    lanes: Vec<Lane>,
    lane: Option<usize>,
    /// The look and text of the next arrow.
    next: Link,
    warnings: Vec<String>,
    /// Lanes have to start before anything else does.
    lanes_are_late: bool,
}

/// A compound that is not closed yet.
struct Open {
    kind: Kind,
    /// The part that is being filled.
    block: Block,
    link: Link,
    lane: Option<usize>,
    looks: Looks,
    notes: Vec<Note>,
}

enum Kind {
    If {
        /// The last arm is the open one, without its block.
        condition: Box<If>,
        has_else: bool,
    },
    Switch {
        choice: Box<Switch>,
        /// Without its block; `None` before the first case.
        arm: Option<Box<Arm>>,
    },
    While(Box<While>),
    Repeat(Box<Repeat>),
    Parallel(Parallel),
    Group {
        symbol: Symbol,
        title: String,
    },
}

type Outcome = Result<(), &'static str>;

impl Builder {
    pub fn warn_of_end(&mut self, text: &str) {
        let end = find_old_end(text);
        self.warnings.extend(
            end.map(|end| format!("'{end}' is deprecated: close the group with '}}' instead")),
        );
    }

    /// How deep the blocks are nested.
    pub fn depth(&self) -> usize {
        self.open.len()
    }

    pub fn apply(&mut self, line: Line) -> Outcome {
        self.warnings.extend(warn(&line));
        let extras = match ignores_lead(&line.core) {
            true => line.extras,
            false => line.lead.into_iter().chain(line.extras).collect(),
        };
        let looks = read_looks(&extras);
        self.lanes_are_late |= self.lane.is_none() && !can_come_before_lanes(&line.core);
        match line.core {
            Core::Action(text) => {
                let shape = find_outline(&looks);
                self.add(What::Action { shape, text }, looks);
            }
            Core::Spot(text) => self.add(What::Spot(text), looks),
            Core::Start => self.add(What::Start, looks),
            Core::Stop => self.finish_flow(What::Stop, looks),
            Core::End => self.finish_flow(What::End, looks),
            Core::Kill => return self.detach(),
            Core::Break => self.keep_link(What::Break, looks),
            Core::Label(name) => self.add(What::Label(name), looks),
            Core::Goto(name) => self.add(What::Goto(name), looks),
            Core::Arrow { style, text } => self.set_arrow(read_strands(&style), text),
            Core::ArrowColor => self.color_arrow(&extras),
            Core::Lane { name, label } => return self.enter_lane((name, label), looks.fill),
            Core::Note {
                is_floating,
                side,
                text,
            } => self.add_note(Note {
                text: text.unwrap_or_default(),
                side: side.unwrap_or(Side::Left),
                hold: if is_floating {
                    Hold::Floating
                } else {
                    Hold::Attached
                },
                lane: self.lane,
                looks,
            }),
            Core::Nothing => {}
            core => return self.nest(core, looks),
        }
        Ok(())
    }

    fn nest(&mut self, core: Core, looks: Looks) -> Outcome {
        match core {
            Core::If(asked) => {
                let guard = Link::of_label(asked.then.or(asked.value));
                let last = Arm {
                    test: asked.test,
                    guard,
                    fill: looks.fill.clone(),
                    ..Arm::default()
                };
                let condition = Box::new(If {
                    last,
                    ..If::default()
                });
                self.start(
                    Kind::If {
                        condition,
                        has_else: false,
                    },
                    looks,
                );
            }
            Core::Switch(test) => {
                let test = Some(test).filter(|test| !test.is_empty());
                let choice = Switch {
                    test,
                    end_looks: looks.clone(),
                    ..Switch::default()
                };
                self.start(
                    Kind::Switch {
                        choice: Box::new(choice),
                        arm: None,
                    },
                    looks,
                );
            }
            Core::While(asked) => {
                let next = self.next.clone();
                let kind = While {
                    test: asked.test.unwrap_or_default(),
                    yes: asked.value,
                    ..While::default()
                };
                self.start(Kind::While(Box::new(kind)), looks);
                self.next = next;
            }
            Core::Repeat(entry) => {
                let entry_shape = find_outline(&looks);
                let kind = Repeat {
                    entry,
                    entry_shape,
                    lane_out: self.lane,
                    ..Repeat::default()
                };
                self.start(Kind::Repeat(Box::new(kind)), looks);
            }
            Core::Fork => self.start_parallel(ParallelKind::Fork(Join::Bar), looks),
            Core::Split => self.start_parallel(ParallelKind::Split, looks),
            Core::Open { symbol, title, .. } => {
                let next = self.next.clone();
                self.start(Kind::Group { symbol, title }, looks);
                self.next = next;
            }
            Core::ElseIf { incoming, asked } => {
                return self.next_arm(Arm {
                    test: asked.test,
                    fill: looks.fill,
                    guard: read_label(asked.then),
                    incoming: read_label(incoming),
                    ..Arm::default()
                });
            }
            Core::Else(guard) => return self.last_arm(read_label(guard)),
            Core::Case(label) => return self.next_case(label),
            Core::ForkAgain => return self.next_branch(Family::Fork),
            Core::SplitAgain => return self.next_branch(Family::Split),
            Core::Backward {
                incoming,
                text,
                outgoing,
            } => {
                let back = [read_label(incoming), read_label(outgoing)];
                let backward = Backward {
                    shape: find_outline(&looks),
                    text,
                    looks,
                    lane: self.lane,
                    notes: Vec::new(),
                };
                return self.go_back(backward, back);
            }
            core => return self.end(core, looks),
        }
        Ok(())
    }

    fn end(&mut self, core: Core, looks: Looks) -> Outcome {
        let expected = match &core {
            Core::EndIf => Family::If,
            Core::EndSwitch => Family::Switch,
            Core::EndWhile(_) => Family::While,
            Core::RepeatWhile { .. } => Family::Repeat,
            Core::EndFork { .. } => Family::Fork,
            Core::EndSplit => Family::Split,
            _ => Family::Group,
        };
        self.check(expected)?;
        let Some(mut open) = self.open.pop() else {
            return Err(expected.reason());
        };
        if expected != Family::Group {
            let next = std::mem::take(&mut self.next);
            open.end((core, looks), next, self.lane);
        }
        self.push_closed(open);
        Ok(())
    }

    fn push_closed(&mut self, open: Open) {
        let step = open.into_step();
        self.block().steps.push(step);
    }

    /// The colours of an arrow drop the text of the one before.
    fn set_arrow(&mut self, strands: Vec<Strand>, text: Option<String>) {
        if !strands.is_empty() {
            self.next = Link {
                strands,
                label: None,
            };
            self.color_exit();
        }
        let Some(text) = text else {
            return;
        };
        if let Some(Open {
            kind: Kind::While(repeated),
            block,
            ..
        }) = self.open.last_mut()
            && block.steps.is_empty()
        {
            repeated.yes = Some(text);
            return;
        }
        self.next.label = Some(text);
    }

    fn color_arrow(&mut self, extras: &[Extra]) {
        let color = extras.iter().find_map(|extra| match extra {
            Extra::Color(color) => read_color(color),
            _ => None,
        });
        if color.is_some() {
            self.set_arrow(
                vec![Strand {
                    color,
                    stroke: Stroke::Normal,
                }],
                None,
            );
        }
    }

    /// An arrow right after a loop or a condition also says how its exit looks.
    fn color_exit(&mut self) {
        let link = self.next.clone();
        if matches!(
            self.open.last(),
            Some(Open {
                kind: Kind::Parallel(_) | Kind::Repeat(_),
                ..
            })
        ) {
            return;
        }
        match self.block().steps.last_mut().map(|step| &mut step.what) {
            Some(What::While(repeated)) => repeated.out.strands = link.strands,
            Some(What::If(condition)) => condition.exit = link,
            _ => {}
        }
    }

    fn block(&mut self) -> &mut Block {
        match self.open.last_mut() {
            Some(open) => &mut open.block,
            None => &mut self.root,
        }
    }

    fn add(&mut self, what: What, looks: Looks) {
        self.keep_link(what, looks);
        self.next = Link::default();
    }

    fn keep_link(&mut self, what: What, looks: Looks) {
        let step = self.new_step(what, looks);
        self.block().steps.push(step);
    }

    fn new_step(&self, what: What, looks: Looks) -> Step {
        let link = match what {
            What::Label(_) | What::Goto(_) => Link::default(),
            _ => self.next.clone(),
        };
        Step {
            what,
            link,
            lane: self.lane,
            notes: Vec::new(),
            looks,
            fate: Fate::Flows,
        }
    }

    /// `stop` or `end`, which a loop before it leads to by itself.
    fn finish_flow(&mut self, what: What, looks: Looks) {
        let step = self.new_step(what, looks);
        let loop_before = match (
            self.open.is_empty(),
            self.root.steps.last_mut().map(|step| &mut step.what),
        ) {
            (true, Some(What::While(repeated))) if !repeated.block.has_break() => Some(repeated),
            _ => None,
        };
        match loop_before {
            Some(repeated) => repeated.finish = Some(Box::new(step)),
            None => self.block().steps.push(step),
        }
    }

    fn detach(&mut self) -> Outcome {
        match kill_block(self.block()) {
            true => Ok(()),
            false => Err("kill cannot be used here"),
        }
    }

    fn add_note(&mut self, note: Note) {
        match self.open.last_mut() {
            None => note_block(&mut self.root, note),
            Some(open) => open.add_note(note),
        }
    }

    fn enter_lane(
        &mut self,
        (name, label): (String, Option<String>),
        color: Option<crate::scene::Brush>,
    ) -> Outcome {
        if self.lanes_are_late {
            return Err("this swimlane after the first activity");
        }
        let known = self.lanes.iter().position(|lane| lane.name == name);
        let current = known.unwrap_or_else(|| {
            self.lanes.push(Lane {
                label: name.clone(),
                name,
                color: None,
            });
            self.lanes.len() - 1
        });
        self.lane = Some(current);
        let lane = &mut self.lanes[current];
        lane.label = label.unwrap_or_else(|| lane.label.clone());
        lane.color = color.or(lane.color.take());
        Ok(())
    }

    fn start(&mut self, kind: Kind, looks: Looks) {
        // The branches of a fork and the inside of a loop have no lane of their own.
        let lane = match kind {
            Kind::While(_)
            | Kind::Parallel(Parallel {
                kind: ParallelKind::Fork(_),
                ..
            }) => None,
            _ => self.lane,
        };
        let open = Open {
            kind,
            block: Block {
                lane,
                ..Block::default()
            },
            link: std::mem::take(&mut self.next),
            lane: self.lane,
            looks,
            notes: Vec::new(),
        };
        self.open.push(open);
    }

    fn start_parallel(&mut self, kind: ParallelKind, looks: Looks) {
        let parallel = Parallel {
            kind,
            branches: Vec::new(),
            label: None,
            lane_out: self.lane,
        };
        self.start(Kind::Parallel(parallel), looks);
    }

    fn check(&self, expected: Family) -> Outcome {
        let kind = self.open.last().map(|open| Family::of(&open.kind));
        (kind == Some(expected))
            .then_some(())
            .ok_or(expected.reason())
    }

    fn next_arm(&mut self, next: Arm) -> Outcome {
        self.check(Family::If)?;
        let link = self.next.clone();
        let Some(Open {
            kind:
                Kind::If {
                    condition,
                    has_else: false,
                },
            block,
            ..
        }) = self.open.last_mut()
        else {
            return Err("this branch after an else");
        };
        let done = std::mem::replace(&mut condition.last, next);
        condition.arms.push(Arm {
            block: renew(block),
            after: Some(link),
            ..done
        });
        self.next = Link::default();
        Ok(())
    }

    fn last_arm(&mut self, guard: Link) -> Outcome {
        let link = self.next.clone();
        self.next_arm(Arm {
            guard,
            ..Arm::default()
        })?;
        if let Some(Open {
            kind: Kind::If {
                condition,
                has_else,
            },
            ..
        }) = self.open.last_mut()
        {
            *has_else = true;
            if let Some(last) = condition.arms.last_mut() {
                last.out = link;
            }
        }
        Ok(())
    }

    fn next_case(&mut self, label: String) -> Outcome {
        self.check(Family::Switch)?;
        let label = Link::of_label(Some(label).filter(|label| !label.is_empty()));
        let next = Arm {
            guard: label.clone(),
            incoming: label,
            ..Arm::default()
        };
        let link = std::mem::take(&mut self.next);
        if let Some(Open {
            kind: Kind::Switch { choice, arm },
            block,
            ..
        }) = self.open.last_mut()
            && let Some(last) = arm.replace(Box::new(next))
        {
            choice.cases.push(Arm {
                block: renew(block),
                after: Some(link),
                ..*last
            });
        }
        Ok(())
    }

    fn next_branch(&mut self, expected: Family) -> Outcome {
        self.check(expected)?;
        let (link, lane) = (std::mem::take(&mut self.next), self.lane);
        if let Some(Open {
            kind: Kind::Parallel(parallel),
            block,
            ..
        }) = self.open.last_mut()
        {
            parallel.branches.push(Block {
                out: Some(link),
                ..renew(block)
            });
            parallel.lane_out = lane;
        }
        Ok(())
    }

    fn go_back(&mut self, backward: Backward, arrows: [Link; 2]) -> Outcome {
        match self.open.last_mut().map(|open| &mut open.kind) {
            Some(Kind::Repeat(repeat)) => {
                repeat.backward = Some(backward);
                repeat.back = arrows;
            }
            Some(Kind::While(repeated)) => {
                repeated.backward = Some(backward);
                repeated.back = arrows;
            }
            _ => return Err("this backward outside a loop"),
        }
        Ok(())
    }

    /// Closes what the document left open.
    pub fn finish(mut self) -> Activity {
        while let Some(mut open) = self.open.pop() {
            if let Kind::Repeat(repeat) = &mut open.kind
                && repeat.back[0].is_none()
            {
                repeat.back[0] = self.next.clone();
            }
            self.push_closed(open);
        }
        if let Some(What::Repeat(repeat)) = self.root.steps.last_mut().map(|step| &mut step.what) {
            repeat.is_final = true;
        }
        let mut seen = std::collections::HashSet::new();
        let warnings = self
            .warnings
            .into_iter()
            .filter(|warning| seen.insert(warning.clone()))
            .collect();
        Activity {
            root: self.root,
            lanes: self.lanes,
            warnings,
        }
    }
}

/// The filled block, and an empty one in its place.
fn renew(block: &mut Block) -> Block {
    let fresh = Block {
        lane: block.lane,
        ..Block::default()
    };
    std::mem::replace(block, fresh)
}

impl Open {
    fn end(&mut self, (core, looks): (Core, Looks), next: Link, lane: Option<usize>) {
        match (&mut self.kind, core) {
            (
                Kind::If {
                    condition,
                    has_else,
                },
                _,
            ) => {
                condition.last.out = next.clone();
                if !*has_else {
                    let done = std::mem::take(&mut condition.last);
                    condition.arms.push(Arm {
                        block: renew(&mut self.block),
                        ..done
                    });
                    *has_else = true;
                }
                condition.last.after = Some(next);
                condition.last.fill = looks.fill;
            }
            (Kind::Switch { choice, arm }, _) => {
                if let Some(arm) = arm {
                    arm.after = Some(next);
                    arm.fill = looks.fill.clone();
                }
                let start = std::mem::take(&mut choice.end_looks);
                choice.end_looks = Looks {
                    fill: looks.fill.or(start.fill),
                    line: looks.line.or(start.line),
                    text: looks.text.or(start.text),
                    ..start
                };
            }
            (Kind::While(repeated), Core::EndWhile(out)) => {
                if repeated.backward.is_none() {
                    repeated.back = [next.clone(), next];
                }
                repeated.out.label = out;
            }
            (Kind::Repeat(repeat), Core::RepeatWhile { asked, out, arrow }) => {
                if let Some((style, text)) = arrow {
                    repeat.back[0] = Link {
                        strands: read_strands(&style),
                        label: Some(text.unwrap_or_default()),
                    };
                }
                **repeat = Repeat {
                    test: asked.test,
                    yes: asked.value,
                    out,
                    test_looks: looks,
                    last: next,
                    lane_out: lane,
                    ..std::mem::take(repeat)
                };
            }
            (Kind::Parallel(parallel), core) => {
                if let Core::EndFork { join, label } = core {
                    parallel.kind = ParallelKind::Fork(join);
                    parallel.label = label;
                }
                parallel.lane_out = lane;
                self.block.out = Some(next);
            }
            _ => {}
        }
    }

    fn into_step(self) -> Step {
        let Self {
            kind,
            mut block,
            link,
            lane,
            looks,
            notes,
        } = self;
        let what = match kind {
            Kind::If {
                mut condition,
                has_else,
            } => {
                if !has_else {
                    let done = std::mem::take(&mut condition.last);
                    condition.arms.push(Arm {
                        block: renew(&mut block),
                        ..done
                    });
                }
                condition.last.block = block;
                What::If(condition)
            }
            Kind::Switch { mut choice, arm } => {
                choice.cases.extend(arm.map(|arm| Arm { block, ..*arm }));
                What::Switch(choice)
            }
            Kind::While(repeated) => What::While(Box::new(While { block, ..*repeated })),
            Kind::Repeat(repeat) => What::Repeat(Box::new(Repeat { block, ..*repeat })),
            Kind::Parallel(mut parallel) => {
                parallel.branches.push(block);
                What::Parallel(parallel)
            }
            Kind::Group { symbol, title } => What::Group(Group {
                symbol,
                title,
                block,
            }),
        };
        Step {
            what,
            link,
            lane,
            notes,
            looks,
            fate: Fate::Flows,
        }
    }

    fn add_note(&mut self, note: Note) {
        let is_empty = self.block.steps.is_empty();
        match &mut self.kind {
            Kind::Repeat(repeat) if repeat.backward.is_some() => {
                repeat
                    .backward
                    .iter_mut()
                    .for_each(|backward| backward.notes.push(note.clone()));
            }
            Kind::Group { .. } if is_empty => self.notes = vec![note],
            Kind::If { .. } | Kind::Switch { .. } | Kind::While(_) if is_empty => {
                self.notes.push(note)
            }
            _ => note_block(&mut self.block, note),
        }
    }
}

/// The note belongs to the last step.
fn note_block(block: &mut Block, note: Note) {
    match block.steps.last_mut() {
        Some(step) => note_step(step, note),
        None => block.notes.push(note),
    }
}

fn note_step(step: &mut Step, note: Note) {
    let inner = match &mut step.what {
        What::Repeat(repeat) => match &mut repeat.backward {
            Some(backward) => return backward.notes.push(note),
            None => return note_block(&mut repeat.block, note),
        },
        What::Parallel(Parallel {
            kind: ParallelKind::Split,
            branches,
            ..
        }) => {
            return branches
                .last_mut()
                .map_or((), |branch| note_block(branch, note));
        }
        What::Switch(choice) => choice.cases.last_mut().map(|arm| &mut arm.block),
        What::While(repeated) => Some(&mut repeated.block),
        What::Group(group) => {
            if group.block.steps.is_empty() {
                step.notes.clear();
            }
            Some(&mut group.block)
        }
        _ => None,
    };
    match inner.filter(|block| !block.steps.is_empty()) {
        Some(block) => note_block(block, note),
        None => step.notes.push(note),
    }
}

/// Nothing follows the last step; `false` where the flow cannot be cut.
fn kill_block(block: &mut Block) -> bool {
    let Some(last) = block.steps.last_mut() else {
        return false;
    };
    match &mut last.what {
        What::Action { .. } | What::Spot(_) | What::While(_) | What::Repeat(_) => {
            last.fate = Fate::Detached;
            true
        }
        What::If(condition) => {
            let ends = condition
                .arms
                .first_mut()
                .into_iter()
                .chain([&mut condition.last]);
            let mut ends = ends.filter(|arm| !arm.block.steps.is_empty());
            ends.all(|arm| kill_block(&mut arm.block))
        }
        What::Switch(choice) => choice
            .cases
            .last_mut()
            .is_some_and(|arm| kill_block(&mut arm.block)),
        What::Parallel(parallel) => parallel.branches.last_mut().is_some_and(kill_block),
        What::Group(group) => kill_block(&mut group.block),
        _ => false,
    }
}

const fn can_come_before_lanes(core: &Core) -> bool {
    matches!(
        core,
        Core::Lane { .. }
            | Core::Label(_)
            | Core::Goto(_)
            | Core::Split
            | Core::Arrow { .. }
            | Core::ArrowColor
            | Core::Note { .. }
            | Core::Nothing
    )
}

/// Where a colour in front was the syntax of old, and has no effect any more.
const fn ignores_lead(core: &Core) -> bool {
    matches!(
        core,
        Core::Action(_)
            | Core::If(_)
            | Core::ElseIf { .. }
            | Core::Switch(_)
            | Core::While(_)
            | Core::Repeat(_)
    )
}

/// The words that once closed groups.
fn find_old_end(text: &str) -> Option<&str> {
    let words = text.trim().trim_end_matches(';').trim_end();
    let is_old = ["end group", "endgroup", "group end", "groupend"]
        .iter()
        .any(|end| words.eq_ignore_ascii_case(end));
    is_old.then_some(words)
}

fn warn(line: &Line) -> Vec<String> {
    if let Core::Open {
        header: Some(header),
        ..
    } = &line.core
    {
        return vec![format!(
            "Missing '{{': write '{header} {{' and close it with '}}'"
        )];
    }
    if !ignores_lead(&line.core) {
        return Vec::new();
    }
    let lead = line.lead.iter();
    lead.filter_map(|extra| match extra {
        Extra::Color(color) => Some(warn_of_color(&line.core, color)),
        Extra::Stereotype(name) => {
            let Core::Action(text) = &line.core else {
                return None;
            };
            Some(format!("The stereotype <<{name}>> before the ':' is ignored: write ':{text}; <<{name}>>' instead"))
        }
        Extra::Link(_) => None,
    })
    .collect()
}

fn warn_of_color(core: &Core, color: &str) -> String {
    const OUTDATED: &str = "This syntax is deprecated";
    match core {
        Core::Action(text) if text.contains('\n') => {
            format!("{OUTDATED}, you must add <<{color}>> at the end of the line, after the ';'")
        }
        Core::Action(text) => format!(
            "{OUTDATED} and the color is ignored: write ':{text}; <<{color}>>' instead of '{color}:{text};'"
        ),
        Core::Repeat(text) => {
            let repeat = text
                .as_ref()
                .map_or("repeat".to_owned(), |text| format!("repeat :{text};"));
            format!(
                "{OUTDATED} and the color is ignored: write '{repeat} <<{color}>>' instead of '{color}:{repeat}'"
            )
        }
        _ => format!("{OUTDATED}, you must add <<{color}>> at the end of the line"),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    If,
    Switch,
    While,
    Repeat,
    Fork,
    Split,
    Group,
}

impl Family {
    fn of(kind: &Kind) -> Self {
        match kind {
            Kind::If { .. } => Self::If,
            Kind::Switch { .. } => Self::Switch,
            Kind::While(_) => Self::While,
            Kind::Repeat(_) => Self::Repeat,
            Kind::Parallel(Parallel {
                kind: ParallelKind::Split,
                ..
            }) => Self::Split,
            Kind::Parallel(_) => Self::Fork,
            Kind::Group { .. } => Self::Group,
        }
    }

    fn reason(self) -> &'static str {
        match self {
            Self::If => "this line without its if",
            Self::Switch => "this line without its switch",
            Self::While => "this line without its while",
            Self::Repeat => "this line without its repeat",
            Self::Fork => "this line without its fork",
            Self::Split => "this line without its split",
            Self::Group => "this line without its group",
        }
    }
}

/// `-[style]-> text` or only the text.
fn read_label(text: Option<String>) -> Link {
    let arrow = text.as_deref().and_then(super::lexer::read_arrow);
    match (arrow, text) {
        (Some((style, used)), Some(text)) => Link {
            strands: read_strands(&style),
            label: Some(text[used..].to_owned()),
        },
        (_, text) => Link::of_label(text),
    }
}

/// `#red,dashed;#blue`: one strand for each part.
pub(super) fn read_strands(style: &str) -> Vec<Strand> {
    const MOST: usize = 16;
    let parts = style.split(';').filter(|part| !part.trim().is_empty());
    let read = |part: &str| {
        part.split(',').fold(Strand::default(), |strand, word| {
            let stroke = match word.trim().to_ascii_lowercase().as_str() {
                "bold" => Stroke::Bold,
                "dashed" => Stroke::Dashed,
                "dotted" => Stroke::Dotted,
                "hidden" => Stroke::Hidden,
                "plain" => Stroke::Normal,
                name => {
                    let color = read_color(name).or(strand.color);
                    return Strand { color, ..strand };
                }
            };
            Strand { stroke, ..strand }
        })
    };
    parts.take(MOST).map(read).collect()
}

fn find_outline(looks: &Looks) -> Outline {
    let mut names = looks.stereotypes.iter();
    names
        .find_map(|name| Outline::find(name))
        .unwrap_or_default()
}

fn read_looks(extras: &[Extra]) -> Looks {
    extras
        .iter()
        .fold(Looks::default(), |looks, extra| match extra {
            Extra::Color(color) => paint(looks, color),
            Extra::Stereotype(text) => {
                let names = text.split(">>").map(|name| {
                    let name = name.trim();
                    name.trim_start_matches("<<").trim()
                });
                names
                    .filter(|name| !name.is_empty())
                    .fold(looks, |looks, name| match name.starts_with('#') {
                        true => paint(looks, name),
                        false => with_stereotype(looks, name),
                    })
            }
            Extra::Link(text) => Looks {
                link: read_link(text),
                ..looks
            },
        })
}

fn with_stereotype(looks: Looks, name: &str) -> Looks {
    let mut stereotypes = looks.stereotypes;
    stereotypes.push(name.to_owned());
    Looks {
        stereotypes,
        ..looks
    }
}

/// `#back` or `#back;line:color;text:color`.
fn paint(looks: Looks, text: &str) -> Looks {
    let parts = text.split(';').filter_map(|part| part.split_once(':'));
    let find = |name: &str| {
        let mut parts = parts.clone();
        let found = parts.find(|(key, _)| key.trim_start_matches('#').trim() == name)?;
        read_color(found.1)
    };
    Looks {
        fill: read_brush(text).or(looks.fill),
        line: find("line").or(looks.line),
        text: find("text").or(looks.text),
        ..looks
    }
}
