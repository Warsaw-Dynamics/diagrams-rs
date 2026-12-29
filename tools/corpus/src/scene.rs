//! Compares the scenes we draw for DOT files with the SVG of the original dot, mark by mark in painting order.
use crate::{
    cli::RunOptions,
    corpus::Entry,
    engine, marks,
    marks::{Drawing, Fill, Place},
    pool,
    svek::with_stack,
    worker,
};
use serde::Serialize;
use std::{collections::BTreeMap, fmt::Write, path::Path, process::Command};

/// What the original's two decimals leave open, for a coordinate and its shift.
const CLOSE: f64 = 0.0101;
/// The original writes its scale with six digits.
const SCALE_ERROR: f64 = 2e-6;

#[derive(Clone, Debug, PartialEq, Serialize)]
enum Outcome {
    Equal {
        marks: usize,
    },
    Different {
        marks: usize,
        count: usize,
        first: String,
    },
    /// The file names an engine that we have not.
    OtherLayout,
    /// The original gave no picture.
    NoOriginal,
    Rejected(String),
}

#[derive(Clone, Debug, Serialize)]
struct Compared {
    path: String,
    family: String,
    outcome: Outcome,
}

pub fn run(options: &RunOptions, refs: &Path) -> Result<(), String> {
    let entries = crate::corpus::load(&options.selection)?;
    let dot = refs.join("bin/dot");
    let compared = pool::map(&entries, options.workers.jobs, |entry| Compared {
        path: entry.path.clone(),
        family: entry.family.clone(),
        outcome: compare(entry, (&dot, &options.selection.corpus)),
    });
    print!("{}", describe(&compared, options.top));
    let Some(path) = &options.json else {
        return Ok(());
    };
    let text = serde_json::to_string_pretty(&compared)
        .map_err(|error| format!("cannot encode the comparison: {error}"))?;
    worker::write_file(path, text.as_bytes())
}

fn compare(entry: &Entry, (dot, corpus): (&Path, &Path)) -> Outcome {
    let ours = with_stack(|| engine::draw_like_dot(&entry.file, corpus)).and_then(|drawn| drawn);
    if let Ok(ours) = &ours
        && ours
            .diagnostics
            .iter()
            .any(|note| note.contains("is missing here"))
    {
        return Outcome::OtherLayout;
    }
    let Some(theirs) = draw_original(&entry.file, dot) else {
        return Outcome::NoOriginal;
    };
    let pictures =
        ours.and_then(|ours| Ok((marks::read_scene(&ours.scene), marks::read_svg(&theirs)?)));
    match pictures {
        Ok((ours, theirs)) => fit(&align(ours, &theirs), &theirs),
        Err(error) => Outcome::Rejected(error),
    }
}

fn draw_original(file: &Path, dot: &Path) -> Option<String> {
    let mut command = Command::new("timeout");
    // images are found from the folder that dot runs in
    let folder = file.parent()?.canonicalize().ok()?;
    let output = command
        .current_dir(folder)
        .args(["-k", "5", "60"])
        .arg(dot)
        .arg("-Tsvg")
        .arg(file.file_name()?)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    // the graphs of a file follow each other
    let end = text.find("</svg>")? + "</svg>".len();
    Some(text[..end].to_owned())
}

/// Brings our marks into the form of the original's: rings become a radial gradient again.
fn align(ours: Drawing, theirs: &Drawing) -> Drawing {
    let mut left = ours.marks.into_iter().peekable();
    let mut marks = Vec::new();
    for original in &theirs.marks {
        let mut rings = Vec::new();
        if matches!(original.fill, Fill::Radial(_)) {
            while let Some(ring) = left.next_if(|mark| matches!(mark.fill, Fill::Even(_))) {
                rings.push(ring.fill);
            }
        }
        let Some(mut mark) = left.next() else { break };
        if let (Some(Fill::Even(edge)), Some(Fill::Even(focus))) = (rings.first(), rings.last()) {
            mark.fill = Fill::Radial(vec![*focus, *edge]);
        }
        marks.push(mark);
    }
    marks.extend(left);
    Drawing { marks, ..ours }
}

fn fit(ours: &Drawing, theirs: &Drawing) -> Outcome {
    let mut differences = Vec::new();
    if ours.size != theirs.size {
        differences.push(format!("the page: {:?} but {:?}", ours.size, theirs.size));
    }
    if ours.marks.len() != theirs.marks.len() {
        differences.push(format!(
            "{} marks but {}",
            ours.marks.len(),
            theirs.marks.len()
        ));
    }
    for (index, (mine, original)) in ours.marks.iter().zip(&theirs.marks).enumerate() {
        let is_near = |a: &Place, b: &Place| {
            let limit = |place: f64| CLOSE * theirs.scale + place.abs() * SCALE_ERROR;
            (a.0 - b.0).abs() <= limit(b.0) && (a.1 - b.1).abs() <= limit(b.1)
        };
        if let Some(what) = mine.find_difference(original, theirs.scale, is_near) {
            differences.push(format!("{what} of mark {index}: {mine:?} but {original:?}"));
        }
    }
    let marks = theirs.marks.len();
    match differences.first() {
        None => Outcome::Equal { marks },
        Some(first) => Outcome::Different {
            marks,
            count: differences.len(),
            first: first.chars().take(900).collect(),
        },
    }
}

#[derive(Default)]
struct Counts {
    equal: usize,
    marks: usize,
    different: usize,
    other: usize,
    missing: usize,
    rejected: usize,
}

fn describe(compared: &[Compared], top: usize) -> String {
    let mut families: BTreeMap<&str, Counts> = BTreeMap::new();
    for one in compared {
        for family in [one.family.as_str(), "all"] {
            let counts = families.entry(family).or_default();
            match &one.outcome {
                Outcome::Equal { marks } => {
                    counts.equal += 1;
                    counts.marks += marks;
                }
                Outcome::Different { marks, .. } => {
                    counts.different += 1;
                    counts.marks += marks;
                }
                Outcome::OtherLayout => counts.other += 1,
                Outcome::NoOriginal => counts.missing += 1,
                Outcome::Rejected(_) => counts.rejected += 1,
            }
        }
    }
    let mut text = format!(
        "{:<22}{:>7}{:>11}{:>10}{:>14}{:>13}{:>9}\n",
        "family", "equal", "different", "rejected", "other layout", "no original", "marks"
    );
    for (family, counts) in families {
        let Counts {
            equal,
            marks,
            different,
            other,
            missing,
            rejected,
        } = counts;
        let _ = writeln!(
            text,
            "{family:<22}{equal:>7}{different:>11}{rejected:>10}{other:>14}{missing:>13}{marks:>9}"
        );
    }
    let is_bad = |one: &&Compared| {
        matches!(
            one.outcome,
            Outcome::Different { .. } | Outcome::Rejected(_)
        )
    };
    for one in compared.iter().filter(is_bad).take(top) {
        let _ = writeln!(text, "{}: {:?}", one.path, one.outcome);
    }
    text
}
