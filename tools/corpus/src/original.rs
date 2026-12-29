use crate::{corpus::Entry, engine, raster};
use resvg::tiny_skia::Pixmap;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// The original tool's picture of a file, rendered once and kept in `<refs>/originals`.
pub fn load(entry: &Entry, include_root: &Path, refs: &Path) -> Result<Pixmap, String> {
    if engine::is_dot(&entry.file) {
        return load_dot(entry, refs);
    }
    let stem = cache_stem(entry, refs)?;
    let png = stem.with_extension("png");
    if !stem.with_extension("svg").is_file() {
        run_plantuml(entry, include_root, refs, &stem)?;
    }
    Pixmap::load_png(&png).map_err(|error| format!("cannot decode {}: {error}", png.display()))
}

/// Our `dot` has no bitmap output, so its SVG is painted here.
fn load_dot(entry: &Entry, refs: &Path) -> Result<Pixmap, String> {
    let svg = cache_stem(entry, refs)?.with_extension("svg");
    if !svg.is_file() {
        let mut command = Command::new("timeout");
        command.args(["-k", "5", "60"]).arg(refs.join("bin/dot"));
        run(
            command.arg("-Tsvg").arg("-o").arg(&svg).arg(&entry.file),
            entry,
        )?;
    }
    let text = fs::read_to_string(&svg)
        .map_err(|error| format!("cannot read {}: {error}", svg.display()))?;
    raster::rasterise(&text)
}

fn run_plantuml(
    entry: &Entry,
    include_root: &Path,
    refs: &Path,
    stem: &Path,
) -> Result<(), String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("plantuml-original.sh");
    run(
        Command::new(script)
            .arg(refs)
            .arg(include_root)
            .arg(&entry.file)
            .arg(stem),
        entry,
    )
}

fn run(command: &mut Command, entry: &Entry) -> Result<(), String> {
    let output = command
        .output()
        .map_err(|error| format!("cannot start the original tool: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "the original tool rejected {}: {}: {}",
        entry.path,
        output.status,
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

/// `collect.py` fills the same cache, keyed by the hash of the file's bytes.
fn cache_stem(entry: &Entry, refs: &Path) -> Result<PathBuf, String> {
    let bytes = fs::read(&entry.file)
        .map_err(|error| format!("cannot read {}: {error}", entry.file.display()))?;
    let folder = refs.join("originals");
    fs::create_dir_all(&folder)
        .map_err(|error| format!("cannot create {}: {error}", folder.display()))?;
    Ok(folder.join(format!("{:x}", Sha256::digest(bytes))))
}
