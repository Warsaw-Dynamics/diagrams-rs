use std::{collections::BTreeMap, path::PathBuf, time::Duration};

pub const HELP: &str =
    "diagram-corpus run --corpus DIR [options]    Render every file and report the outcomes
  --json FILE       Save the results
  --baseline FILE   Compare with earlier results
  --svg DIR         Write our SVG files
  --png DIR         Write our PNG files
  --jobs N          Parallel renders (default 8)
  --timeout SECS    Limit for one file (default 20)
  --top N           Rejection reasons to list (default 30)
diagram-corpus diff OLD.json NEW.json        Compare two saved results
diagram-corpus sheet --corpus DIR --refs DIR --out DIR [options]
                                             Put our PNG (left) beside the original's (right)
  --only rendered|rejected   Restrict to files we render or reject
  --limit N         Files to show, spread over the selection (default 24)
  --per-page N      Pairs on a page (default 4)
  --jobs, --timeout as above
diagram-corpus svek --refs DIR [options]      Compare the graphs we lay out with those PlantUML sent to dot
  --family NAME     Such as class, state or c4
  --path TEXT       Graphs whose path contains TEXT
  --json FILE       Save every comparison with its first difference
  --out DIR         Write our graphs
  --stdlib DIR      PlantUML's own libraries, unpacked by UnpackStdlib.java
diagram-corpus coordinates --corpus DIR --refs DIR [options]
                                             Compare our coordinates with those of the original's SVG files
  --kind NAME       PlantUML's kind of diagram: sequence, activity, gantt...
  --top N           Differing files to list, smallest first (default 30); one file alone is shown in detail
  --svg DIR         Keep our SVG files
  --json, --baseline, --jobs, --timeout as above
diagram-corpus places --refs DIR [options]    Compare where texts and links are in our pictures and in PlantUML's,
                                             options as above, --out for our pictures
diagram-corpus scene --corpus DIR --refs DIR [options]
                                             Compare our scenes of DOT files with the SVG of bin/dot, mark by mark;
                                             --json, --jobs and --top as above
diagram-corpus fuzz --corpus DIR --out DIR [options]
                                             Render damaged copies of every file; the ones that fail stay in --out
  --seed N          Which copies to make (default 1)
  --count N         Copies of each file (default 50)
  --jobs, --timeout as above; the timeout is for all copies of a file
Selection, for run, sheet, coordinates, scene and fuzz:
  --family NAME     A family and its sub-families (dot covers dot-html)
  --path TEXT       Files whose path contains TEXT
