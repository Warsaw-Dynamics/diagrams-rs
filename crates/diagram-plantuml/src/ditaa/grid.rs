//! The characters of the drawing, and the marks that say how shapes look.
use crate::scene::Color;

const TAB: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct Cell {
    pub row: usize,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Document,
    Storage,
    InputOutput,
    Choice,
    ManualOperation,
    Ellipse,
    Trapezoid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mark {
    Fill(Color),
    Kind(Kind),
}

#[derive(Debug)]
pub(super) struct Grid {
    pub rows: Vec<Vec<char>>,
    pub marks: Vec<(Cell, Mark)>,
}

impl Grid {
    pub fn read(text: &str) -> Self {
        let rows: Vec<_> = text.lines().map(expand_tabs).collect();
        let margin = |row: &Vec<char>| row.iter().position(|ch| *ch != ' ');
        let common = rows.iter().filter_map(margin).min().unwrap_or(0);
        let rows = rows.into_iter().map(|row| row.into_iter().skip(common));
        let mut marks = Vec::new();
        let clean = rows.enumerate().map(|(row, chars)| {
            let (chars, found) = take_marks(chars.collect());
            let found = found.into_iter();
            marks.extend(found.map(|(column, mark)| (Cell { row, column }, mark)));
            chars
        });
        Self {
            rows: clean.collect(),
            marks,
        }
    }

    /// The character at `cell`, a space outside the text.
    pub fn at(&self, cell: Cell) -> char {
        let row = self.rows.get(cell.row);
        row.and_then(|row| row.get(cell.column))
            .map_or(' ', |ch| *ch)
    }
}

fn expand_tabs(line: &str) -> Vec<char> {
    line.trim_end().chars().fold(Vec::new(), |mut row, ch| {
        match ch {
            '\t' => row.resize((row.len() / TAB + 1) * TAB, ' '),
            _ => row.push(ch),
        }
        row
    })
}

/// Takes `cBLU` and `{d}` out of a row, leaving spaces.
fn take_marks(row: Vec<char>) -> (Vec<char>, Vec<(usize, Mark)>) {
    let mut clean = row.clone();
    let mut marks = Vec::new();
    let mut column = 0;
    while column < row.len() {
        let before = column.checked_sub(1).map(|at| row[at]);
        let Some((length, mark)) = read_mark(before, &row[column..]) else {
            column += 1;
            continue;
        };
        clean[column..column + length].fill(' ');
        marks.push((column, mark));
        column += length;
    }
    (clean, marks)
}

fn read_mark(before: Option<char>, rest: &[char]) -> Option<(usize, Mark)> {
    match rest.first()? {
        '{' => {
            let end = rest.iter().take(4).position(|ch| *ch == '}')?;
            let name: String = rest[1..end].iter().collect();
            Some((end + 1, Mark::Kind(find_kind(&name)?)))
        }
        'c' if !before.is_some_and(char::is_alphanumeric) => {
            let code = rest.get(1..4)?;
            let goes_on = rest.get(4).is_some_and(|ch| ch.is_alphanumeric());
            let name: String = code.iter().collect();
            find_color(&name)
                .filter(|_| !goes_on)
                .map(|color| (4, Mark::Fill(color)))
        }
        _ => None,
    }
}

fn find_kind(name: &str) -> Option<Kind> {
    Some(match name {
        "d" => Kind::Document,
        "s" => Kind::Storage,
        "io" => Kind::InputOutput,
        "c" => Kind::Choice,
        "mo" => Kind::ManualOperation,
        "o" => Kind::Ellipse,
        "tr" => Kind::Trapezoid,
        _ => return None,
    })
}

fn find_color(code: &str) -> Option<Color> {
    let named = match code {
        "BLK" => 0x000000,
        "BLU" => 0x5555bb,
        "GRE" => 0x99dd99,
        "PNK" => 0xffaaaa,
        "RED" => 0xee3322,
        "YEL" => 0xffff33,
        _ => return read_digits(code),
    };
    Some(Color::from_rgb(named))
}

/// `F80` is `#ff8800`.
fn read_digits(code: &str) -> Option<Color> {
    let mut digits = code.chars().map(|ch| {
        ch.to_digit(16)
            .filter(|_| !ch.is_ascii_lowercase())
            .map(|digit| digit * 17)
    });
    let color = digits.try_fold(0, |color, digit| Some(color << 8 | digit?))?;
    Some(Color::from_rgb(color))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_take_colours_and_kinds_out_of_the_text() {
        // given
        let text = "  | cF80 card cafe {io}|\n  |\tc1234 {x}  |";
        // when
        let grid = Grid::read(text);
        // then
        let rows: Vec<String> = grid.rows.iter().map(|row| row.iter().collect()).collect();
        assert_eq!(rows, ["|      card cafe     |", "|     c1234 {x}  |"]);
        let marks: Vec<_> = grid
            .marks
            .iter()
            .map(|(at, mark)| (at.column, *mark))
            .collect();
        let orange = Mark::Fill(Color::from_rgb(0xff8800));
        assert_eq!(marks, [(2, orange), (17, Mark::Kind(Kind::InputOutput))]);
    }
}
