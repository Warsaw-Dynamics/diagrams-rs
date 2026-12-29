//! Grows a tree from the lines of its diagram. Follows PlantUML MIT mindmap.MindMapDiagram,
//! mindmap.Branch and wbs.WBSDiagram. Copyright 2009-2024 Arnaud Roques.
use super::{
    lexer::{closes_block, opens_block},
    syntax::{Axis, Family, Line, Link, Node, Shape, Side},
};
use crate::{
    RenderError,
    kit::{
        Input,
        draw::Sketch,
        report::{Report, Statement, list_statements},
    },
    parser,
    scene::{Brush, Color},
    style::Query,
};
use std::borrow::Cow;

/// A node in its place. The root has level 0 and no parent.
pub(super) struct Idea {
    pub label: String,
    pub shape: Shape,
    pub color: Option<Brush>,
    pub stereotypes: Vec<String>,
    pub level: usize,
    pub side: Side,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    code: Option<String>,
}

/// An arrow between two nodes of a work breakdown structure.
pub(super) struct Arrow {
    pub from: usize,
    pub to: usize,
    pub color: Option<Color>,
    pub stereotypes: Vec<String>,
}

#[derive(Default)]
pub(super) struct Tree {
    pub ideas: Vec<Idea>,
    pub roots: Vec<usize>,
    pub arrows: Vec<Arrow>,
    pub axis: Axis,
}

impl Tree {
    /// What the styles of a document know the idea as, in a diagram called `diagram`.
    pub fn describe(&self, diagram: &str, idea: usize) -> Query {
        let idea = &self.ideas[idea];
        let place = match (idea.level, idea.children.is_empty()) {
            (0, _) => Some("rootNode"),
            (_, true) => Some("leafNode"),
            _ => None,
        };
        let boxless = (idea.shape == Shape::Bare).then_some("boxless");
        let names = [Some("node"), place, boxless].into_iter().flatten();
        let names: Vec<&str> = [diagram].into_iter().chain(names).collect();
        Query::new(&names)
            .with_stereotypes(&idea.stereotypes)
            .at_depth(idea.level)
    }

    /// The idea and everything above it, the nearest first.
    pub fn climb(&self, idea: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(idea), |idea| self.ideas[*idea].parent)
    }
}

pub(super) struct Builder<'s, 'c, 'b> {
    pub family: Family,
    pub sketch: &'s mut Sketch<'c, 'b>,
    tree: Tree,
    /// The last node of every level, on the left and on the right.
    stacks: [Vec<usize>; 2],
    side: Side,
    first_marker: Option<String>,
    /// How many marks a level takes in a mind map, once known.
    step: usize,
}

impl<'s, 'c, 'b> Builder<'s, 'c, 'b> {
    /// Reads the whole diagram; returns its tree and what to tell about the lines left out.
    pub fn read(
        family: Family,
        input: &Input<'_>,
        sketch: &'s mut Sketch<'c, 'b>,
    ) -> Result<(Tree, Vec<String>), RenderError> {
        let mut builder = Self {
            family,
            sketch,
            tree: Tree::default(),
            stacks: [Vec::new(), Vec::new()],
            side: Side::Right,
            first_marker: None,
            step: 0,
        };
        let mut report = Report::default();
        let statements = list_statements(&input.body);
        for (statement, text) in join_blocks(&statements, family) {
            if text.trim().is_empty() {
                continue;
            }
            builder.sketch.context.budget.charge(text.len())?;
            let result = match parser::tree::parse(&text, family) {
                Ok(line) => builder.apply(line, statement, &mut report)?,
                Err(reason) => Err(reason),
            };
            match result {
                Ok(()) => report.understand(),
                Err(reason) => report.leave_out(statement, reason),
            }
        }
        let messages = report.finish(input.body.document)?;
        Ok((builder.tree, messages))
    }

