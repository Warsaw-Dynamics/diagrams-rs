use crate::report::{FileResult, Report};
use std::collections::BTreeMap;

/// Lists the files that agree for fewer or more stages than before, the worse ones first, and the totals.
pub fn describe(old: &Report, new: &Report) -> String {
    let before: BTreeMap<&str, &FileResult> = old
        .files
        .iter()
        .map(|file| (file.path.as_str(), file))
        .collect();
    let changed = new.files.iter().filter_map(|file| {
        let earlier = *before.get(file.path.as_str())?;
        (earlier.progress() != file.progress()).then_some((earlier, file))
    });
    let (worse, better): (Vec<_>, Vec<_>) =
        changed.partition(|(old, new)| new.progress() < old.progress());
    let new_only = new
        .files
        .iter()
        .filter(|file| !before.contains_key(file.path.as_str()))
        .count();
    format!(
        "{} files agreed in the finished layout, {} do now; {new_only} files are new\nworse: {}\n{}better: {}\n{}",
        count_passing(old),
        count_passing(new),
        worse.len(),
        describe_changes(&worse),
        better.len(),
        describe_changes(&better)
    )
}

fn count_passing(report: &Report) -> usize {
    report.files.iter().filter(|file| file.passes()).count()
}

fn describe_changes(changes: &[(&FileResult, &FileResult)]) -> String {
    changes
        .iter()
        .map(|(old, new)| format!("  {}: {} -> {}\n", new.path, old.status(), new.status()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::tests::result;

    #[test]
    fn should_separate_regressions_from_progress() {
        // given
        let old = Report::from_results(vec![result("a", 1, None), result("b", 1, Some("rank"))]);
        let new = Report::from_results(vec![
            result("a", 1, Some("position")),
            result("b", 1, Some("splines")),
        ]);

        // when
        let text = describe(&old, &new);

        // then
        assert!(text.contains("worse: 1\n  a: agrees -> position"), "{text}");
        assert!(text.contains("better: 1\n  b: rank -> splines"), "{text}");
    }
}
