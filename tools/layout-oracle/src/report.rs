use crate::compare::{STAGES, StageResult};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    Compared {
        stages: Vec<StageResult>,
    },
    /// None of the file's graphs asks for the dot engine.
    OtherEngine {
        engines: Vec<String>,
    },
    /// Our layout returned an error.
    Failed {
        message: String,
    },
    Crashed {
        message: String,
    },
    TimedOut,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileResult {
    pub path: String,
    pub family: String,
    /// Nodes and edges.
    pub size: usize,
    #[serde(flatten)]
    pub outcome: Outcome,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub files: Vec<FileResult>,
}

impl FileResult {
    pub fn stages(&self) -> &[StageResult] {
        match &self.outcome {
            Outcome::Compared { stages } => stages,
            _ => &[],
        }
    }

    /// Whether the finished layout agrees with the original's.
    pub fn passes(&self) -> bool {
        self.stages()
            .iter()
            .any(|stage| stage.stage == "final" && stage.agrees())
    }

    pub fn first_difference(&self) -> Option<&StageResult> {
        self.stages().iter().find(|stage| !stage.agrees())
    }

    /// `rank`, `failed`, ...: where a file stops agreeing, or `agrees`.
    pub fn status(&self) -> &str {
        match &self.outcome {
            Outcome::Compared { .. } => self
                .first_difference()
                .map_or("agrees", |stage| stage.stage.as_str()),
            Outcome::OtherEngine { .. } => "other engine",
            Outcome::Failed { .. } => "failed",
            Outcome::Crashed { .. } => "crashed",
            Outcome::TimedOut => "timed out",
        }
    }

    /// How far a file gets, for telling better from worse.
    pub fn progress(&self) -> usize {
        match &self.outcome {
            Outcome::Crashed { .. } | Outcome::TimedOut => 0,
            Outcome::Failed { .. } => 1,
            Outcome::OtherEngine { .. } => STAGES.len() + 2,
            Outcome::Compared { .. } => {
                let stage = self.first_difference().map(|stage| stage.stage.as_str());
                let position = STAGES.iter().position(|name| Some(*name) == stage);
                2 + position.unwrap_or(STAGES.len())
            }
        }
    }
}

pub fn load(path: &Path) -> Result<Report, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read results {}: {error}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|error| format!("cannot parse results {}: {error}", path.display()))
}