    /// The outer error ends the diagram, the inner one is why the line is left out.
    fn apply(
        &mut self,
        line: Line<'_>,
        statement: Statement<'_>,
        report: &mut Report,
    ) -> Result<Result<(), String>, RenderError> {
        match (line, self.family) {
            (Line::Node(node), Family::Mindmap) => self.add_to_map(&node, statement, report)?,
            (Line::Node(node), Family::Wbs) => return self.add_to_wbs(&node, statement, report),
            (Line::Link(link), Family::Wbs) => return Ok(self.connect(&link)),
            (Line::Grow(axis), Family::Mindmap) => self.tree.axis = axis,
            (Line::Turn(side), Family::Mindmap) => self.side = side,
            _ => return Ok(Err("there is no such command in this diagram".into())),
        }
        Ok(Ok(()))
    }

    fn add_to_map(
        &mut self,
        node: &Node<'_>,
        statement: Statement<'_>,
        report: &mut Report,
    ) -> Result<(), RenderError> {
        let side = match node.marker {
            marker if marker.contains('-') => Side::Left,
            marker if marker.contains(['+', '0']) => Side::Right,
            _ => self.side,
        };
        let marks = match (self.tree.roots.is_empty(), node.marker.trim()) {
            (true, _) => {
                self.first_marker = Some(node.marker.to_owned());
                0
            }
            (_, "0") => 0,
            _ => self.count_marks(node.marker),
        };
        if marks == 0 {
            let root = self.add(node, None, (0, side))?;
            self.stacks = [vec![root], vec![root]];
            return Ok(());
        }
        if self.step == 0 {
            self.step = marks;
        }
        self.hang(node, (marks.div_ceil(self.step), side), statement, report)
    }

    fn add_to_wbs(
        &mut self,
        node: &Node<'_>,
        statement: Statement<'_>,
        report: &mut Report,
    ) -> Result<Result<(), String>, RenderError> {
        let warnings = &mut self.sketch.scene.warnings;
        let warning = node
            .warning
            .iter()
            .filter(|warning| !warnings.contains(warning))
            .cloned();
        warnings.extend(warning.collect::<Vec<_>>());
        let by_marker = if node.marker.contains('-') {
            Side::Left
        } else {
            Side::Right
        };
        let side = node.side.unwrap_or(by_marker);
        if self.tree.roots.is_empty() {
            self.first_marker = Some(node.marker.to_owned());
            let root = self.add(node, None, (0, side))?;
            self.stacks = [vec![root], vec![root]];
            return Ok(Ok(()));
        }
        let level = self.count_marks(node.marker);
        if level == 0 {
            return Ok(Err("there is a root already".into()));
        }
        self.hang(node, (level, side), statement, report)?;
        // Both sides go on from the same node.
        let last = self.stacks[side as usize].clone();
        self.stacks = [last.clone(), last];
        Ok(Ok(()))
    }

    /// The level a marker stands for; spaces before it count when the first marker comes after them.
    fn count_marks(&self, marker: &str) -> usize {
        let marker = if marker.ends_with("**") {
            marker.trim()
        } else {
            marker
        };
        let marker = marker.replace('\t', " ");
        let first = self.first_marker.as_deref().unwrap_or_default();
        let is_indented = marker.contains(' ') && marker.trim().len() > 1;
        if marker.contains(' ') && marker.ends_with(first)
            || is_indented && marker.starts_with(first)
        {
            return marker.len() - first.len();
        }
        marker.len() - 1
    }

    /// Adds `node` below the last one of the level above.
    fn hang(
        &mut self,
        node: &Node<'_>,
        (level, side): (usize, Side),
        statement: Statement<'_>,
        report: &mut Report,
    ) -> Result<(), RenderError> {
        self.sketch.context.budget.depth(level)?;
        let deepest = self.stacks[side as usize].len();
        if level > deepest {
            report.remark(
                statement.line,
                format!("{:?} skips a level and moves up", node.label),
            );
        }
        let level = level.min(deepest);
        let parent = self.stacks[side as usize][level - 1];
        let idea = self.add(node, Some(parent), (level, side))?;
        let stack = &mut self.stacks[side as usize];
        stack.truncate(level);
        stack.push(idea);
        Ok(())
    }

