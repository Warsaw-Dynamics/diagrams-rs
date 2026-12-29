//! How large every part of a wireframe is.
//! Translated from PlantUML MIT salt.*. Copyright 2009-2024 Arnaud Roques.
use super::{
    grid::Grid,
    syntax::{Bars, Border, Branch, Cell, Choice, End, Mark, Menu, Side, Table, Widget, trim},
};
use crate::{
    RenderError,
    budget::bound,
    kit::draw::{Sketch, Words},
    style::Style,
};
use std::{collections::HashMap, sync::Arc};

/// The least a character of a button or a field takes.
const CHARACTER_WIDTH: f64 = 8.;
/// What the edge of a button adds on each side.
pub(super) const BUTTON_EDGE: f64 = 2.5;
pub(super) const BUTTON_MARGIN: f64 = 2.;
/// Where the text beside a checkbox or a radio button begins.
pub(super) const CHOICE_INDENT: f64 = 20.;
/// The width of the arrow of a droplist.
pub(super) const DROPLIST_ARROW: f64 = 12.;
/// The room for one scroll bar.
const BAR_ROOM: f64 = 30.;
pub(super) const TREE_INDENT: f64 = 10.;
pub(super) const TREE_MARGIN: f64 = 10.;
pub(super) const MENU_GAP: f64 = 10.;
/// Before a tab's name, after it, and between two tabs.
pub(super) const TAB_MARGINS: [f64; 3] = [2., 3., 10.];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    fn of(words: &Words) -> Self {
        Self::new(words.width, words.height)
    }

    fn grown(self, width: f64, height: f64) -> Self {
        Self::new(self.width + width, self.height + height)
    }

    fn below(self, other: Self) -> Self {
        Self::new(self.width.max(other.width), self.height + other.height)
    }

    fn beside(self, other: Self) -> Self {
        Self::new(self.width + other.width, self.height.max(other.height))
    }
}

/// A measured widget.
pub(super) struct Panel {
    pub size: Size,
    pub body: Body,
}

impl Panel {
    /// Whether something in it is drawn beyond its size.
    pub fn has_open_list(&self) -> bool {
        match &self.body {
            Body::Droplist(_, list) => list.is_some(),
            Body::Table(sheet) => sheet.cells.iter().any(Self::has_open_list),
            Body::Compass(sides) => sides.iter().any(Self::has_open_list),
            _ => false,
        }
    }
}

pub(super) struct Tab {
    pub size: Size,
    pub words: Option<Words>,
}

pub(super) enum Body {
    Text(Words),
    /// Takes room and shows nothing.
    Blank,
    Button(Words),
    Field(Words),
    Choice(Choice, Mark, Words),
    Droplist(Words, Option<Words>),
    Line(char),
    Pixels(Arc<[String]>),
    Table(Sheet),
    Tree(Tree),
    Tabs(End, Vec<Tab>),
    Menu(Vec<Entry>),
    Compass(Box<[Panel; 5]>),
}

pub(super) struct Sheet {
    pub border: Border,
    pub title: Option<Words>,
    pub grid: Grid,
    pub cells: Vec<Panel>,
    /// The scroll bars, and the size of what they scroll.
    pub bars: Option<(Bars, Size)>,
}

pub(super) struct Row {
    pub level: usize,
    pub label: Panel,
    pub cells: Vec<Panel>,
    pub height: f64,
}

pub(super) struct Tree {
    pub border: Border,
    pub rows: Vec<Row>,
    /// The width of the labels, then of each column beside them.
    pub columns: Vec<f64>,
}

/// An entry of a menu bar and the list hanging from it.
pub(super) struct Entry {
    pub words: Words,
    pub list: Option<Vec<MenuLine>>,
}

pub(super) enum MenuLine {
    Entry(Words),
    Separator,
}

impl MenuLine {
    pub fn size(&self) -> Size {
        match self {
            Self::Entry(words) => Size::of(words),
            Self::Separator => Size::new(10., 5.),
        }
    }
}

pub(super) struct Measurer<'s, 'c, 'b> {
    pub sketch: &'s mut Sketch<'c, 'b>,
    pub style: Style,
    /// The pictures defined so far, by name.
    pub pixels: HashMap<String, Arc<[String]>>,
}

type Measured<T = Panel> = Result<T, RenderError>;

