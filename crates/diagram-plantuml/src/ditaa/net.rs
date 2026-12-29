//! Which characters form lines, and which of those lines close a shape.
use super::grid::{Cell, Grid};
use std::collections::{HashMap, HashSet};

/// Right, down, left and up, so that the next one is a turn to the right.
const STEPS: [(isize, isize); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];

/// Characters of lines with those they touch.
#[derive(Debug)]
pub(super) struct Net {
    /// In the order they are read.
    pub cells: Vec<Cell>,
    /// The neighbours of each cell, in the order of [`STEPS`].
    pub near: Vec<[Option<usize>; 4]>,
    indices: HashMap<Cell, usize>,
}

/// Links between cells, the lower index first.
pub(super) type Links = HashSet<(usize, usize)>;

pub(super) fn link_of(one: usize, other: usize) -> (usize, usize) {
    (one.min(other), one.max(other))
}

/// The cell next to `cell` in a direction.
pub(super) fn step(cell: Cell, direction: usize) -> Option<Cell> {
    let (down, right) = STEPS[direction];
    Some(Cell {
        row: cell.row.checked_add_signed(down)?,
        column: cell.column.checked_add_signed(right)?,
    })
}

/// The directions in which a character goes on.
fn arms(ch: char) -> [bool; 4] {
    match ch {
        '-' | '=' => [true, false, true, false],
        '|' | ':' => [false, true, false, true],
        '+' | '/' | '\\' | '*' => [true; 4],
        '<' => [true, false, false, false],
        '^' => [false, true, false, false],
        '>' => [false, false, true, false],
        'v' | 'V' => [false, false, false, true],
        _ => [false; 4],
    }
}

/// The way the tip of an arrow points.
pub(super) fn pointing(ch: char) -> Option<usize> {
    match ch {
        '>' => Some(0),
        'v' | 'V' => Some(1),
        '<' => Some(2),
        '^' => Some(3),
        _ => None,
    }
}

fn is_joint(ch: char) -> bool {
    matches!(ch, '+' | '/' | '\\' | '*')
}

/// A `v` inside a word is no arrow.
fn is_letter(grid: &Grid, cell: Cell) -> bool {
    let is_word = |direction| step(cell, direction).is_some_and(|at| grid.at(at).is_alphanumeric());
    matches!(grid.at(cell), 'v' | 'V') && (is_word(0) || is_word(2))
}

/// Whether the line at `cell` goes on in `direction`. Two joints side by side, as in `C++`, are a
/// line only when one of them has a line across.
fn is_linked(grid: &Grid, cell: Cell, direction: usize) -> bool {
    let Some(next) = step(cell, direction) else {
        return false;
    };
    let (from, to) = (grid.at(cell), grid.at(next));
    if !arms(from)[direction] || !arms(to)[(direction + 2) % 4] {
        return false;
    }
    if is_letter(grid, cell) || is_letter(grid, next) {
        return false;
    }
    let has_line = |cell, direction| {
        let ch = step(cell, direction).map_or(' ', |at| grid.at(at));
        !is_joint(ch) && arms(ch)[direction]
    };
    let has_side =
        |cell| has_line(cell, (direction + 1) % 4) || has_line(cell, (direction + 3) % 4);
    !(is_joint(from) && is_joint(to)) || has_side(cell) || has_side(next)
}

impl Net {
    pub fn connect(grid: &Grid) -> Self {
        let columns = |(row, chars): (usize, &Vec<char>)| {
            (0..chars.len()).map(move |column| Cell { row, column })
        };
        let cells = grid.rows.iter().enumerate().flat_map(columns);
        let is_line = |cell: &Cell| (0..4).any(|direction| is_linked(grid, *cell, direction));
        let cells: Vec<_> = cells.filter(is_line).collect();
        let indices: HashMap<_, _> = cells
            .iter()
            .enumerate()
            .map(|(at, cell)| (*cell, at))
            .collect();
        let find = |cell: Cell, direction: usize| {
            let next = step(cell, direction).filter(|_| is_linked(grid, cell, direction));
            next.and_then(|next| indices.get(&next).copied())
        };
        let near = cells
            .iter()
            .map(|cell| [0, 1, 2, 3].map(|to| find(*cell, to)));
        Self {
            near: near.collect(),
            cells,
            indices,
        }
    }

    pub fn holds(&self, cell: Cell) -> bool {
        self.indices.contains_key(&cell)
    }

