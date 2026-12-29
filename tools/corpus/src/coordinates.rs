//! Compares the coordinates of our pictures with those the original PlantUML gave.
use crate::{
    cli::{CoordinatesOptions, RenderJob},
    corpus::{self, Entry},
    picture::{self, Item, Picture},
    pool,
    report::Outcome,
    worker,
};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    path::Path,
};

/// The tolerances in pixels that the report counts files by.
const STEPS: [f64; 3] = [0.01, 0.5, 2.];
/// PlantUML writes three decimals, so an exact number can be this far from the written one.
const ROUNDING: f64 = 0.0015;
/// Shapes of one kind beyond which only their order pairs them: trying every pair is quadratic.
const MOST_COMPARED: usize = 1500;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Difference {
    what: String,
    ours: Vec<f64>,
    theirs: Vec<f64>,
}

/// A shape that is painted in another way or order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Paint {
    /// Ours for theirs, alike in all files with the same difference.
    what: String,
    shape: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Comparison {
    shapes: usize,
    place: f64,
    size: f64,
    page: f64,
    missing: Vec<String>,
    extra: Vec<String>,
    worst: Vec<Difference>,
    /// How shapes are painted in ours and in theirs, where that differs.
    #[serde(default)]
    looks: Vec<Paint>,
}

impl Comparison {
    fn largest(&self) -> f64 {
        self.place.max(self.size).max(self.page)
    }