impl Measurer<'_, '_, '_> {
    fn words(&mut self, text: &str) -> Measured<Words> {
        let words = self.sketch.words(text, &self.style)?;
        if words.height > 0. {
            return Ok(words);
        }
        let line = self.sketch.words("X", &self.style)?;
        Ok(words.with_height(line.height))
    }

    pub fn measure(&mut self, widget: &Widget) -> Measured {
        self.sketch.context.budget.checkpoint()?;
        match widget {
            Widget::Text(text) => self.measure_text(text),
            Widget::Button(text) => {
                let (words, size) = self.measure_control(text)?;
                let margin = 2. * (BUTTON_EDGE + BUTTON_MARGIN);
                Ok(Panel {
                    size: size.grown(margin, margin),
                    body: Body::Button(words),
                })
            }
            Widget::Field(text) => {
                let (words, size) = self.measure_control(text)?;
                Ok(Panel {
                    size: size.grown(6., 2.),
                    body: Body::Field(words),
                })
            }
            Widget::Choice(choice, mark, text) => {
                let words = self.words(text)?;
                Ok(Panel {
                    size: Size::of(&words).grown(CHOICE_INDENT, 0.),
                    body: Body::Choice(*choice, *mark, words),
                })
            }
            Widget::Droplist(text, choices) => self.measure_droplist(text, choices),
            Widget::Line(mark) => Ok(Panel {
                size: Size::new(10., 6.),
                body: Body::Line(*mark),
            }),
            Widget::Pixels(name, rows) => {
                let rows: Arc<[String]> = rows.as_slice().into();
                if let Some(name) = name {
                    self.pixels.insert(name.clone(), rows.clone());
                }
                self.measure_pixels(rows)
            }
            Widget::Reference(name) => match self.pixels.get(name).cloned() {
                Some(rows) => self.measure_pixels(rows),
                None => self.measure_text(&format!("<<{name}>>")),
            },
            Widget::Table(table) => self.measure_table(table, None),
            Widget::Scrolled(bars, table) => self.measure_table(table, Some(*bars)),
            Widget::Tree(border, branches) => self.measure_tree(*border, branches),
            Widget::Tabs(names) => self.measure_tabs(names),
            Widget::Menu(menu) => self.measure_menu(menu),
            Widget::Compass(sides) => self.measure_compass(sides),
        }
    }

    /// Each use of a picture is drawn anew, so each is paid for.
    fn measure_pixels(&mut self, rows: Arc<[String]>) -> Measured {
        const WORK_FOR_A_PIXEL: usize = 8;
        let pixels: usize = rows.iter().map(String::len).sum();
        self.sketch
            .context
            .budget
            .charge(pixels * WORK_FOR_A_PIXEL)?;
        Ok(show_pixels(rows))
    }

    fn measure_text(&mut self, text: &str) -> Measured {
        let words = self.words(text)?;
        let size = Size::of(&words);
        let body = if text == "." {
            Body::Blank
        } else {
            Body::Text(words)
        };
        Ok(Panel { size, body })
    }

    /// The text of a control, whose spaces at the ends make it wider.
    fn measure_control(&mut self, text: &str) -> Measured<(Words, Size)> {
        let words = self.words(trim(text))?;
        let width = count_characters(text) as f64 * CHARACTER_WIDTH;
        let size = Size::new(words.width.max(width), words.height);
        Ok((words, size))
    }

    fn measure_droplist(&mut self, text: &str, choices: &[String]) -> Measured {
        let (words, size) = self.measure_control(text)?;
        let list = match choices {
            [] => None,
            choices => Some(self.words(&choices.join("\n"))?),
        };
        Ok(Panel {
            size: size.grown(4. + DROPLIST_ARROW, 4.),
            body: Body::Droplist(words, list),
        })
    }

    fn measure_table(&mut self, table: &Table, bars: Option<Bars>) -> Measured {
        let most = self.sketch.context.budget.limits.model_items;
        bound(
            "model items, the cells of a wireframe's panel,",
            table.cells.len(),
            most,
        )?;
        let title = match &table.title {
            Some(title) => Some(self.sketch.words(title, &self.style)?),
            None => None,
        };
        let widgets = table.cells.iter().map(|cell| self.measure(&cell.widget));
        let cells = widgets.collect::<Result<Vec<_>, _>>()?;
        let title_height = title.as_ref().map_or(0., |title| title.height);
        let sizes: Vec<_> = cells.iter().map(|cell| cell.size).collect();
        let grid = Grid::fit(table, &sizes, title_height);
        let inside = grid.size().grown(0., title_height);
        let (wider, higher) = match bars {
            None => (0., 0.),
            Some(Bars::Both) => (BAR_ROOM, BAR_ROOM),
            Some(Bars::Vertical) => (BAR_ROOM, 0.),
            Some(Bars::Horizontal) => (0., BAR_ROOM),
        };
        let body = Body::Table(Sheet {
            border: table.border,
            title,
            grid,
            cells,
            bars: bars.map(|bars| (bars, inside)),
        });
        Ok(Panel {
            size: inside.grown(wider, higher),
            body,
        })
    }

    fn measure_tree(&mut self, border: Border, branches: &[Branch]) -> Measured {
        let rows = branches.iter().map(|branch| self.measure_branch(branch));
        let rows = rows.collect::<Result<Vec<_>, _>>()?;
        let labels = rows
            .iter()
            .map(|row| row.level as f64 * TREE_INDENT + row.label.size.width);
        let count = rows.iter().map(|row| row.cells.len()).max().unwrap_or(0);
        let others = (0..count).map(|index| {
            let cells = rows.iter().filter_map(|row| row.cells.get(index));
            cells.map(|cell| cell.size.width).fold(0., f64::max)
        });
        let columns: Vec<f64> = [labels.fold(0., f64::max)]
            .into_iter()
            .chain(others)
            .collect();
        let width = columns.iter().sum::<f64>() + TREE_MARGIN * count as f64 + 2.;
        let height = rows.iter().map(|row| row.height).sum();
        Ok(Panel {
            size: Size::new(width, height),
            body: Body::Tree(Tree {
                border,
                rows,
                columns,
            }),
        })
    }

    fn measure_branch(&mut self, branch: &Branch) -> Measured<Row> {
        let label = self.measure_text(&branch.label)?;
        let cells = branch.cells.iter().map(|cell| self.measure(cell));
        let cells = cells.collect::<Result<Vec<_>, _>>()?;
        let heights = cells.iter().map(|cell| cell.size.height);
        Ok(Row {
            level: branch.level,
            height: heights.fold(label.size.height, f64::max),
            label,
            cells,
        })
    }

    fn measure_tabs(&mut self, names: &[Cell<String>]) -> Measured {
        let tabs = names.iter().map(|name| {
            let words = self.words(&name.content)?;
            // A tab with a dot is empty.
            Ok(Tab {
                size: Size::of(&words),
                words: (name.content != ".").then_some(words),
            })
        });
        let tabs = tabs.collect::<Measured<Vec<_>>>()?;
        let is_vertical = names.iter().any(|name| name.end == End::Row);
        let margin: f64 = TAB_MARGINS.iter().sum();
        let sizes = tabs.iter().map(|tab| tab.size);
        let (size, direction) = if is_vertical {
            let sizes = sizes.map(|size| size.grown(0., margin));
            (sizes.fold(Size::default(), Size::below), End::Row)
        } else {
            let sizes = sizes.map(|size| size.grown(margin, 0.));
            (sizes.fold(Size::default(), Size::beside), End::Column)
        };
        Ok(Panel {
            size,
            body: Body::Tabs(direction, tabs),
        })
    }

    fn measure_menu(&mut self, menu: &Menu) -> Measured {
        let entries = menu
            .entries
            .iter()
            .map(|name| {
                let list = menu.lists.iter().find(|(owner, _)| owner == name);
                let lines = list.map(|(_, names)| self.measure_list(names));
                Ok(Entry {
                    words: self.words(name)?,
                    list: lines.transpose()?,
                })
            })
            .collect::<Measured<Vec<_>>>()?;
        let sizes = entries.iter().map(|entry| Size::of(&entry.words));
        let size = sizes
            .map(|size| size.grown(MENU_GAP, 0.))
            .fold(Size::default(), Size::beside);
        Ok(Panel {
            size,
            body: Body::Menu(entries),
        })
    }

    fn measure_list(&mut self, names: &[String]) -> Measured<Vec<MenuLine>> {
        let lines = names.iter().map(|name| match name.as_str() {
            "-" => Ok(MenuLine::Separator),
            name => self.words(name).map(MenuLine::Entry),
        });
        lines.collect()
    }

    fn measure_compass(&mut self, sides: &[(Side, Widget)]) -> Measured {
        let [north, south, east, west, center] = Side::ALL.map(|side| {
            let widget = sides.iter().rev().find(|(name, _)| *name == side);
            let empty = Panel {
                size: Size::new(1., 1.),
                body: Body::Blank,
            };
            widget.map_or(Ok(empty), |(_, widget)| self.measure(widget))
        });
        let panels = [north?, south?, east?, west?, center?];
        let [north, south, east, west, center] = panels.each_ref().map(|panel| panel.size);
        let middle = west.beside(center).beside(east);
        Ok(Panel {
            size: north.below(middle).below(south),
            body: Body::Compass(Box::new(panels)),
        })
    }
}