    fn add(
        &mut self,
        node: &Node<'_>,
        parent: Option<usize>,
        (level, side): (usize, Side),
    ) -> Result<usize, RenderError> {
        self.sketch.context.budget.item()?;
        let index = self.tree.ideas.len();
        self.tree.ideas.push(Idea {
            label: self.trim_label(node).to_owned(),
            shape: node.shape,
            color: node.color.and_then(|color| self.sketch.brush(color)),
            stereotypes: node.stereotypes.iter().map(ToString::to_string).collect(),
            level,
            side,
            parent,
            children: Vec::new(),
            code: node.code.map(str::to_owned),
        });
        match parent {
            Some(parent) => self.tree.ideas[parent].children.push(index),
            None => self.tree.roots.push(index),
        }
        Ok(index)
    }

    /// Spaces at the end of a text take room, except before the stereotype of a work package.
    fn trim_label<'n>(&self, node: &'n Node<'_>) -> &'n str {
        match self.family {
            Family::Wbs if !node.stereotypes.is_empty() && !node.label.contains('\n') => {
                node.label.trim_end()
            }
            _ => &node.label,
        }
    }

    fn connect(&mut self, link: &Link<'_>) -> Result<(), String> {
        let find = |code: &str| {
            let ideas = self.tree.ideas.iter();
            let found = ideas
                .rev()
                .position(|idea| idea.code.as_deref() == Some(code));
            let missing = || format!("no node is called {code:?}");
            found
                .map(|index| self.tree.ideas.len() - 1 - index)
                .ok_or_else(missing)
        };
        let arrow = Arrow {
            from: find(link.from)?,
            to: find(link.to)?,
            color: link.color.and_then(|color| self.sketch.color(color)),
            stereotypes: link.stereotypes.iter().map(ToString::to_string).collect(),
        };
        self.tree.arrows.push(arrow);
        Ok(())
    }
}

/// Joins the lines of a node whose text goes on until a `;`.
fn join_blocks<'d>(
    statements: &[Statement<'d>],
    family: Family,
) -> Vec<(Statement<'d>, Cow<'d, str>)> {
    let mut joined = Vec::with_capacity(statements.len());
    let ends: Vec<usize> = (0..statements.len())
        .filter(|index| closes_block(statements[*index].text))
        .collect();
    let mut index = 0;
    while let Some(statement) = statements.get(index) {
        let end = ends[ends.partition_point(|end| *end <= index)..].first();
        let end = end.filter(|_| opens_block(statement.text, family));
        let text = match end {
            Some(end) => {
                let lines = statements[index..=*end].iter().map(|line| line.text);
                Cow::Owned(lines.collect::<Vec<_>>().join("\n"))
            }
            None => Cow::Borrowed(statement.text),
        };
        joined.push((*statement, text));
        index = end.copied().unwrap_or(index) + 1;
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_join_a_text_up_to_its_semicolon() {
        // given
        let source = ["* a", "**:one", "two;x", "three; <<s>>", "**:open", "** b"];
        let statements: Vec<_> = source
            .iter()
            .enumerate()
            .map(|(index, text)| Statement {
                text,
                line: index + 1,
            })
            .collect();
        // when
        let joined = join_blocks(&statements, Family::Mindmap);
        // then
        let read: Vec<_> = joined
            .iter()
            .map(|(statement, text)| (statement.line, text.as_ref()))
            .collect();
        assert_eq!(
            read,
            [
                (1, "* a"),
                (2, "**:one\ntwo;x\nthree; <<s>>"),
                (5, "**:open"),
                (6, "** b"),
            ]
        );
    }
}
