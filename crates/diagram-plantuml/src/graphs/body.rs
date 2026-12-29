//! Texts parted by lines: the bodies of classes and objects, and the texts of elements and notes.
//! Follows PlantUML MIT cucadiagram.BodyEnhanced1, BodyEnhanced2 and klimt.shape.TextBlockLineBefore.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    block::{Block, reserve},
    figure::Anchor,
    members::{Divider, read_divider},
    rules::Rule,
    typeset::{Manner, Typesetter},
};
use crate::{
    RenderError,
    style::{setting::Alignment, sheet::Style},
    text::embedded,
};

/// The room that a title on a line needs besides its text.
const TITLE_ROOM: f64 = 8.;
pub(super) const BESIDE_MEMBERS: f64 = 6.;
const BELOW_LINE: f64 = 4.;

/// One part of a body, with its margins.
pub(super) struct Compartment {
    pub block: Block,
    /// On the line above the part.
    pub title: Block,
    pub divider: Divider,
    pub anchors: Vec<Anchor>,
}

/// What a compartment holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Content {
    Members,
    Tree,
    Table,
    /// The text of an element, which has margins of its own.
    Text,
}

impl Compartment {
    pub fn around(block: Block, content: Content, (divider, title): (Divider, Block)) -> Self {
        let left = if content == Content::Members {
            BESIDE_MEMBERS
        } else {
            0.
        };
        let half = title.height / 2.;
        let margins = match (content, divider) {
            (Content::Table, _) => [0., 10., 5., 10.],
            (Content::Tree, _) => [0.; 4],
            (_, Divider::Absent) => [0., left, 0., left],
            _ if title.is_empty() => [BELOW_LINE, left, BELOW_LINE, left],
            _ => [half, BESIDE_MEMBERS, BELOW_LINE, left],
        };
        let block = block.framed(margins);
        let size = (block.width, block.height);
        let is_measured = content != Content::Tree && block.width > 0. && margins != [0.; 4];
        Self {
            // PlantUML counts the space around a part as drawn.
            block: block.with(is_measured.then(|| reserve((0., 0.), size))),
            title,
            divider,
            anchors: Vec::new(),
        }
    }

    /// Where the contents begin, below the line.
    pub fn inset(&self) -> f64 {
        match self.divider {
            Divider::Absent => 0.,
            _ if self.title.is_empty() => BELOW_LINE,
            _ => self.title.height / 2.,
        }
    }

    pub fn width(&self) -> f64 {
        let title = match self.title.is_empty() {
            true => 0.,
            false => self.title.width + TITLE_ROOM,
        };
        self.block.width.max(title)
    }

    pub fn height(&self) -> f64 {
        self.block.height.max(self.title.height) + self.title.height / 2.
    }
}

/// The compartments below each other, `width` wide, and what links may end at.
pub(super) fn stack(
    parts: Vec<Compartment>,
    (width, side): (f64, Alignment),
    style: &Style,
) -> (Block, Vec<Anchor>) {
    let mut whole = Block::space(width, 0.);
    let mut anchors = Vec::new();
    for part in parts {
        let below = whole.height + part.height();
        let half = part.title.height / 2.;
        let top = whole.height + half;
        anchors.extend(part.anchors.into_iter().map(|anchor| Anchor {
            y: anchor.y + top,
            ..anchor
        }));
        whole
            .shapes
            .extend(part.block.aligned(width, side).at(0., top));
        whole.rules.push(Rule {
            y: top,
            divider: part.divider,
            title: part.title,
            style: style.clone(),
        });
        whole.height = below;
    }
    (whole, anchors)
}

/// A text between two lines that part it.
struct Passage {
    divider: Divider,
    title: String,
    lines: Vec<String>,
}

impl Typesetter<'_, '_> {
    /// Sets a text in which lines such as `--` or `== title ==` go from side to side, and part it like
    /// this content.
    pub fn set_body(
        &mut self,
        text: &str,
        (manner, style): (&Manner, &Style),
        content: Content,
    ) -> Result<Block, RenderError> {
        let passages = split_passages(text);
        if passages.len() == 1 {
            return self.set(&passages[0].lines.join("\n"), manner);
        }
        let mut parts = Vec::new();
        for passage in passages {
            parts.push(self.set_passage(&passage, manner, content)?);
        }
        let width = parts.iter().map(Compartment::width).fold(0., f64::max);
        Ok(stack(parts, (width, manner.align), style).0)
    }

    fn set_passage(
        &mut self,
        passage: &Passage,
        manner: &Manner,
        content: Content,
    ) -> Result<Compartment, RenderError> {
        let block = match passage.lines.is_empty() {
            true => Block::default(),
            false => self.set(&passage.lines.join("\n"), manner)?,
        };
        let title = self.set_divider_title(&passage.title, manner)?;
        Ok(Compartment::around(
            block,
            content,
            (passage.divider, title),
        ))
    }

    pub fn set_divider_title(
        &mut self,
        title: &str,
        manner: &Manner,
    ) -> Result<Block, RenderError> {
        if title.is_empty() {
            return Ok(Block::default());
        }
        let manner = manner.clone().aligned(Alignment::Left);
        self.set(
            title,
            &Manner {
                width: None,
                ..manner
            },
        )
    }
}

fn split_passages(text: &str) -> Vec<Passage> {
    let mut passages = vec![Passage {
        divider: Divider::Absent,
        title: String::new(),
        lines: Vec::new(),
    }];
    let mut nesting = 0usize;
    for line in split_lines(text) {
        let trimmed = line.trim();
        if embedded::has_diagram(trimmed) {
            nesting += 1;
        }
        match read_divider(&line).filter(|_| nesting == 0) {
            Some((divider, title)) => passages.push(Passage {
                divider,
                title: title.to_owned(),
                lines: Vec::new(),
            }),
            None => passages
                .iter_mut()
                .rev()
                .take(1)
                .for_each(|last| last.lines.push(line.clone())),
        }
        if trimmed == "}}" {
            nesting = nesting.saturating_sub(1);
        }
    }
    passages
}

/// At line feeds and at `\n`, but not at `\\n`. PlantUML forgets the side that `\l` and `\r` choose when it parts
/// a text.
fn split_lines(text: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        let next = letters.peek().copied();
        let is_break = letter == '\n' || (letter == '\\' && matches!(next, Some('n' | 'l' | 'r')));
        if is_break {
            if letter == '\\' {
                letters.next();
            }
            lines.push(String::new());
            continue;
        }
        let Some(line) = lines.last_mut() else {
            continue;
        };
        line.push(letter);
        if letter == '\\' {
            line.extend(letters.next());
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_part_a_text_at_lines_only() {
        // given
        let text = "one\\ntwo\n== title ==\nthree\\\\n";
        // when
        let passages = split_passages(text);
        // then
        let lines: Vec<_> = passages
            .iter()
            .map(|passage| passage.lines.join("|"))
            .collect();
        assert_eq!(lines, ["one|two", "three\\\\n"]);
        assert_eq!(
            (passages[1].divider, passages[1].title.as_str()),
            (Divider::Double, "title")
        );
    }
}