    fn agrees(&self, tolerance: f64) -> bool {
        self.missing.is_empty() && self.extra.is_empty() && self.largest() <= tolerance + ROUNDING
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
enum Verdict {
    Compared(Comparison),
    /// We gave no picture.
    Failed {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct FileVerdict {
    path: String,
    kind: String,
    bytes: u64,
    #[serde(flatten)]
    verdict: Verdict,
}

impl FileVerdict {
    fn looks(&self) -> &[Paint] {
        match &self.verdict {
            Verdict::Compared(comparison) => &comparison.looks,
            Verdict::Failed { .. } => &[],
        }
    }

    fn agrees(&self, tolerance: f64) -> bool {
        matches!(&self.verdict, Verdict::Compared(comparison) if comparison.agrees(tolerance))
    }
}

pub fn run(options: &CoordinatesOptions) -> Result<(), String> {
    let pictures = options.refs.join("oracle/plantuml-svg");
    let statuses = load_statuses(&pictures)?;
    let entries = corpus::load(&options.selection)?;
    let entries: Vec<Entry> = entries
        .into_iter()
        .filter(|entry| statuses.get(&entry.path) == Some(&0))
        .collect();
    let ours = tempfile::tempdir()
        .map_err(|error| format!("cannot create a folder for our pictures: {error}"))?;
    let folder = options.svg.as_deref().unwrap_or(ours.path());
    let verdicts = pool::map(&entries, options.workers.jobs, |entry| {
        judge(entry, (folder, &pictures), options)
    });
    let verdicts = verdicts.into_iter().collect::<Result<Vec<_>, _>>()?;
    let verdicts: Vec<FileVerdict> = verdicts.into_iter().flatten().collect();
    print!("{}", describe(&verdicts, options.top));
    if let Some(path) = &options.baseline {
        print!("{}", describe_changes(&load(path)?, &verdicts));
    }
    let Some(path) = &options.json else {
        return Ok(());
    };
    let text = serde_json::to_string(&verdicts)
        .map_err(|error| format!("cannot encode the comparison: {error}"))?;
    worker::write_file(path, text.as_bytes())
}

fn load_statuses(pictures: &Path) -> Result<BTreeMap<String, i32>, String> {
    let index = pictures.join("index.json");
    let text = fs::read_to_string(&index).map_err(|error| {
        format!(
            "cannot read {}, which collect-svg.py writes: {error}",
            index.display()
        )
    })?;
    serde_json::from_str(&text)
        .map_err(|error| format!("cannot parse {}: {error}", index.display()))
}

fn load(path: &Path) -> Result<Vec<FileVerdict>, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("cannot parse {}: {error}", path.display()))
}

fn judge(
    entry: &Entry,
    (ours, theirs): (&Path, &Path),
    options: &CoordinatesOptions,
) -> Result<Option<FileVerdict>, String> {
    let written = theirs.join(format!("{}.svg", entry.path));
    let text = fs::read_to_string(&written)
        .map_err(|error| format!("cannot read {}: {error}", written.display()))?;
    // A few originals are empty or cut off.
    let Ok(expected) = picture::read(&text) else {
        return Ok(None);
    };
    let kind = expected
        .kind
        .clone()
        .unwrap_or_else(|| "OTHER".into())
        .to_lowercase();
    if options.kind.as_ref().is_some_and(|wanted| *wanted != kind) {
        return Ok(None);
    }
    let svg = ours.join(format!("{}.svg", entry.path));
    let job = RenderJob {
        source: entry.file.clone(),
        root: Some(options.selection.corpus.join("files")),
        stdlib: options.stdlib.clone(),
        svg: Some(svg.clone()),
        png: None,
    };
    let verdict = match worker::render_isolated(&job, &options.workers)? {
        Outcome::Rendered => {
            read_ours(&svg).map(|ours| Verdict::Compared(compare(&ours, &expected)))?
        }
        outcome => Verdict::Failed {
            reason: format!("{}: {}", outcome.status(), outcome.message()),
        },
    };
    let bytes = fs::metadata(&entry.file).map_or(0, |data| data.len());
    Ok(Some(FileVerdict {
        path: entry.path.clone(),
        kind,
        bytes,
        verdict,
    }))
}

fn read_ours(svg: &Path) -> Result<Picture, String> {
    let text = fs::read_to_string(svg)
        .map_err(|error| format!("cannot read {}: {error}", svg.display()))?;
    picture::read(&text)
}

fn compare(ours: &Picture, theirs: &Picture) -> Comparison {
    let (our_items, their_items) =
        match_icons(ours.items.iter().collect(), theirs.items.iter().collect());
    let (their_items, our_items) = match_icons(their_items, our_items);
    let ours_by_key = group(&our_items);
    let theirs_by_key = group(&their_items);
    let none = Vec::new();
    let page = (ours.width - theirs.width)
        .abs()
        .max((ours.height - theirs.height).abs());
    let mut result = Comparison {
        shapes: theirs.items.len(),
        page,
        ..Comparison::default()
    };
    let (mut missing, mut extra) = (Vec::new(), Vec::new());
    let mut painted = Vec::new();
    for (key, expected) in &theirs_by_key {
        let found = ours_by_key.get(key).unwrap_or(&none);
        let pairs = pair(found, expected);
        for (one, other) in &pairs {
            add(&mut result, found[*one], expected[*other]);
            result
                .looks
                .extend(describe_looks(found[*one], expected[*other]));
            painted.push((found[*one], expected[*other]));
        }
        missing.extend(find_left(expected, pairs.iter().map(|pair| pair.1)));
        extra.extend(find_left(found, pairs.iter().map(|pair| pair.0)));
    }
    let unknown = ours_by_key
        .iter()
        .filter(|(key, _)| !theirs_by_key.contains_key(*key));
    extra.extend(unknown.flat_map(|(_, items)| items.iter().copied()));
    let (extra, missing) = match_letters(extra, missing);
    result.looks.extend(describe_order(&painted));
    if ours.background != theirs.background {
        let what = format!("page: {:?} for {:?}", ours.background, theirs.background);
        result.looks.push(Paint {
            what,
            shape: String::new(),
        });
    }
    result.missing = missing.into_iter().map(describe_item).collect();
    result.extra = extra.into_iter().map(describe_item).collect();
    result.worst.sort_by(|one, other| {
        spread(&other.ours, &other.theirs).total_cmp(&spread(&one.ours, &one.theirs))
    });
    result.worst.truncate(8);
    result
}

fn group<'i>(items: &[&'i Item]) -> BTreeMap<&'i str, Vec<&'i Item>> {
    let mut groups: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for item in items.iter().copied() {
        groups.entry(&item.key).or_default().push(item);
    }
    groups
}

