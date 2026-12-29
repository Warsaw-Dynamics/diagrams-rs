use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Which files of a collected corpus to use; `family` covers its sub-families.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub corpus: PathBuf,
    pub family: Option<String>,
    pub path: Option<String>,
}

/// A DOT file: `path` names it in reports and dumps, `file` is where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub family: String,
    pub file: PathBuf,
}

#[derive(Deserialize)]
struct ManifestEntry {
    path: String,
    family: String,
}

/// Loads the selected DOT files of a corpus with a `manifest.json` and a `files` folder.
pub fn load(selection: &Selection) -> Result<Vec<Entry>, String> {
    let manifest = selection.corpus.join("manifest.json");
    let text = fs::read_to_string(&manifest)
        .map_err(|error| format!("cannot read {}: {error}", manifest.display()))?;
    let entries: Vec<ManifestEntry> = serde_json::from_str(&text)
        .map_err(|error| format!("cannot parse {}: {error}", manifest.display()))?;
    let selected: Vec<Entry> = entries
        .into_iter()
        .filter(|entry| is_selected(entry, selection))
        .map(|entry| Entry {
            file: selection.corpus.join("files").join(&entry.path),
            path: entry.path,
            family: entry.family,
        })
        .collect();
    if selected.is_empty() {
        return Err(format!("no DOT file matches {selection:?}"));
    }
    Ok(selected)
}

/// Where the dump of a file is below a dump folder.
pub fn dump_path(dumps: &Path, entry: &Entry) -> PathBuf {
    dumps.join(format!("{}.json", entry.path))
}

fn is_selected(entry: &ManifestEntry, selection: &Selection) -> bool {
    let in_family = selection.family.as_ref().is_none_or(|family| {
        entry
            .family
            .strip_prefix(family.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
    });
    let in_path = selection
        .path
        .as_ref()
        .is_none_or(|text| entry.path.contains(text.as_str()));
    in_family && in_path && (entry.path.ends_with(".dot") || entry.path.ends_with(".gv"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_select_dot_files_of_a_family() {
        // given
        let folder = tempfile::tempdir().unwrap();
        let manifest = r#"[{"path": "x/a.dot", "family": "dot-html"}, {"path": "x/b.puml", "family": "dot"},
            {"path": "x/c.gv", "family": "dots"}]"#;
        fs::write(folder.path().join("manifest.json"), manifest).unwrap();
        let selection = Selection {
            corpus: folder.path().into(),
            family: Some("dot".into()),
            path: None,
        };

        // when
        let entries = load(&selection).unwrap();

        // then
        let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(paths, ["x/a.dot"]);
    }
}
