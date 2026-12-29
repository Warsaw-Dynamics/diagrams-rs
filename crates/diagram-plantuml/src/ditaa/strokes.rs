//! Lines that close no shape, their arrows and points.
use super::{
    Page,
    net::{Links, link_of, pointing, step},
    outline::trace_open,
};
use crate::{
    RenderError,
    kit::draw::{Sketch, area, draw_ellipse, draw_polygon},
    scene::{self as display, Color, Path, Style},
    sketch::{Point, Shape},
};

pub(super) fn draw(
    sketch: &mut Sketch<'_, '_>,
    page: &Page<'_>,
    bridges: &Links,
) -> Result<(), RenderError> {
    for cells in list_paths(page, bridges) {
        let shapes = [draw_path(page, &cells)]
            .into_iter()
            .chain(draw_arrow(page, cells[0]))
            .chain(draw_arrow(page, cells[cells.len() - 1]));
        sketch.add("ditaa-line", shapes.collect())?;
    }
    for (index, cell) in page.net.cells.iter().enumerate() {
        if page.grid.at(*cell) == '*' {
            sketch.add("ditaa-point", vec![draw_point(page, index)])?;
        }
    }
    Ok(())
}

/// The bridges, joined where a line only goes on.
fn list_paths(page: &Page<'_>, bridges: &Links) -> Vec<Vec<usize>> {
    let near = |at: usize| page.net.near[at].iter().flatten().copied();
    let is_bridge = |from: usize, to: usize| bridges.contains(&link_of(from, to));
    let goes_on = |at: usize| near(at).count() == 2 && near(at).all(|to| is_bridge(at, to));
    let mut paths = Vec::new();
    for start in (0..page.net.cells.len()).filter(|&at| !goes_on(at)) {
        for next in near(start).filter(|&to| is_bridge(start, to)) {
            let mut path = vec![start, next];
            while let Some(&[before, last]) = path.last_chunk::<2>().filter(|end| goes_on(end[1])) {
                path.extend(near(last).find(|&to| to != before));
            }
            // Each path is found from both of its ends.
            if path[path.len() - 1] > start {
                paths.push(path);
            }
        }
    }
    paths
}

fn draw_path(page: &Page<'_>, cells: &[usize]) -> Shape {
    let last = cells.len() - 1;
    let points: Vec<_> = (0..cells.len())
        .filter(|&at| at == 0 || at == last || is_turn(page, &cells[at - 1..=at + 1]))
        .map(|at| match at {
            0 => (find_end(page, cells[0], cells[1]), 0.),
            _ if at == last => (find_end(page, cells[last], cells[last - 1]), 0.),
            _ => (
                page.middle(page.net.cells[cells[at]]),
                corner_radius(page, cells[at]),
            ),
        })
        .collect();
    Shape::Drawn(display::Shape::Path(Path {
        segments: trace_open(&points),
        style: Style::stroked(page.stroke(cells)),
    }))
}

fn corner_radius(page: &Page<'_>, cell: usize) -> f64 {
    match page.is_round(cell) {
        true => page.radius(),
        false => 0.,
    }
}

fn is_turn(page: &Page<'_>, cells: &[usize]) -> bool {
    let [before, _, after] = [0, 1, 2].map(|at| page.net.cells[cells[at]]);
    before.row != after.row && before.column != after.column
}

/// Where a line ends: at a joint in its middle, else at the edge of the cell or at the line beyond it.
fn find_end(page: &Page<'_>, end: usize, inner: usize) -> Point {
    let cell = page.net.cells[end];
    let middle = page.middle(cell);
    let ch = page.grid.at(cell);
    let is_alone = page.net.near[end].iter().flatten().count() == 1;
    if !is_alone || !matches!(ch, '-' | '=' | '|' | ':') {
        return middle;
    }
    let inwards = page.net.near[end]
        .iter()
        .position(|near| *near == Some(inner));
    inwards.map_or(middle, |inwards| reach(page, end, (inwards + 2) % 4))
}

/// The edge of a cell in `direction`, or the middle of the line that starts there.
fn reach(page: &Page<'_>, cell: usize, direction: usize) -> Point {
    let cell = page.net.cells[cell];
    let middle = page.middle(cell);
    let next = step(cell, direction).filter(|next| page.net.holds(*next));
    if let Some(next) = next {
        return page.middle(next);
    }
    let (right, down) = way(direction);
    Point::new(
        middle.x + right * page.cell_width() / 2.,
        middle.y + down * page.cell_height() / 2.,
    )
}

fn way(direction: usize) -> (f64, f64) {
    [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)][direction]
}

fn draw_arrow(page: &Page<'_>, cell: usize) -> Option<Shape> {
    let direction = pointing(page.grid.at(page.net.cells[cell]))?;
    let (right, down) = way(direction);
    let tip = reach(page, cell, direction);
    let (length, half) = (page.cell_width(), page.cell_width() * 0.4);
    let foot = Point::new(tip.x - right * length, tip.y - down * length);
    let corners = [
        tip,
        Point::new(foot.x - down * half, foot.y + right * half),
        Point::new(foot.x + down * half, foot.y - right * half),
    ];
    Some(draw_polygon(&corners, Style::filled(Color::BLACK)))
}

fn draw_point(page: &Page<'_>, cell: usize) -> Shape {
    let at = page.middle(page.net.cells[cell]);
    let radius = page.cell_width() * 0.3;
    let bounds = area(at.x - radius, at.y - radius, 2. * radius, 2. * radius);
    let stroke = page.stroke(&[]);
    draw_ellipse(bounds, Style::filled(Color::WHITE).with_stroke(stroke))
}
