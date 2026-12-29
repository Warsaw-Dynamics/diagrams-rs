use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt::Write, fs, path::Path, sync::LazyLock};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    Rendered,
    Rejected { message: String },
    Crashed { message: String },
    TimedOut,
}

impl Outcome {
    pub fn status(&self) -> &'static str {
        match self {
            Self::Rendered => "rendered",
            Self::Rejected { .. } => "rejected",
            Self::Crashed { .. } => "crashed",
            Self::TimedOut => "timed out",
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Rejected { message } | Self::Crashed { message } => message,
            Self::Rendered | Self::TimedOut => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileResult {
    pub path: String,
    pub family: String,
    #[serde(flatten)]
    pub outcome: Outcome,
    pub millis: u64,
    /// The source line a rejection points at.
    #[serde(default)]
    pub offending: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub files: Vec<FileResult>,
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
    crate::worker::write_file(path, text.as_bytes())
}

impl Report {
    pub fn from_results(mut files: Vec<FileResult>) -> Self {
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Self { files }
    }

    /// The counts per family, then the `top` most frequent reasons, crashes and timeouts first.
    pub fn describe(&self, top: usize) -> String {
        format!(
            "{}\n{}\n{}",
            self.describe_families(),
            self.describe_reasons(top),
            self.describe_offending_words(top)
        )
    }

    fn describe_offending_words(&self, top: usize) -> String {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        let lines = self
            .files
            .iter()
            .filter_map(|file| file.offending.as_deref());
        for word in lines.filter_map(|line| line.split_whitespace().next()) {
            *counts.entry(word).or_default() += 1;
        }
        let mut ranked: Vec<_> = counts.into_iter().collect();
        ranked.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let shown = ranked.iter().take(top);
        shown.fold(
            "first word of the rejected line\n".into(),
            |text, (word, count)| text + &format!("{count:>5}  {word}\n"),
        )
    }

    fn describe_families(&self) -> String {
        let mut families: BTreeMap<&str, Vec<&Outcome>> = BTreeMap::new();
        for file in &self.files {
            families
                .entry(&file.family)
                .or_default()
                .push(&file.outcome);
        }
        let total = self.files.iter().map(|file| &file.outcome).collect();
        let header = format!(
            "{:<16}{:>7}{:>10}{:>10}{:>9}{:>11}\n",
            "family", "files", "rendered", "rejected", "crashed", "timed out"
        );
        families
            .into_iter()
            .chain([("total", total)])
            .fold(header, |text, (family, outcomes)| {
                text + &describe_family(family, &outcomes)
            })
    }

    fn describe_reasons(&self, top: usize) -> String {
        let mut reasons: BTreeMap<(&str, String), Vec<&FileResult>> = BTreeMap::new();
        for file in self
            .files
            .iter()
            .filter(|file| file.outcome != Outcome::Rendered)
        {
            let reason = normalise(file.outcome.message());
            reasons
                .entry((file.outcome.status(), reason))
                .or_default()
                .push(file);
        }
        let mut ranked: Vec<_> = reasons.into_iter().collect();
        ranked.sort_by_key(|((status, _), files)| {
            (*status == "rejected", std::cmp::Reverse(files.len()))
        });
        let shown = ranked.iter().take(top);
        shown.fold(
            format!("{} distinct reasons\n", ranked.len()),
            |mut text, ((status, reason), files)| {
                let _ = writeln!(text, "{:>5}  {status}: {reason}", files.len());
                for file in files.iter().take(3) {
                    let _ = writeln!(text, "         {}", describe_example(file));
                }
                text
            },
        )
    }
}

fn describe_family(family: &str, outcomes: &[&Outcome]) -> String {
    let count = |status: &str| {
        outcomes
            .iter()
            .filter(|outcome| outcome.status() == status)
            .count()
    };
    format!(
        "{family:<16}{:>7}{:>10}{:>10}{:>9}{:>11}\n",
        outcomes.len(),
        count("rendered"),
        count("rejected"),
        count("crashed"),
        count("timed out")
    )
}

fn describe_example(file: &FileResult) -> String {
    let line = file.offending.as_deref().unwrap_or_default();
    let excerpt: String = line.chars().take(90).collect();
    format!("{} ({}) {excerpt}", file.path, file.family)
}

/// The part of an error that names the problem: places, quoted text and numbers vary by file and are blanked.
pub fn normalise(message: &str) -> String {
    static PLACE: LazyLock<Regex> = LazyLock::new(|| {
        compile(
            r"(label-local )?( ?at )?\bline \d+(, column \d+)?| \([a-z-]+ bytes [\d.]+\)|; direct candidate.*",
        )
    });
    static QUOTED: LazyLock<Regex> =
        LazyLock::new(|| compile(r#""(!\w+)?(?:[^"\\]|\\.)*"|`[^`]*`"#));
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| compile(r"\b\d+(\.\d+)?\b"));
    let first = message.lines().next().unwrap_or_default();
    let placeless = PLACE.replace_all(first, "");
    let blanked = QUOTED.replace_all(&placeless, "\"${1}…\"");
    NUMBER
        .replace_all(&blanked, "N")
        .trim()
        .chars()
        .take(200)
        .collect()
}

/// The source line that an error's last "line N" names.
pub fn find_offending_line(message: &str, source: &str) -> Option<String> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| compile(r"\bline (\d+)"));
    let number: usize = LINE.captures_iter(message).last()?[1].parse().ok()?;
    let line = source.lines().nth(number.checked_sub(1)?)?;
    Some(line.trim().chars().take(200).collect())
}

fn compile(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(path: &str, outcome: Outcome) -> FileResult {
        FileResult {
            path: path.into(),
            family: "class".into(),
            outcome,
            millis: 1,
            offending: None,
        }
    }

    fn rejected(message: &str) -> Outcome {
        Outcome::Rejected {
            message: message.into(),
        }
    }

    #[test]
    fn should_blank_what_varies_between_files() {
        // given
        let message = "line 12: unknown word \"foo \\\" bar\" after `x`\nsecond line";

        // when
        let reason = normalise(message);

        // then
        assert_eq!(reason, ": unknown word \"…\" after \"…\"");
    }

    #[test]
    fn should_keep_the_name_of_a_quoted_directive() {
        // given
        let message = "unsupported: PlantUML at line 2, column 1: \"!include a/b.iuml\"";

        // when
        let reason = normalise(message);

        // then
        assert_eq!(reason, "unsupported: PlantUML: \"!include…\"");
    }

    #[test]
    fn should_find_the_line_an_error_names() {
        // given
        let message = "at line 9: bad (expanded bytes 1..2); direct candidate at line 2, column 1";

        // when
        let line = find_offending_line(message, "@startuml\n  foo bar\n@enduml");

        // then
        assert_eq!(line.as_deref(), Some("foo bar"));
    }

    #[test]
    fn should_count_equal_reasons_together() {
        // given
        let report = Report::from_results(vec![
            result("b", rejected("line 1: bad \"x\"")),
            result("a", rejected("line 9: bad \"y\"")),
            result("c", Outcome::Rendered),
        ]);

        // when
        let text = report.describe(5);

        // then
        assert!(text.contains("    2  rejected: : bad"), "{text}");
        assert!(
            text.contains("class                 3         1         2"),
            "{text}"
        );
    }

    #[test]
    fn should_read_back_what_it_saved() {
        // given
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new/results.json");
        let report = Report::from_results(vec![
            result("a", rejected("no")),
            result("b", Outcome::TimedOut),
        ]);

        // when
        save(&report, &path).unwrap();

        // then
        assert_eq!(load(&path).unwrap(), report);
    }
}
