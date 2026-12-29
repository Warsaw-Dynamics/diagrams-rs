use crate::{
    cli::DumpOptions,
    corpus::{self, Entry},
    format::{Dump, FORMAT},
    pool,
    process::{self, Finished},
};
use std::{fmt::Write, fs, path::Path, process::Command};

/// What the dump of one file showed.
struct Dumped {
    path: String,
    problem: Option<String>,
    /// Whether the program that writes dumps printed what the reference prints; absent without a reference.
    is_same: Option<bool>,
}

/// Runs the instrumented `dot` on every selected file and returns a summary.
pub fn write_all(options: &DumpOptions) -> Result<String, String> {
    let entries = corpus::load(&options.selection)?;
    let dumped = pool::map(&entries, options.workers.jobs, |entry| {
        write_one(entry, options)
    })
    .into_iter()
    .collect::<Result<Vec<_>, _>>()?;
    Ok(describe(&dumped))
}

fn write_one(entry: &Entry, options: &DumpOptions) -> Result<Dumped, String> {
    let target = corpus::dump_path(&options.out, entry);
    let folder = target.parent().unwrap_or(&options.out);
    fs::create_dir_all(folder)
        .map_err(|error| format!("cannot create {}: {error}", folder.display()))?;
    let run = |program: &Path, dump: Option<&Path>| run_dot(program, entry, dump, options);
    let finished = run(&options.dot, Some(&target))?;
    let is_same = match &options.reference {
        Some(reference) => {
            let original = run(reference, None)?;
            Some(original == finished && original == run(&options.dot, None)?)
        }
        None => None,
    };
    Ok(Dumped {
        path: entry.path.clone(),
        problem: find_problem(&target, &finished),
        is_same,
    })
}

/// Runs in the folder of the file, where the original looks for images.
fn run_dot(
    program: &Path,
    entry: &Entry,
    dump: Option<&Path>,
    options: &DumpOptions,
) -> Result<Finished, String> {
    let folder = entry.file.parent().unwrap_or(Path::new("."));
    let mut command = Command::new(program);
    command
        .env_clear()
        .envs([("PATH", "/usr/bin:/bin"), ("LANG", "C.UTF-8")])
        .envs(dump.map(|path| ("GV_ORACLE_DUMP", path)))
        .args(["-Tsvg", "-Tdot"])
        .args(entry.file.file_name())
        .current_dir(folder);
    process::run(&mut command, options.workers.timeout)
        .map_err(|error| format!("cannot run {}: {error}", program.display()))
}

fn find_problem(dump: &Path, finished: &Finished) -> Option<String> {
    match finished.status {
        None => Some("dot did not end in time".into()),
        Some(status) if !status.success() => Some(format!("dot ended with {status}")),
        Some(_) => read(dump).err(),
    }
}

pub fn read(path: &Path) -> Result<Dump, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read dump {}: {error}", path.display()))?;
    let dump: Dump = serde_json::from_str(&text)
        .map_err(|error| format!("cannot parse dump {}: {error}", path.display()))?;
    if dump.format != FORMAT {
        return Err(format!(
            "dump {} has format {}, not {FORMAT}: write it again",
            path.display(),
            dump.format
        ));
    }
    Ok(dump)
}

fn describe(dumped: &[Dumped]) -> String {
    let problems = dumped.iter().filter_map(|file| {
        let problem = file.problem.as_deref()?;
        Some(format!("  {}: {problem}\n", file.path))
    });
    let checked = dumped.iter().filter(|file| file.is_same.is_some()).count();
    let changed: Vec<&Dumped> = dumped
        .iter()
        .filter(|file| file.is_same == Some(false))
        .collect();
    let good = dumped.iter().filter(|file| file.problem.is_none()).count();
    let mut text = format!("{good} of {} files dumped\n", dumped.len());
    text.extend(problems);
    if checked > 0 {
        let _ = writeln!(
            text,
            "{} of {checked} print the same as the reference, with and without a dump",
            checked - changed.len()
        );
    }
    text.extend(
        changed
            .iter()
            .map(|file| format!("  {} differs\n", file.path)),
    );
    text
}
