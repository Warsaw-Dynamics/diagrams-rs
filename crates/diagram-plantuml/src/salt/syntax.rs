//! What a wireframe is made of.
//! Based on PlantUML MIT DataSourceImpl, Positionner2, Cell and others. Copyright 2009-2024 Arnaud Roques.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Border {
    None,
    Outside,
    Titled,
    Horizontal,
    Vertical,
    All,
}

impl Border {
    pub fn read(mark: &str) -> Option<Self> {
        match mark {
            "" => Some(Self::None),
            "+" => Some(Self::Outside),
            "^" => Some(Self::Titled),
            "-" => Some(Self::Horizontal),
            "!" => Some(Self::Vertical),
            "#" => Some(Self::All),
            _ => None,
        }
    }
}

/// Which scroll bars a panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bars {
    Both,
    Vertical,
    Horizontal,
}

/// What follows a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    Column,
    Row,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Checkbox,
    Radio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    On,
    Off,
}

/// A region of a `{ N= … }` panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    North,
    South,
    East,
    West,
    Center,
}

impl Side {
    pub const ALL: [Self; 5] = [
        Self::North,
        Self::South,
        Self::East,
        Self::West,
        Self::Center,
    ];
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Widget {
    Text(String),
    Button(String),
    Field(String),
    Choice(Choice, Mark, String),
    /// The label and, when it is open, the choices.
    Droplist(String, Vec<String>),
    /// A line drawn with `-`, `=`, `~` or `.`.
    Line(char),
    /// Rows of pixels, `X` for a black one, and the name to use them again.
    Pixels(Option<String>, Vec<String>),
    /// Pixels defined before under this name.
    Reference(String),
    Table(Table),
    Scrolled(Bars, Table),
    Tree(Border, Vec<Branch>),
    Tabs(Vec<Cell<String>>),
    Menu(Menu),
    Compass(Vec<(Side, Widget)>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cell<T = Widget> {
    pub content: T,
    pub end: End,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placed {
    pub widget: Widget,
    pub row: usize,
    pub first_column: usize,
    pub last_column: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Table {
    pub border: Border,
    pub title: Option<String>,
    pub cells: Vec<Placed>,
}

impl Table {
    /// Arranges `cells` in rows; a `*` widens the cell before it.
    pub fn arrange(border: Border, title: Option<String>, cells: Vec<Cell>) -> Self {
        let mut placed: Vec<Placed> = Vec::with_capacity(cells.len());
        let (mut row, mut column) = (0, 0);
        for cell in cells {
            match placed.last_mut() {
                Some(last) if cell.content == Widget::Text("*".into()) => last.last_column += 1,
                _ => placed.push(Placed {
                    widget: cell.content,
                    row,
                    first_column: column,
                    last_column: column,
                }),
            }
            (row, column) = match cell.end {
                End::Column => (row, column + 1),
                End::Row => (row + 1, 0),
            };
        }
        Self {
            border,
            title,
            cells: placed,
        }
    }

    pub fn rows(&self) -> usize {
        self.cells
            .iter()
            .map(|cell| cell.row + 1)
            .max()
            .unwrap_or(1)
    }

    pub fn columns(&self) -> usize {
        let ends = self.cells.iter().map(|cell| cell.last_column + 1);
        ends.max().unwrap_or(1)
    }
}

/// `text` without the spaces at its ends that PlantUML drops; wider ones of Unicode stay.
pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\r', '\n', '\0'])
}

/// A row of a tree: its label, how deep it is, and the cells beside it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Branch {
    pub level: usize,
    pub label: String,
    pub cells: Vec<Widget>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TreeItem {
    Label(Cell<String>),
    Cell(Cell),
}

pub(crate) fn grow_tree(items: Vec<TreeItem>) -> Vec<Branch> {
    let mut branches: Vec<Branch> = Vec::new();
    for item in items {
        match (item, branches.last_mut()) {
            (TreeItem::Label(cell), _) => {
                let label = cell.content.trim_start_matches('+');
                branches.push(Branch {
                    level: cell.content.len() - label.len(),
                    label: trim(label).to_owned(),
                    cells: Vec::new(),
                });
            }
            (TreeItem::Cell(cell), Some(branch)) => branch.cells.push(cell.content),
            (TreeItem::Cell(_), None) => {}
        }
    }
    branches
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Menu {
    pub entries: Vec<String>,
    /// The entry each open list hangs from, and the list.
    pub lists: Vec<(String, Vec<String>)>,
}

impl Menu {
    /// The first row names the entries; every other row opens the list of its first cell.
    pub fn arrange(cells: Vec<Cell<String>>) -> Self {
        let mut rows = cells
            .split_inclusive(|cell| cell.end == End::Row)
            .map(|row| row.iter().map(|cell| cell.content.clone()));
        let entries = rows.next().map(Iterator::collect).unwrap_or_default();
        let lists = rows.filter_map(|mut row| Some((row.next()?, row.collect())));
        Self {
            entries,
            lists: lists.collect(),
        }
    }
}