fn find_left<'i>(items: &[&'i Item], paired: impl Iterator<Item = usize>) -> Vec<&'i Item> {
    let paired: std::collections::HashSet<usize> = paired.collect();
    let left = items
        .iter()
        .enumerate()
        .filter(|(index, _)| !paired.contains(index));
    left.map(|(_, item)| *item).collect()
}

/// Leaves out the images among `these` that `others` draw as shapes in the same box, with those shapes.
fn match_icons<'i>(these: Vec<&'i Item>, others: Vec<&'i Item>) -> (Vec<&'i Item>, Vec<&'i Item>) {
    let is_drawn = |image: &Item| {
        let mut inside = others
            .iter()
            .filter(|other| other.is_inside(image))
            .peekable();
        image.is_image() && inside.peek().is_some() && inside.all(|other| !other.is_image())
    };
    let (icons, these): (Vec<_>, Vec<_>) = these.into_iter().partition(|item| is_drawn(item));
    let is_part = |item: &Item| !item.is_image() && icons.iter().any(|icon| item.is_inside(icon));
    let others = others.into_iter().filter(|item| !is_part(item)).collect();
    (these, others)
}

/// Leaves out the letters among `texts` that `shapes` has as outlines, with those outlines: the original draws the
/// letter of a class in the font of the document, which is not always here.
fn match_letters<'i>(
    texts: Vec<&'i Item>,
    shapes: Vec<&'i Item>,
) -> (Vec<&'i Item>, Vec<&'i Item>) {
    let mut shapes = shapes;
    let mut left = Vec::new();
    for text in texts {
        match shapes.iter().position(|shape| text.is_letter_of(shape)) {
            Some(index) => {
                let outline = shapes.remove(index);
                // Holes are outlines of their own.
                shapes.retain(|shape| !shape.is_inside(outline));
            }
            None => left.push(text),
        }
    }
    (left, shapes)
}

fn describe_looks(ours: &Item, theirs_item: &Item) -> Vec<Paint> {
    let (Some(our_look), Some(their_look)) = (&ours.look, &theirs_item.look) else {
        return Vec::new();
    };
    let kind = theirs_item.key.split(' ').next().unwrap_or_default();
    let parts = [
        ("fill", &our_look.fill, &their_look.fill),
        ("stroke", &our_look.stroke, &their_look.stroke),
        ("font", &our_look.font, &their_look.font),
    ];
    let differing = parts.into_iter().filter(|(_, ours, theirs)| ours != theirs);
    let paint = |(part, ours, theirs)| Paint {
        what: format!("{kind} {part}: {ours} for {theirs}"),
        shape: describe_item(theirs_item),
    };
    differing.map(paint).collect()
}