--refs defaults to $DIAGRAM_REFS and holds plantuml-mit.jar, bin/dot and the originals cache.";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Run(RunOptions),
    Diff { old: PathBuf, new: PathBuf },
    Sheet(SheetOptions),
    RenderOne(RenderJob),
    Svek(SvekOptions),
    Coordinates(CoordinatesOptions),
    Places(SvekOptions),
    Scene(RunOptions, PathBuf),
    Fuzz(FuzzOptions),
    FuzzOne(FuzzJob),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Selection {
    pub corpus: PathBuf,
    pub family: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Workers {
    pub jobs: usize,
    pub timeout: Duration,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RunOptions {
    pub selection: Selection,
    pub workers: Workers,
    pub json: Option<PathBuf>,
    pub baseline: Option<PathBuf>,
    pub svg: Option<PathBuf>,
    pub png: Option<PathBuf>,
    pub top: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SheetOptions {
    pub selection: Selection,
    pub workers: Workers,
    pub refs: PathBuf,
    pub out: PathBuf,
    pub only: Option<Only>,
    pub limit: usize,
    pub per_page: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SvekOptions {
    pub refs: PathBuf,
    pub family: Option<String>,
    pub path: Option<String>,
    pub json: Option<PathBuf>,
    pub out: Option<PathBuf>,
    /// The unpacked libraries of PlantUML, for sources that include them.
    pub stdlib: Option<PathBuf>,
    pub jobs: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CoordinatesOptions {
    pub selection: Selection,
    pub workers: Workers,
    pub refs: PathBuf,
    pub stdlib: Option<PathBuf>,
    pub kind: Option<String>,
    pub svg: Option<PathBuf>,
    pub json: Option<PathBuf>,
    pub baseline: Option<PathBuf>,
    pub top: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FuzzOptions {
    pub selection: Selection,
    pub workers: Workers,
    pub out: PathBuf,
    pub seed: u64,
    pub count: usize,
}

/// `count` damaged copies of one file for a child process; `mutant` holds the one being rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzJob {
    pub source: PathBuf,
    pub mutant: PathBuf,
    pub seed: u64,
    pub count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Only {
    Rendered,
    Rejected,
}

/// One file for a child process, with the outputs it should write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderJob {
    pub source: PathBuf,
    /// Files in this folder may be included; without it only the bundled libraries.
    pub root: Option<PathBuf>,
    /// The unpacked libraries of PlantUML, for sources in `root` that include them.
    pub stdlib: Option<PathBuf>,
    pub svg: Option<PathBuf>,
    pub png: Option<PathBuf>,
}

const SELECTION: [&str; 5] = ["--corpus", "--family", "--path", "--jobs", "--timeout"];
const RUN: [&str; 5] = ["--json", "--baseline", "--svg", "--png", "--top"];
const SHEET: [&str; 5] = ["--refs", "--out", "--only", "--limit", "--per-page"];
const SVEK: [&str; 7] = [
    "--refs", "--stdlib", "--family", "--path", "--json", "--out", "--jobs",
];
const COORDINATES: [&str; 7] = [
    "--refs",
    "--stdlib",
    "--kind",
    "--svg",
    "--json",
    "--baseline",
    "--top",
];
const SCENE: [&str; 3] = ["--refs", "--json", "--top"];
const FUZZ: [&str; 3] = ["--out", "--seed", "--count"];
const FUZZ_ONE: [&str; 4] = ["--source", "--mutant", "--seed", "--count"];

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let args: Vec<String> = args.into_iter().collect();
    let Some((name, rest)) = args.split_first() else {
        return Ok(Command::Help);
    };
    match name.as_str() {
        "--help" | "help" => Ok(Command::Help),
        "run" => parse_run(&Options::parse(rest, &[&SELECTION, &RUN])?),
        "scene" => parse_scene(&Options::parse(rest, &[&SELECTION, &SCENE])?),
        "sheet" => parse_sheet(&Options::parse(rest, &[&SELECTION, &SHEET])?),
        "diff" => parse_diff(rest),
        "coordinates" => parse_coordinates(&Options::parse(rest, &[&SELECTION, &COORDINATES])?),
        "svek" => parse_svek(&Options::parse(rest, &[&SVEK])?).map(Command::Svek),
        "places" => parse_svek(&Options::parse(rest, &[&SVEK])?).map(Command::Places),
        "fuzz" => parse_fuzz(&Options::parse(rest, &[&SELECTION, &FUZZ])?),
        "fuzz-one" => parse_fuzz_one(&Options::parse(rest, &[&FUZZ_ONE])?),
        "render-one" => parse_render_one(&Options::parse(
            rest,
            &[&["--source", "--root", "--stdlib", "--svg", "--png"]],
        )?),
        _ => Err(format!("unknown command {name:?}; see --help")),
    }
}

fn parse_diff(paths: &[String]) -> Result<Command, String> {
    match paths {
        [old, new] => Ok(Command::Diff {
            old: old.into(),
            new: new.into(),
        }),
        _ => Err(format!("diff needs OLD.json and NEW.json, got {paths:?}")),
    }
}

fn parse_scene(options: &Options) -> Result<Command, String> {
    Ok(Command::Scene(read_run(options)?, find_refs(options)?))
}

fn parse_run(options: &Options) -> Result<Command, String> {
    read_run(options).map(Command::Run)
}

fn read_run(options: &Options) -> Result<RunOptions, String> {
    Ok(RunOptions {
        selection: options.selection()?,
        workers: options.workers()?,
        json: options.path("--json"),
        baseline: options.path("--baseline"),
        svg: options.path("--svg"),
        png: options.path("--png"),
        top: options.count("--top", 30)?,
    })
}

fn parse_sheet(options: &Options) -> Result<Command, String> {
    let refs = options
        .path("--refs")
        .or_else(|| std::env::var_os("DIAGRAM_REFS").map(PathBuf::from))
        .ok_or("sheet needs --refs DIR or DIAGRAM_REFS")?;
    Ok(Command::Sheet(SheetOptions {
        selection: options.selection()?,
        workers: options.workers()?,
        refs,
        out: options.required("--out")?,
        only: options
            .0
            .get("--only")
            .map(|value| parse_only(value))
            .transpose()?,
        limit: options.count("--limit", 24)?,
        per_page: options.count("--per-page", 4)?,
    }))
}

fn parse_svek(options: &Options) -> Result<SvekOptions, String> {
    Ok(SvekOptions {
        refs: find_refs(options)?,
        family: options.0.get("--family").cloned(),
        path: options.0.get("--path").cloned(),
        json: options.path("--json"),
        out: options.path("--out"),
        stdlib: options.path("--stdlib"),
        jobs: options.count("--jobs", 8)?.min(64),
    })
}

fn parse_coordinates(options: &Options) -> Result<Command, String> {
    Ok(Command::Coordinates(CoordinatesOptions {
        selection: options.selection()?,
        workers: options.workers()?,
        refs: find_refs(options)?,
        stdlib: options.path("--stdlib"),
        kind: options.0.get("--kind").cloned(),
        svg: options.path("--svg"),
        json: options.path("--json"),
        baseline: options.path("--baseline"),
        top: options.count("--top", 30)?,
    }))
}

fn find_refs(options: &Options) -> Result<PathBuf, String> {
    let refs = options
        .path("--refs")
        .or_else(|| std::env::var_os("DIAGRAM_REFS").map(PathBuf::from))
        .ok_or("needs --refs DIR or DIAGRAM_REFS")?;
    refs.canonicalize()
        .map_err(|error| format!("cannot use {}: {error}", refs.display()))
}

fn parse_only(value: &str) -> Result<Only, String> {
    match value {
        "rendered" => Ok(Only::Rendered),
        "rejected" => Ok(Only::Rejected),
        _ => Err(format!("--only {value:?} must be rendered or rejected")),
    }
}

fn parse_render_one(options: &Options) -> Result<Command, String> {
    Ok(Command::RenderOne(RenderJob {
        source: options.required("--source")?,
        root: options.path("--root"),
        stdlib: options.path("--stdlib"),
        svg: options.path("--svg"),
        png: options.path("--png"),
    }))
}

fn parse_fuzz(options: &Options) -> Result<Command, String> {
    Ok(Command::Fuzz(FuzzOptions {
        selection: options.selection()?,
        workers: Workers {
            timeout: Duration::from_secs(options.count("--timeout", 300)? as u64),
            ..options.workers()?
        },
        out: options.required("--out")?,
        seed: options.count("--seed", 1)? as u64,
        count: options.count("--count", 50)?,
    }))
}

fn parse_fuzz_one(options: &Options) -> Result<Command, String> {
    Ok(Command::FuzzOne(FuzzJob {
        source: options.required("--source")?,
        mutant: options.required("--mutant")?,
        seed: options.count("--seed", 1)? as u64,
        count: options.count("--count", 50)?,
    }))
}

struct Options(BTreeMap<String, String>);

impl Options {
    fn parse(args: &[String], known: &[&[&str]]) -> Result<Self, String> {
        args.chunks(2)
            .map(|pair| match pair {
                [name, value] if known.concat().contains(&name.as_str()) => {
                    Ok((name.clone(), value.clone()))
                }
                [name, _] => Err(format!("unknown option {name:?}; see --help")),
                _ => Err(format!("option {pair:?} needs a value")),
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    fn path(&self, name: &str) -> Option<PathBuf> {
        self.0.get(name).map(PathBuf::from)
    }

    fn required(&self, name: &str) -> Result<PathBuf, String> {
        self.path(name).ok_or_else(|| format!("{name} is required"))
    }

    fn count(&self, name: &str, default: usize) -> Result<usize, String> {
        let Some(value) = self.0.get(name) else {
            return Ok(default);
        };
        value
            .parse()
            .ok()
            .filter(|count| (1..=100_000).contains(count))
            .ok_or_else(|| format!("{name} {value:?} must be a number in 1..=100000"))
    }

    fn selection(&self) -> Result<Selection, String> {
        Ok(Selection {
            corpus: self.required("--corpus")?,
            family: self.0.get("--family").cloned(),
            path: self.0.get("--path").cloned(),
        })
    }

    fn workers(&self) -> Result<Workers, String> {
        Ok(Workers {
            jobs: self.count("--jobs", 8)?.min(64),
            timeout: Duration::from_secs(self.count("--timeout", 20)? as u64),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_words(line: &str) -> Result<Command, String> {
        parse(line.split_whitespace().map(String::from))
    }

    #[test]
    fn should_parse_a_filtered_run() {
        // given
        let line = "run --corpus files --family dot --jobs 3";

        // when
        let command = parse_words(line).unwrap();

        // then
        let Command::Run(options) = command else {
            panic!("expected a run, got {command:?}");
        };
        assert_eq!(options.selection.family.as_deref(), Some("dot"));
        assert_eq!(options.workers.jobs, 3);
        assert_eq!(options.top, 30);
    }

    #[test]
    fn should_name_an_unknown_option() {
        // given
        let line = "run --corpus files --colour red";

        // when
        let error = parse_words(line).unwrap_err();

        // then
        assert!(error.contains("--colour"), "{error}");
    }

    #[test]
    fn should_reject_an_unbounded_count() {
        // given
        let line = "run --corpus files --timeout 0";

        // when
        let error = parse_words(line).unwrap_err();

        // then
        assert!(error.contains("--timeout \"0\""), "{error}");
    }
}