fn show_pixels(rows: Arc<[String]>) -> Panel {
    let width = rows.iter().map(|row| row.chars().count()).max();
    Panel {
        size: Size::new(width.unwrap_or(0) as f64, rows.len() as f64),
        body: Body::Pixels(rows),
    }
}

/// Counts what a reader sees: an icon counts for two, other marks between `<` and `>` for none.
fn count_characters(text: &str) -> usize {
    let mut count = 0;
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        count += rest[..start].chars().count();
        rest = &rest[start..];
        let is_mark = rest[1..].starts_with(|ch: char| ch.is_alphanumeric() || "/&$#".contains(ch));
        let length = rest.find('>').filter(|_| is_mark).map_or(1, |end| end + 1);
        count += match (length, rest.starts_with("<&")) {
            (1, _) => 1,
            (_, true) => 2,
            _ => 0,
        };
        rest = &rest[length..];
    }
    count + rest.chars().count()
}

#[cfg(test)]
mod tests {
    use super::count_characters;

    #[test]
    fn should_count_only_what_is_seen() {
        for (text, expected) in [
            ("OK", 2),
            ("a   ", 4),
            ("<b>OK</b>", 2),
            ("<&key> OK", 5),
            ("1 < 2", 5),
        ] {
            // when
            let count = count_characters(text);
            // then
            assert_eq!(count, expected, "{text}");
        }
    }
}