pub fn save(report: &Report, path: &Path) -> Result<(), String> {
    let text = serde_json::to_string_pretty(report)
        .map_err(|error| format!("cannot encode results: {error}"))?;
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

impl Report {
    pub fn from_results(mut files: Vec<FileResult>) -> Self {
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Self { files }
    }

    /// The counts per family and stage, then the first `top` files that differ, the smallest first.
    pub fn describe(&self, top: usize) -> String {
        let details = match self.files.as_slice() {
            files @ ([_] | [_, _] | [_, _, _]) => files.iter().map(describe_stages).collect(),
            _ => self.describe_differing(top),
        };
        format!("{}\n{details}", self.describe_families())
    }

    fn describe_families(&self) -> String {
        let mut families: BTreeMap<&str, Vec<&FileResult>> = BTreeMap::new();
        for file in &self.files {
            families.entry(&file.family).or_default().push(file);
        }
        let mut text = format!("{:<22}{:>6}", "family", "files");
        for stage in STAGES {
            let _ = write!(text, "{stage:>13}");
        }
        text += "   not compared\n";
        let total = self.files.iter().collect();
        for (family, files) in families.into_iter().chain([("total", total)]) {
            text += &describe_family(family, &files);
        }
        text
    }

    fn describe_differing(&self, top: usize) -> String {
        let mut differing: Vec<&FileResult> = self
            .files
            .iter()
            .filter(|file| !matches!(file.status(), "agrees" | "other engine"))
            .collect();
        differing.sort_by_key(|file| (file.size, &file.path));
        let mut text = format!("{} files differ\n", differing.len());
        text.extend(differing.iter().take(top).map(|file| describe_first(file)));
        text
    }
}

fn describe_family(family: &str, files: &[&FileResult]) -> String {
    let mut text = format!("{family:<22}{:>6}", files.len());
    for name in STAGES {
        let results = files.iter().flat_map(|file| file.stages());
        let results: Vec<_> = results.filter(|result| result.stage == name).collect();
        let agreeing = results.iter().filter(|result| result.agrees()).count();
        let equal = results
            .iter()
            .filter(|result| result.is_bit_equal())
            .count();
        let _ = write!(text, "{:>13}", format!("{agreeing} (={equal})"));
    }
    let mut others: BTreeMap<&str, usize> = BTreeMap::new();
    for file in files.iter().filter(|file| file.stages().is_empty()) {
        *others.entry(file.status()).or_default() += 1;
    }
    let others: Vec<String> = others
        .into_iter()
        .map(|(status, count)| format!("{count} {status}"))
        .collect();
    text + "   " + &others.join(", ") + "\n"
}

fn describe_first(file: &FileResult) -> String {
    let head = format!(
        "{:>6}  {} ({})\n        ",
        file.size, file.path, file.family
    );
    head + &match &file.outcome {
        Outcome::Failed { message } | Outcome::Crashed { message } => {
            let line = message.lines().next().unwrap_or_default();
            format!("{}: {line}\n", file.status())
        }
        _ => file
            .first_difference()
            .map_or_else(|| format!("{}\n", file.status()), describe_stage),
    }
}

fn describe_stages(file: &FileResult) -> String {
    if file.stages().is_empty() {
        return describe_first(file);
    }
    let head = format!(
        "{} ({}, {} nodes and edges)\n",
        file.path, file.family, file.size
    );
    file.stages()
        .iter()
        .fold(head, |text, stage| text + "  " + &describe_stage(stage))
}

fn describe_stage(stage: &StageResult) -> String {
    if stage.is_absent {
        return format!("{}: no result of ours\n", stage.stage);
    }
    let Some(first) = &stage.first else {
        return format!(
            "{}: agrees, {} of {} numbers equal, largest difference {:.3e}\n",
            stage.stage, stage.bit_equal, stage.numbers, stage.max_difference
        );
    };
    format!(
        "{}: {} is {}, should be {} ({} differences)\n",
        stage.stage, first.place, first.actual, first.expected, stage.differences
    )
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::compare::Difference;

    /// A result of `size` nodes that differs first in the given stage.
    pub fn result(path: &str, size: usize, differing: Option<&str>) -> FileResult {
        let stages = STAGES.map(|stage| {
            let is_wrong = differing == Some(stage);
            StageResult {
                stage: stage.into(),
                numbers: 2,
                bit_equal: 2 - usize::from(is_wrong),
                differences: usize::from(is_wrong),
                first: is_wrong.then(|| Difference {
                    place: "nodes[0].rank (node \"a\")".into(),
                    expected: "1".into(),
                    actual: "2".into(),
                }),
                ..StageResult::default()
            }
        });
        FileResult {
            path: path.into(),
            family: "dot-html".into(),
            size,
            outcome: Outcome::Compared {
                stages: stages.into(),
            },
        }
    }

    #[test]
    fn should_list_the_smallest_differing_file_first() {
        // given
        let files = vec![
            result("big", 90, Some("rank")),
            result("good", 1, None),
            result("small", 5, Some("splines")),
            result("also good", 2, None),
        ];

        // when
        let text = Report::from_results(files).describe(5);

        // then
        assert!(text.contains("2 files differ\n     5  small"), "{text}");
        assert!(
            text.contains("rank: nodes[0].rank (node \"a\") is 2, should be 1 (1 differences)"),
            "{text}"
        );
        assert!(text.contains("       4 (=4)       3 (=3)"), "{text}");
    }

    #[test]
    fn should_list_every_stage_of_a_single_file() {
        // given
        let files = vec![result("one", 5, Some("rank"))];

        // when
        let text = Report::from_results(files).describe(5);

        // then
        assert!(text.contains("  init: agrees, 2 of 2 numbers"), "{text}");
        assert!(text.contains("  final: agrees"), "{text}");
    }

    #[test]
    fn should_read_back_what_it_saved() {
        // given
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("results.json");
        let report = Report::from_results(vec![result("a", 1, Some("rank"))]);

        // when
        save(&report, &path).unwrap();

        // then
        assert_eq!(load(&path).unwrap(), report);
    }
}