/// Shapes that cover others in one picture and are covered by them in the other. `pairs` holds ours and theirs.
fn describe_order(pairs: &[(&Item, &Item)]) -> Vec<Paint> {
    if pairs.len() > MOST_COMPARED {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (index, one) in pairs.iter().enumerate() {
        for other in &pairs[index + 1..] {
            // Items of a picture lie in one list, in the order of painting.
            let is_swapped = (std::ptr::from_ref(one.0) < std::ptr::from_ref(other.0))
                != (std::ptr::from_ref(one.1) < std::ptr::from_ref(other.1));
            if is_swapped && hides(one.1, other.1) {
                let mut kinds =
                    [one.1, other.1].map(|item| item.key.split(' ').next().unwrap_or_default());
                kinds.sort_unstable();
                let shape = format!("{} / {}", describe_item(one.1), describe_item(other.1));
                found.push(Paint {
                    what: format!("order: {} and {}", kinds[0], kinds[1]),
                    shape,
                });
            }
        }
    }
    found
}

/// Whether the order of two shapes shows: they overlap and one is filled.
fn hides(one: &Item, other: &Item) -> bool {
    let is_filled = |item: &Item| {
        item.look.as_ref().is_some_and(|look| look.fill != "none") && !item.key.starts_with("text ")
    };
    let is_repeated = |item: &Item| item.look.as_ref().is_some_and(|look| look.is_repeated);
    if is_repeated(one) || is_repeated(other) {
        return false;
    }
    let (Some(first), Some(second)) = (cover(one), cover(other)) else {
        return false;
    };
    let overlaps =
        |axis: usize| first[axis] + 1. < second[axis + 2] && second[axis] + 1. < first[axis + 2];
    (is_filled(one) || is_filled(other)) && overlaps(0) && overlaps(1)
}

fn cover(item: &Item) -> Option<[f64; 4]> {
    match (
        item.key.starts_with("text "),
        item.place.as_slice(),
        item.size.as_slice(),
    ) {
        (true, [x, y], [size, width, ..]) => Some([*x, y - 0.7 * size, x + width, *y]),
        _ => item.bounds(),
    }
}

fn describe_item(item: &Item) -> String {
    format!("{} {:?} {:?}", item.key, item.place, item.size)
}

fn add(result: &mut Comparison, ours: &Item, theirs: &Item) {
    let (place, size) = (
        spread(&ours.place, &theirs.place),
        spread(&ours.size, &theirs.size),
    );
    result.place = result.place.max(place);
    result.size = result.size.max(size);
    if place.max(size) > STEPS[0] + ROUNDING {
        let numbers = |item: &Item| [item.place.clone(), item.size.clone()].concat();
        result.worst.push(Difference {
            what: theirs.key.clone(),
            ours: numbers(ours),
            theirs: numbers(theirs),
        });
    }
}

/// The greatest difference of two lists; what only one of them has does not count.
fn spread(one: &[f64], other: &[f64]) -> f64 {
    one.iter()
        .zip(other)
        .map(|(one, other)| (one - other).abs())
        .fold(0., f64::max)
}

fn distance(one: &Item, other: &Item) -> f64 {
    spread(&one.place, &other.place).max(spread(&one.size, &other.size))
}

/// Pairs the nearest shapes first, or in the order of drawing when that fits better.
fn pair(ours: &[&Item], theirs: &[&Item]) -> Vec<(usize, usize)> {
    let in_order: Vec<(usize, usize)> = (0..ours.len().min(theirs.len()))
        .map(|index| (index, index))
        .collect();
    if ours.len().max(theirs.len()) > MOST_COMPARED {
        return in_order;
    }
    let nearest = pair_nearest(ours, theirs);
    let worst = |pairs: &[(usize, usize)]| {
        pairs
            .iter()
            .map(|(one, other)| distance(ours[*one], theirs[*other]))
            .fold(0., f64::max)
    };
    if ours.len() == theirs.len() && worst(&in_order) <= worst(&nearest) {
        in_order
    } else {
        nearest
    }
}

fn pair_nearest(ours: &[&Item], theirs: &[&Item]) -> Vec<(usize, usize)> {
    let all = (0..ours.len()).flat_map(|one| (0..theirs.len()).map(move |other| (one, other)));
    let mut all: Vec<(f64, usize, usize)> = all
        .map(|(one, other)| (distance(ours[one], theirs[other]), one, other))
        .collect();
    all.sort_by(|one, other| one.0.total_cmp(&other.0));
    let (mut used_ours, mut used_theirs) = (vec![false; ours.len()], vec![false; theirs.len()]);
    let mut pairs = Vec::new();
    for (_, one, other) in all {
        if used_ours[one] || used_theirs[other] {
            continue;
        }
        (used_ours[one], used_theirs[other]) = (true, true);
        pairs.push((one, other));
    }
    pairs
}

fn describe(verdicts: &[FileVerdict], top: usize) -> String {
    let mut text = format!(
        "{:<14}{:>6}{:>8}{:>8}{:>8}{:>8}{:>9}{:>8}\n",
        "kind", "files", "0.01", "0.5", "2", "look", "missing", "failed"
    );
    let mut kinds: BTreeMap<&str, Vec<&FileVerdict>> = BTreeMap::new();
    for verdict in verdicts {
        kinds.entry(&verdict.kind).or_default().push(verdict);
    }
    for (kind, files) in &kinds {
        text += &describe_kind(kind, files);
    }
    text += &describe_kind("total", &verdicts.iter().collect::<Vec<_>>());
    text += &describe_common_looks(verdicts, top);
    let is_alone = verdicts.len() == 1;
    let mut failing: Vec<&FileVerdict> = verdicts
        .iter()
        .filter(|file| is_alone || !file.agrees(STEPS[0]))
        .collect();
    failing.sort_by_key(|file| file.bytes);
    text += "\nsmallest files that differ\n";
    let is_detailed = failing.len() == 1;
    text.extend(
        failing
            .iter()
            .take(top)
            .map(|file| describe_file(file, is_detailed)),
    );
    text
}

/// The differences in paint that most files have, each with its smallest file.
fn describe_common_looks(verdicts: &[FileVerdict], top: usize) -> String {
    let mut files: BTreeMap<(&str, &str), Vec<&FileVerdict>> = BTreeMap::new();
    for file in verdicts {
        let looks: BTreeSet<&str> = file
            .looks()
            .iter()
            .map(|paint| paint.what.as_str())
            .collect();
        for look in looks {
            files.entry((&file.kind, look)).or_default().push(file);
        }
    }
    let mut common: Vec<_> = files.into_iter().collect();
    common.sort_by_key(|(_, files)| Reverse(files.len()));
    let lines = common.iter().take(top).map(|((kind, look), files)| {
        let smallest = files
            .iter()
            .min_by_key(|file| file.bytes)
            .map_or("", |file| &file.path);
        format!("{:>5} {kind}: {look}\n        {smallest}\n", files.len())
    });
    format!(
        "\ndifferent paint, ours for theirs\n{}",
        lines.collect::<String>()
    )
}

fn describe_kind(kind: &str, files: &[&FileVerdict]) -> String {
    let count = |tolerance: f64| files.iter().filter(|file| file.agrees(tolerance)).count();
    let [exact, near, close] = STEPS.map(count);
    let alike = files
        .iter()
        .filter(|file| file.agrees(STEPS[0]) && file.looks().is_empty())
        .count();
    let incomplete = |file: &&&FileVerdict| matches!(&file.verdict, Verdict::Compared(found) if !(found.missing.is_empty() && found.extra.is_empty()));
    let missing = files.iter().filter(incomplete).count();
    let failed = files
        .iter()
        .filter(|file| matches!(file.verdict, Verdict::Failed { .. }))
        .count();
    format!(
        "{kind:<14}{:>6}{exact:>8}{near:>8}{close:>8}{alike:>8}{missing:>9}{failed:>8}\n",
        files.len()
    )
}

fn describe_file(file: &FileVerdict, is_detailed: bool) -> String {
    let found = match &file.verdict {
        Verdict::Failed { reason } => {
            return format!("  {} ({}): {reason}\n", file.path, file.kind);
        }
        Verdict::Compared(found) => found,
    };
    let mut text = format!(
        "  {} ({}): place {:.3} size {:.3} page {:.3} missing {} extra {} of {}\n",
        file.path,
        file.kind,
        found.place,
        found.size,
        found.page,
        found.missing.len(),
        found.extra.len(),
        found.shapes
    );
    let shown = if is_detailed { 40 } else { 0 };
    // Writing to a String cannot fail.
    for Difference { what, ours, theirs } in found.worst.iter().take(shown) {
        let _ = writeln!(
            text,
            "    {what}\n      ours   {ours:.3?}\n      theirs {theirs:.3?}"
        );
    }
    for Paint { what, shape } in found.looks.iter().take(shown) {
        let _ = writeln!(text, "    {what}\n      {shape}");
    }
    for (name, items) in [("missing", &found.missing), ("extra", &found.extra)] {
        for item in items.iter().take(shown) {
            let _ = writeln!(text, "    {name} {item}");
        }
    }
    text
}

/// The number of the tolerance steps a file meets.
fn grade(file: &FileVerdict) -> usize {
    STEPS.iter().filter(|step| file.agrees(**step)).count()
}

fn describe_changes(old: &[FileVerdict], new: &[FileVerdict]) -> String {
    let before: BTreeMap<&str, usize> = old
        .iter()
        .map(|file| (file.path.as_str(), grade(file)))
        .collect();
    let known = new
        .iter()
        .filter_map(|file| Some((file, *before.get(file.path.as_str())?, grade(file))));
    let (mut worse, mut better) = (Vec::new(), 0);
    for (file, old, new) in known {
        better += usize::from(new > old);
        if new < old {
            worse.push((file, Reverse(old - new)));
        }
    }
    worse.sort_by_key(|(_, loss)| *loss);
    let mut text = format!("\nbetter than before: {better}, worse: {}\n", worse.len());
    text.extend(
        worse
            .iter()
            .take(30)
            .map(|(file, _)| describe_file(file, false)),
    );
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(shapes: &str) -> Picture {
        picture::read(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="8">{shapes}</svg>"#
        ))
        .unwrap()
    }

    #[test]
    fn should_give_the_greatest_difference_of_paired_shapes() {
        // given
        let theirs = picture(
            r#"<text x="1" y="1">a</text><rect x="1" width="5" height="5"/><rect x="50" width="5" height="5"/>"#,
        );
        let ours = picture(
            r#"<rect x="50" width="5" height="5"/><rect x="1.25" width="6" height="5"/><text x="1" y="1">a</text>"#,
        );
        // when
        let found = compare(&ours, &theirs);
        // then
        assert_eq!((found.place, found.size), (0.25, 1.));
        assert!(found.agrees(2.));
        assert!(!found.agrees(0.5));
    }

    #[test]
    fn should_accept_an_icon_drawn_as_shapes_in_the_box_of_the_image() {
        // given
        let theirs = picture(
            r#"<image x="10" y="10" width="20" height="20"/><rect x="50" width="5" height="5"/>"#,
        );
        let ours = picture(
            r#"<ellipse cx="20" cy="15" rx="4" ry="4"/><rect x="50" width="5" height="5"/>"#,
        );
        // when
        let found = [compare(&ours, &theirs), compare(&theirs, &ours)];
        // then
        assert!(found.iter().all(|found| found.agrees(0.01)), "{found:?}");
    }

    #[test]
    fn should_accept_a_letter_only_at_the_place_of_its_outline() {
        // given
        let theirs = picture(r#"<path d="M10,8 C14,8 14,20 10,20 Z"/>"#);
        let ours = [
            r#"<text x="9" y="20" font-size="17">C</text>"#,
            r#"<text x="29" y="20" font-size="17">C</text>"#,
        ];
        // when
        let found = ours.map(|ours| compare(&picture(ours), &theirs).agrees(0.01));
        // then
        assert_eq!(found, [true, false]);
    }

    #[test]
    fn should_never_agree_when_a_shape_is_missing() {
        // given
        let theirs = picture(r#"<text x="1" y="1">a</text><text x="1" y="9">b</text>"#);
        let ours = picture(r#"<text x="1" y="1">a</text><text x="1" y="9">c</text>"#);
        // when
        let found = compare(&ours, &theirs);
        // then
        assert_eq!((found.missing.len(), found.extra.len()), (1, 1));
        assert!(!found.agrees(1000.));
    }
}