    /// Links that are part of no loop: the lines between shapes.
    pub fn find_bridges(&self) -> Links {
        let mut search = Search {
            order: vec![0; self.cells.len()],
            lowest: vec![0; self.cells.len()],
            count: 0,
            bridges: Links::new(),
        };
        for start in 0..self.cells.len() {
            if search.order[start] == 0 {
                search.visit(self, start);
            }
        }
        search.bridges
    }

    /// The innermost loops of the links that are not `bridges`, each clockwise.
    pub fn find_loops(&self, bridges: &Links) -> Vec<Vec<usize>> {
        let mut seen = vec![[false; 4]; self.cells.len()];
        let mut loops = Vec::new();
        for start in 0..self.cells.len() {
            for direction in 0..4 {
                if !seen[start][direction] && self.follow(start, direction, bridges).is_some() {
                    loops.push(self.walk((start, direction), bridges, &mut seen));
                }
            }
        }
        loops.retain(|cells| self.doubled_area(cells) > 0);
        loops
    }

    fn follow(&self, from: usize, direction: usize, bridges: &Links) -> Option<usize> {
        self.near[from][direction].filter(|to| !bridges.contains(&link_of(from, *to)))
    }

    /// Goes round a loop, always keeping to the right.
    fn walk(&self, start: (usize, usize), bridges: &Links, seen: &mut [[bool; 4]]) -> Vec<usize> {
        let mut cells = Vec::new();
        let (mut at, mut direction) = start;
        while !seen[at][direction] {
            seen[at][direction] = true;
            cells.push(at);
            let Some(next) = self.follow(at, direction, bridges) else {
                break;
            };
            at = next;
            let turns = [1, 0, 3, 2].map(|turn| (direction + turn) % 4);
            let turn = turns
                .into_iter()
                .find(|turn| self.follow(at, *turn, bridges).is_some());
            direction = turn.unwrap_or(direction);
        }
        cells
    }

    /// Positive for a clockwise loop.
    fn doubled_area(&self, cells: &[usize]) -> i64 {
        let place = |at: usize| {
            let cell = self.cells[at];
            (cell.column as i64, cell.row as i64)
        };
        let next = cells.iter().cycle().skip(1);
        let sides = cells
            .iter()
            .zip(next)
            .map(|(&from, &to)| (place(from), place(to)));
        sides.map(|(from, to)| from.0 * to.1 - to.0 * from.1).sum()
    }
}

/// A depth-first search that finds bridges, without recursion.
struct Search {
    /// When a cell was reached, from 1.
    order: Vec<usize>,
    /// The earliest cell reachable from below.
    lowest: Vec<usize>,
    count: usize,
    bridges: Links,
}

impl Search {
    fn visit(&mut self, net: &Net, start: usize) {
        self.enter(start);
        let mut path = vec![(start, None, 0)];
        while let Some((at, parent, direction)) = path.pop() {
            if direction == 4 {
                self.leave(at, parent);
                continue;
            }
            path.push((at, parent, direction + 1));
            match net.near[at][direction] {
                Some(next) if Some(next) == parent => {}
                Some(next) if self.order[next] > 0 => {
                    self.lowest[at] = self.lowest[at].min(self.order[next]);
                }
                Some(next) => {
                    self.enter(next);
                    path.push((next, Some(at), 0));
                }
                None => {}
            }
        }
    }

    fn enter(&mut self, at: usize) {
        self.count += 1;
        self.order[at] = self.count;
        self.lowest[at] = self.count;
    }

    fn leave(&mut self, at: usize, parent: Option<usize>) {
        let Some(parent) = parent else { return };
        self.lowest[parent] = self.lowest[parent].min(self.lowest[at]);
        if self.lowest[at] > self.order[parent] {
            self.bridges.insert(link_of(at, parent));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loops(text: &str) -> (Vec<usize>, usize) {
        let net = Net::connect(&Grid::read(text));
        let bridges = net.find_bridges();
        let loops = net.find_loops(&bridges);
        (loops.iter().map(Vec::len).collect(), bridges.len())
    }

    #[test]
    fn should_tell_shapes_from_the_lines_between_them() {
        for (text, expected) in [
            ("+--+\n|  |\n+--+", (vec![10], 0)),
            ("+--+  +--+\n|  +--+  |\n+--+  +--+", (vec![10, 10], 3)),
            ("+--+--+\n|  |  |\n+--+--+", (vec![10, 10], 0)),
            (
                "+-----+\n|+-+  |\n|| +--+\n|+-+  |\n+-----+",
                (vec![20, 8], 3),
            ),
            ("C++ and/or a-b value", (vec![], 0)),
            ("|\nv\n\n<--", (vec![], 3)),
        ] {
            // when
            let found = loops(text);
            // then
            assert_eq!(found, expected, "{text}");
        }
    }
}
