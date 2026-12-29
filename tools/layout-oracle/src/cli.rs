use crate::corpus::Selection;
use std::{collections::BTreeMap, path::PathBuf, time::Duration};

pub const HELP: &str =
    "layout-oracle dump --corpus DIR --dot FILE --out DIR [options]
                    Write the original's layout of every DOT file; FILE is the dot built by crates/graphviz-layout/oracle/build.sh
  --reference FILE  Also check that FILE, an unchanged dot, prints the same
layout-oracle compare --corpus DIR --dumps DIR [options]
                    Lay every file out with graphviz-layout and compare it with its dump
  --actual DIR      Compare the dumps in DIR instead of graphviz-layout
  --json FILE       Save the results
  --baseline FILE   Compare with earlier results
  --top N           Differing files to list, the smallest first (default 30)
layout-oracle diff OLD.json NEW.json   Compare two saved results
Options for dump and compare:
  --family NAME     A family and its sub-families (dot covers dot-html)
  --path TEXT       Files whose path contains TEXT; for up to 3 files compare lists every stage
  --jobs N          Parallel processes (default 8)
  --timeout SECS    Limit for one file (default 120 for dump, 20 for compare)
A stage agrees when every number is within 0.01 pt. \"=\" counts the files that are equal in every bit.";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Dump(DumpOptions),
    Compare(CompareOptions),
    CompareOne(CompareJob),
    Diff { old: PathBuf, new: PathBuf },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Workers {
    pub jobs: usize,
    pub timeout: Duration,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DumpOptions {
    pub selection: Selection,
    pub workers: Workers,
    pub dot: PathBuf,
    pub reference: Option<PathBuf>,
    pub out: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CompareOptions {
    pub selection: Selection,
    pub workers: Workers,
    pub dumps: PathBuf,
    pub actual: Option<PathBuf>,
    pub json: Option<PathBuf>,
    pub baseline: Option<PathBuf>,
    pub top: usize,
}

/// One file for a child process.
#[derive(Debug, PartialEq, Eq)]
pub struct CompareJob {
    pub dump: PathBuf,
    pub actual: Option<PathBuf>,
}

const SHARED: [&str; 5] = ["--corpus", "--family", "--path", "--jobs", "--timeout"];
const DUMP: [&str; 3] = ["--dot", "--reference", "--out"];
const COMPARE: [&str; 5] = ["--dumps", "--actual", "--json", "--baseline", "--top"];
const COMPARE_ONE: [&str; 2] = ["--dump", "--actual"];

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let args: Vec<String> = args.into_iter().collect();
    let Some((name, rest)) = args.split_first() else {
        return Ok(Command::Help);
    };
    match name.as_str() {
        "--help" | "help" => Ok(Command::Help),
        "dump" => parse_dump(&Options::parse(rest, &[&SHARED, &DUMP])?),
        "compare" => parse_compare(&Options::parse(rest, &[&SHARED, &COMPARE])?),
        "compare-one" => parse_compare_one(&Options::parse(rest, &[&COMPARE_ONE])?),
        "diff" => parse_diff(rest),
        _ => Err(format!("unknown command {name:?}; see --help")),
    }
}

fn parse_dump(options: &Options) -> Result<Command, String> {
    Ok(Command::Dump(DumpOptions {
        selection: options.selection()?,
        workers: options.workers(120)?,
        dot: options.absolute("--dot")?,
        reference: options
            .path("--reference")
            .map(|_| options.absolute("--reference"))
            .transpose()?,
        out: options.absolute("--out")?,
    }))
}

fn parse_compare(options: &Options) -> Result<Command, String> {
    Ok(Command::Compare(CompareOptions {
        selection: options.selection()?,
        workers: options.workers(20)?,
        dumps: options.required("--dumps")?,
        actual: options.path("--actual"),
        json: options.path("--json"),
        baseline: options.path("--baseline"),
        top: options.count("--top", 30)?,
    }))
}

fn parse_compare_one(options: &Options) -> Result<Command, String> {
    Ok(Command::CompareOne(CompareJob {
        dump: options.required("--dump")?,
        actual: options.path("--actual"),
    }))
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

    /// The original runs in the folder of its input, so its paths may not depend on ours.
    fn absolute(&self, name: &str) -> Result<PathBuf, String> {
        let path = self.required(name)?;
        std::path::absolute(&path)
            .map_err(|error| format!("cannot use {name} {}: {error}", path.display()))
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

    fn workers(&self, timeout: usize) -> Result<Workers, String> {
        Ok(Workers {
            jobs: self.count("--jobs", 8)?.min(64),
            timeout: Duration::from_secs(self.count("--timeout", timeout)? as u64),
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
    fn should_parse_a_comparison() {
        // given
        let line = "compare --corpus c --dumps d --family dot --jobs 3";

        // when
        let command = parse_words(line).unwrap();

        // then
        let Command::Compare(options) = command else {
            panic!("expected a comparison, got {command:?}");
        };
        assert_eq!(options.selection.family.as_deref(), Some("dot"));
        assert_eq!((options.workers.jobs, options.top), (3, 30));
        assert_eq!(options.actual, None);
    }

    #[test]
    fn should_name_an_unknown_option() {
        // given
        let line = "compare --corpus c --dumps d --colour red";

        // when
        let error = parse_words(line).unwrap_err();

        // then
        assert!(error.contains("--colour"), "{error}");
    }

    #[test]
    fn should_make_the_paths_of_a_dump_absolute() {
        // given
        let line = "dump --corpus c --dot build/dot --out dumps";

        // when
        let command = parse_words(line).unwrap();

        // then
        let Command::Dump(options) = command else {
            panic!("expected a dump, got {command:?}");
        };
        assert!(options.dot.is_absolute() && options.out.is_absolute());
    }
}
