use crate::report::{FileResult, Outcome, Report, normalise};
use std::collections::BTreeMap;

/// Lists the files whose status changed between two results, regressions first, and the totals.
pub fn describe(old: &Report, new: &Report) -> String {
    let before: BTreeMap<&str, &FileResult> = old
        .files
        .iter()
        .map(|file| (file.path.as_str(), file))
        .collect();
    let (lost, gained): (Vec<_>, Vec<_>) = new
        .files
        .iter()
        .filter_map(|file| {
            before
                .get(file.path.as_str())
                .map(|earlier| (*earlier, file))
        })
        .filter(|(earlier, file)| earlier.outcome.status() != file.outcome.status())
        .partition(|(earlier, _)| earlier.outcome == Outcome::Rendered);
    let new_only = new
        .files
        .iter()
        .filter(|file| !before.contains_key(file.path.as_str()))
        .count();
    format!(
        "{} files were rendered, {} are now; {new_only} files are new\nno longer rendered: {}\n{}other changes: {}\n{}",
        count_rendered(old),
        count_rendered(new),
        lost.len(),
        describe_changes(&lost),
        gained.len(),
        describe_changes(&gained)
    )
}

fn count_rendered(report: &Report) -> usize {
    report
        .files
        .iter()
        .filter(|file| file.outcome == Outcome::Rendered)
        .count()
}

fn describe_changes(changes: &[(&FileResult, &FileResult)]) -> String {
    changes
        .iter()
        .map(|(old, new)| {
            let reason = normalise(new.outcome.message());
            format!(
                "  {}: {} -> {} {reason}\n",
                new.path,
                old.outcome.status(),
                new.outcome.status()
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(outcomes: [(&str, Outcome); 2]) -> Report {
        let results = outcomes.into_iter().map(|(path, outcome)| FileResult {
            path: path.into(),
            family: "class".into(),
            outcome,
            millis: 0,
            offending: None,
        });
        Report::from_results(results.collect())
    }

    #[test]
    fn should_separate_regressions_from_progress() {
        // given
        let old = report([("a", Outcome::Rendered), ("b", Outcome::TimedOut)]);
        let new = report([("a", Outcome::TimedOut), ("b", Outcome::Rendered)]);

        // when
        let text = describe(&old, &new);

        // then
        assert!(
            text.contains("no longer rendered: 1\n  a: rendered -> timed out"),
            "{text}"
        );
        assert!(
            text.contains("other changes: 1\n  b: timed out -> rendered"),
            "{text}"
        );
    }
}
