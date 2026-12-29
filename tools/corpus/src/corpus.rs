use crate::cli::Selection;
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// A corpus file: `path` names it in reports, `file` is where it is.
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

/// Loads the selected files of a collected corpus (`manifest.json` and `files/`) or of a plain
/// `<family>/<file>` folder.
pub fn load(selection: &Selection) -> Result<Vec<Entry>, String> {
    let entries = match selection.corpus.join("manifest.json") {
        manifest if manifest.is_file() => load_manifest(&selection.corpus, &manifest)?,
        _ => load_folder(&selection.corpus)?,
    };
    let selected: Vec<Entry> = entries
        .into_iter()
        .filter(|entry| is_selected(entry, selection))
        .collect();
    if selected.is_empty() {
        return Err(format!("no corpus file matches {selection:?}"));
    }
    Ok(selected)
}

fn is_selected(entry: &Entry, selection: &Selection) -> bool {
    let in_family = selection.family.as_ref().is_none_or(|family| {
        entry
            .family
            .strip_prefix(family.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
    });
    in_family
        && selection
            .path
            .as_ref()
            .is_none_or(|text| entry.path.contains(text.as_str()))
}

fn load_manifest(corpus: &Path, manifest: &Path) -> Result<Vec<Entry>, String> {
    let text = fs::read_to_string(manifest)
        .map_err(|error| format!("cannot read {}: {error}", manifest.display()))?;
    let entries: Vec<ManifestEntry> = serde_json::from_str(&text)
        .map_err(|error| format!("cannot parse {}: {error}", manifest.display()))?;
    Ok(entries
        .into_iter()
        .map(|entry| Entry {
            file: corpus.join("files").join(&entry.path),
            path: entry.path,
            family: entry.family,
        })
        .collect())
}

fn load_folder(corpus: &Path) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    for family in list(corpus)?.into_iter().filter(|path| path.is_dir()) {
        let name = file_name(&family);
        entries.extend(
            list(&family)?
                .into_iter()
                .filter(|file| is_diagram(file))
                .map(|file| Entry {
                    path: format!("{name}/{}", file_name(&file)),
                    family: name.clone(),
                    file,
                }),
        );
    }
    Ok(entries)
}

fn list(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let read = || -> std::io::Result<Vec<PathBuf>> {
        fs::read_dir(folder)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect()
    };
    let mut paths = read().map_err(|error| format!("cannot list {}: {error}", folder.display()))?;
    paths.sort();
    Ok(paths)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn is_diagram(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "puml" || extension == "dot" || extension == "gv")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixtures(family: Option<&str>) -> Selection {
        Selection {
            corpus: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/corpus"),
            family: family.map(String::from),
            path: None,
        }
    }

    #[test]
    fn should_take_the_family_from_the_folder() {
        // given
        let selection = fixtures(Some("sequence"));

        // when
        let entries = load(&selection).unwrap();

        // then
        assert!(entries.iter().all(|entry| entry.family == "sequence"));
        assert!(entries[0].path.starts_with("sequence/"));
    }

    #[test]
    fn should_cover_sub_families() {
        // given
        let selection = fixtures(Some("dot"));

        // when
        let entries = load(&selection).unwrap();

        // then
        assert!(entries.iter().any(|entry| entry.family == "dot-html"));
        assert!(entries.iter().any(|entry| entry.family == "dot-record"));
    }

    #[test]
    fn should_fail_when_nothing_is_selected() {
        // given
        let selection = fixtures(Some("seq"));

        // when
        let error = load(&selection).unwrap_err();

        // then
        assert!(error.contains("no corpus file"), "{error}");
    }
}
