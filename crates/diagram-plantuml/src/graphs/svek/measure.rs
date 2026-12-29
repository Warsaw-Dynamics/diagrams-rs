//! What the texts of lines ask of the whole graph, and the order the lines are written in.
//! Follows PlantUML MIT Bibliotekon.addLine and SvekEdge. Copyright 2009-2024 Arnaud Roques.
use super::plan::{Line, Plan, Size};

/// Long texts move nodes and ranks apart by this part of their size.
const SPREAD: f64 = 10.;

impl Plan {
    /// Lines within a rank come with a labelled one before the bare ones between the same ends.
    pub fn ordered_lines(&self) -> Vec<&Line> {
        let mut ordered: Vec<&Line> = Vec::with_capacity(self.lines.len());
        for line in &self.lines {
            let is_bare_twin = |other: &&Line| {
                other.length == 1 && other.label.is_none() && other.joins_same(line)
            };
            let place = (line.length == 1 && line.label.is_some())
                .then(|| ordered.iter().position(is_bare_twin))
                .flatten();
            ordered.insert(place.unwrap_or(ordered.len()), line);
        }
        ordered
    }

    /// The room between nodes that lines within a rank need.
    pub fn widest_level_line(&self) -> f64 {
        self.find_most(|line| (line.length == 1).then(|| line.sum_texts(|size| size.width)))
    }

    /// The room between ranks that all other lines need.
    pub fn highest_steep_line(&self) -> f64 {
        self.find_most(|line| (line.length != 1).then(|| line.sum_texts(|size| size.height)))
    }

    fn find_most(&self, measure: impl Fn(&Line) -> Option<f64>) -> f64 {
        let needs = self.lines.iter().map(|line| match line.is_loop() {
            true => line.head_margin,
            false => measure(line).map_or(0., |texts| texts + line.head_margin),
        });
        needs.fold(0., f64::max) / SPREAD
    }
}

impl Line {
    fn is_loop(&self) -> bool {
        self.tail.target == self.head.target
    }

    fn joins_same(&self, other: &Self) -> bool {
        let (tail, head) = (self.tail.target, self.head.target);
        (tail, head) == (other.tail.target, other.head.target)
            || (head, tail) == (other.tail.target, other.head.target)
    }

    fn sum_texts(&self, side: impl Fn(Size) -> f64) -> f64 {
        let texts = [self.label, self.tail.text, self.head.text];
        texts.into_iter().flatten().map(side).sum()
    }
}
