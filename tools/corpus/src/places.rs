//! Compares where our drawings and those of the original PlantUML have their texts and links: every text
//! and every point of the curves, in the coordinates of the whole picture.
use crate::{
    cli::SvekOptions,
    engine::{self, Study},
    pool,
    svek::{self, Captured, with_stack},
    worker,
};
use resvg::usvg::roxmltree::{Document, Node};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

/// Pixels that count as the same place; both files round their numbers.
const CLOSE: f64 = 0.02;

/// A picture as far as it is compared.
#[derive(Clone, Debug, Default, PartialEq)]
struct Picture {
    texts: Vec<Mark>,
    links: Vec<Mark>,
}

/// Something with a name and numbers that say where it is: x and y in turn.
#[derive(Clone, Debug, PartialEq, Serialize)]
struct Mark {
    name: String,
    at: Vec<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
struct Fit {
    /// Marks of one picture that the other has not.
    unpaired: usize,
    first_unpaired: Option<String>,
    largest: f64,
    first: Option<(Mark, Mark)>,
}

impl Fit {
    fn is_exact(&self) -> bool {
        self.unpaired == 0 && self.largest <= CLOSE
    }
}

#[derive(Clone, Debug, Serialize)]
struct Compared {
    path: String,
    family: String,
    error: Option<String>,
    /// What the engine left out.
    diagnostics: Vec<String>,
    texts: Fit,
    links: Fit,
}

pub fn run(options: &SvekOptions) -> Result<(), String> {
    let sources = svek::load(options)?;
    let compared = pool::map(&sources, options.jobs, |(from, graphs)| {
        compare(options, from, graphs)
    });
    let compared: Vec<_> = compared.into_iter().flatten().collect();
    print!("{}", describe(&compared));
    let Some(path) = &options.json else {
        return Ok(());
    };
    let text = serde_json::to_string_pretty(&compared)
        .map_err(|error| format!("cannot encode the comparison: {error}"))?;
    worker::write_file(path, text.as_bytes())
}

/// `None` for sources that the original has no picture of.
fn compare(options: &SvekOptions, from: &str, graphs: &[Captured]) -> Option<Compared> {
    let root = options.refs.join("corpus/files");
    let source = root.join(from);
    let hash = format!("{:x}", Sha256::digest(fs::read(&source).ok()?));
    let theirs = options
        .refs
        .join("originals")
        .join(hash)
        .with_extension("svg");
    let theirs = first_picture(&fs::read_to_string(theirs).ok()?);
    let study = Study {
        source: &source,
        root: &root,
        stdlib: options.stdlib.as_deref(),
    };
    let ours = with_stack(|| engine::draw_first(&study)).and_then(|drawn| drawn);
    if let (Some(folder), Ok(ours)) = (&options.out, &ours) {
        save(&folder.join(format!("{from}.svg")), &ours.svg);
    }
    let diagnostics = ours
        .as_ref()
        .map(|ours| ours.diagnostics.clone())
        .unwrap_or_default();
    let pictures = ours.and_then(|ours| Ok((read_ours(&ours.svg)?, read_theirs(&theirs)?)));
    let fits = pictures.map(|(ours, theirs)| fit_pictures(&ours, &theirs));
    let error = fits.as_ref().err().cloned();
    let (texts, links) = fits.unwrap_or_default();
    Some(Compared {
        path: from.to_owned(),
        family: graphs.first()?.family.clone(),
        error,
        diagnostics,
        texts,
        links,
    })
}

/// A picture that cannot be written only costs a look at it.
fn save(path: &Path, svg: &str) {
    if let Err(error) = worker::write_file(path, svg.as_bytes()) {
        eprintln!("diagram-corpus: {error}");
    }
}

/// The original writes the pictures of a source after each other.
fn first_picture(svgs: &str) -> String {
    const END: &str = "</svg>";
    svgs.split_inclusive(END)
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn read_ours(svg: &str) -> Result<Picture, String> {
    const LINKS: [&str; 5] = [
        "relation",
        "state-transition",
        "chen-association",
        "chen-ownership",
        "chen-subclass",
    ];
    read(svg, |group| {
        group
            .attribute("data-kind")
            .is_some_and(|kind| LINKS.contains(&kind))
    })
}

fn read_theirs(svg: &str) -> Result<Picture, String> {
    read(svg, |group| group.attribute("class") == Some("link"))
}

fn read(svg: &str, is_link: impl Fn(Node<'_, '_>) -> bool) -> Result<Picture, String> {
    let document = Document::parse(svg).map_err(|error| format!("cannot parse an SVG: {error}"))?;
    let elements = document.descendants().filter(Node::is_element);
    let mut runs: Vec<Run> = Vec::new();
    let mut links = Vec::new();
    for element in elements {
        if element.tag_name().name() == "text" {
            runs.extend(Run::read(element));
        } else if is_link(element) {
            let course = element.descendants().find_map(|child| child.attribute("d"));
            links.extend(course.map(|path| Mark {
                name: String::new(),
                at: read_numbers(path),
            }));
        }
    }
    let texts = join_runs(runs)
        .into_iter()
        .filter_map(Run::into_mark)
        .collect();
    Ok(Picture { texts, links })
}

/// The width of a blank in Noto Sans, the font of the original pictures, for a font size of 1.
const BLANK: f64 = 0.26;

/// A piece of a line; the original writes every word on its own where lines may wrap.
#[derive(Clone, Debug)]
struct Run {
    text: String,
    x: f64,
    y: f64,
    size: f64,
    /// Blanks have none.
    width: Option<f64>,
}

impl Run {
    fn read(element: Node<'_, '_>) -> Option<Self> {
        let words = element
            .descendants()
            .filter(Node::is_text)
            .filter_map(|text| text.text());
        let words = words.collect::<String>().replace('\u{a0}', " ");
        let read = |name| element.attribute(name)?.parse::<f64>().ok();
        let size = read("font-size").unwrap_or(0.);
        // The original writes the words of a line without the blanks around them.
        let text = words.trim_start();
        let measure = |rest: usize| {
            if text.is_empty() {
                0.
            } else {
                rest as f64 * size * BLANK
            }
        };
        let (blanks, ending) = (
            measure(words.len() - text.len()),
            measure(text.len() - text.trim_end().len()),
        );
        let run = Self {
            x: read("x")? + blanks,
            y: read("y")?,
            size,
            width: read("textLength").map(|width| width - blanks - ending),
            text: if text.is_empty() {
                words
            } else {
                text.trim_end().to_owned()
            },
        };
        // The original draws the letter in the circle of a class as a path.
        let before = element.prev_siblings().skip(1).find(Node::is_element);
        let is_inside = before.is_some_and(|shape| run.is_inside(shape));
        let is_letter = is_inside && run.text.chars().count() == 1;
        // It leaves out texts that nobody can see.
        let is_clear = element
            .attribute("fill-opacity")
            .and_then(|text| text.parse().ok())
            == Some(0_f64);
        (!is_letter && !is_clear).then_some(run)
    }

    /// Whether the text starts in this circle.
    fn is_inside(&self, circle: Node<'_, '_>) -> bool {
        let read = |name| circle.attribute(name)?.parse::<f64>().ok();
        let is_near = |at: f64, middle, radius| Some((at - read(middle)?).abs() < read(radius)?);
        circle.tag_name().name() == "ellipse"
            && is_near(self.x, "cx", "rx") == Some(true)
            && is_near(self.y, "cy", "ry") == Some(true)
    }

    fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// The original leaves out the blanks at the end of a piece and before the next one.
    fn is_followed_by(&self, next: &Self) -> bool {
        const TOUCH: f64 = 0.1;
        let gap = next.x - self.x - self.width.unwrap_or(0.);
        let reach = if self.width.is_none() {
            self.size
        } else {
            2. * self.size * BLANK + TOUCH
        };
        (self.y - next.y).abs() < TOUCH && (-TOUCH..=reach).contains(&gap)
    }

    fn into_mark(self) -> Option<Mark> {
        let words: Vec<_> = self.text.split_whitespace().collect();
        (!words.is_empty()).then(|| Mark {
            name: words.join(" "),
            at: vec![self.x, self.y],
        })
    }
}

/// Puts the pieces of a line together; blanks before it do not count.
fn join_runs(runs: Vec<Run>) -> Vec<Run> {
    let mut lines: Vec<(Run, Run)> = Vec::new();
    for run in runs {
        match lines
            .last_mut()
            .filter(|(line, last)| !line.is_blank() && last.is_followed_by(&run))
        {
            Some((line, last)) => {
                let gap = run.x - last.x - last.width.unwrap_or(0.);
                if gap > last.size * BLANK / 2. {
                    line.text.push(' ');
                }
                line.text.push_str(&run.text);
                *last = run;
            }
            None => lines.push((run.clone(), run)),
        }
    }
    lines.into_iter().map(|(line, _)| line).collect()
}

/// The points of a path with the controls of its curves.
fn read_numbers(path: &str) -> Vec<f64> {
    let numbers = path
        .split([' ', ',', 'M', 'C', 'L', 'Z'])
        .filter_map(|number| number.parse().ok());
    numbers.collect()
}

fn fit_pictures(ours: &Picture, theirs: &Picture) -> (Fit, Fit) {
    (
        fit(&ours.texts, &theirs.texts),
        fit(&ours.links, &theirs.links),
    )
}

/// Marks of the same name from the top to the bottom, if both sides have as many.
fn pair<'m>(ours: &'m [Mark], theirs: &'m [Mark]) -> Vec<(&'m Mark, &'m Mark)> {
    let (ours, theirs) = (group(ours), group(theirs));
    let shared = ours
        .into_iter()
        .filter_map(|(name, ours)| Some((ours, theirs.get(name)?.clone())));
    let shared = shared.filter(|(ours, theirs)| ours.len() == theirs.len());
    shared
        .flat_map(|(ours, theirs)| ours.into_iter().zip(theirs))
        .collect()
}

fn group(marks: &[Mark]) -> BTreeMap<&str, Vec<&Mark>> {
    let mut groups: BTreeMap<&str, Vec<&Mark>> = BTreeMap::new();
    for mark in marks {
        groups.entry(&mark.name).or_default().push(mark);
    }
    // Rounded, so that marks of one row are ordered from left to right on both sides.
    let key = |mark: &Mark| {
        let whole = |at: Option<&f64>| at.map_or(0, |value| (value / 4.).round() as i64);
        (
            whole(mark.at.get(1)),
            whole(mark.at.first()),
            whole(mark.at.get(3)),
            whole(mark.at.get(2)),
        )
    };
    for group in groups.values_mut() {
        group.sort_by_key(|mark| key(mark));
    }
    groups
}

fn fit(ours: &[Mark], theirs: &[Mark]) -> Fit {
    let pairs = pair(ours, theirs);
    let gap = |(ours, theirs): &(&Mark, &Mark)| {
        if ours.at.len() != theirs.at.len() {
            return f64::INFINITY;
        }
        let gaps = ours
            .at
            .iter()
            .zip(&theirs.at)
            .map(|(ours, theirs)| (ours - theirs).abs());
        gaps.fold(0., f64::max)
    };
    let is_paired = |mark: &&Mark| {
        pairs
            .iter()
            .any(|(ours, theirs)| std::ptr::eq(*ours, *mark) || std::ptr::eq(*theirs, *mark))
    };
    let first = pairs.iter().find(|pair| gap(pair) > CLOSE);
    let sides = [("ours", ours), ("theirs", theirs)].into_iter();
    let left_out = sides.flat_map(|(side, marks)| marks.iter().map(move |mark| (side, mark)));
    let mut left_out = left_out.filter(|(_, mark)| !is_paired(mark));
    let first_unpaired = left_out
        .next()
        .map(|(side, mark)| format!("{side}: {} {:?}", mark.name, mark.at));
    Fit {
        unpaired: ours.len() + theirs.len() - 2 * pairs.len(),
        first_unpaired,
        largest: pairs.iter().map(gap).fold(0., f64::max),
        first: first.map(|(ours, theirs)| ((*ours).clone(), (*theirs).clone())),
    }
}

fn describe(compared: &[Compared]) -> String {
    let mut families: BTreeMap<&str, Vec<&Compared>> = BTreeMap::new();
    for picture in compared {
        families.entry(&picture.family).or_default().push(picture);
        families.entry("total").or_default().push(picture);
    }
    let mut text = format!(
        "{:22}{:>9}{:>7}{:>7}{:>7}{:>8}\n",
        "family", "pictures", "texts", "links", "both", "errors"
    );
    for (family, pictures) in families {
        let count = |test: &dyn Fn(&Compared) -> bool| {
            pictures.iter().filter(|picture| test(picture)).count()
        };
        let is_drawn = |picture: &Compared| picture.error.is_none();
        let texts = count(&|picture| is_drawn(picture) && picture.texts.is_exact());
        let links = count(&|picture| is_drawn(picture) && picture.links.is_exact());
        let both = count(&|picture| {
            is_drawn(picture) && picture.texts.is_exact() && picture.links.is_exact()
        });
        let errors = count(&|picture| picture.error.is_some());
        let _ = writeln!(
            text,
            "{family:22}{:>9}{texts:>7}{links:>7}{both:>7}{errors:>8}",
            pictures.len()
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_compare_texts_and_whole_curves_where_they_are() {
        // given
        let ours = read_ours(
            r#"<svg><g data-kind="class"><text x="5" y="10">A</text></g>
               <g data-kind="relation"><path d="M5 10C-4,-8 -2,-6 5,50"/></g></svg>"#,
        );
        let theirs = read_theirs(
            r#"<svg><g class="entity"><text x="5" y="10">A</text></g>
               <g class="link"><path d="M5,10 C-4,-8 -2,-6 5,51 "/></g></svg>"#,
        );
        // when
        let (texts, links) = fit_pictures(&ours.unwrap(), &theirs.unwrap());
        // then
        assert!(texts.is_exact(), "{texts:?}");
        assert_eq!((links.unpaired, links.largest), (0, 1.));
    }
}
