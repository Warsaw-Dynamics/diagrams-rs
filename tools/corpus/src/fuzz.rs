//! Renders damaged sources in search of crashes, overruns and scenes with impossible numbers.
use crate::{
    cli::{FuzzJob, FuzzOptions},
    corpus::{self, Entry},
    engine,
    mutate::{Random, mutate},
    pool,
    report::Outcome,
    worker::{run_myself, write_file},
};
use diagram_scene::scene::Scene;
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

/// The stack of the threads that draw.
const STACK: usize = 16 * 1024 * 1024;
const RENDER_TIMEOUT: Duration = Duration::from_secs(2);
/// How long after its timeout a render may take to notice.
const GRACE: Duration = Duration::from_secs(1);

/// Renders mutants of every selected file, each file in its own process, and keeps the mutants that failed.
pub fn run(options: &FuzzOptions) -> Result<ExitCode, String> {
    let entries = corpus::load(&options.selection)?;
    let findings = pool::map(&entries, options.workers.jobs, |entry| {
        fuzz_isolated(entry, options)
    });
    let findings = findings.into_iter().collect::<Result<Vec<_>, _>>()?;
    let failures: Vec<String> = findings.into_iter().flatten().collect();
    failures.iter().for_each(|failure| println!("{failure}"));
    println!(
        "{} of {} files have mutants that failed",
        failures.len(),
        entries.len()
    );
    Ok(ExitCode::from(u8::from(!failures.is_empty())))
}

fn fuzz_isolated(entry: &Entry, options: &FuzzOptions) -> Result<Option<String>, String> {
    let name = entry.path.replace(['/', '\\'], "_");
    let mutant = options.out.join(&name);
    let (seed, count) = (options.seed.to_string(), options.count.to_string());
    let arguments = [
        "fuzz-one".as_ref(),
        "--source".as_ref(),
        entry.file.as_os_str(),
        "--mutant".as_ref(),
        mutant.as_os_str(),
        "--seed".as_ref(),
        seed.as_ref(),
        "--count".as_ref(),
        count.as_ref(),
    ];
    let outcome = run_myself(&arguments, options.workers.timeout)
        .map_err(|error| format!("cannot fuzz {}: {error}", entry.file.display()))?;
    Ok(match outcome {
        Outcome::Rendered => None,
        Outcome::TimedOut => Some(format!(
            "{name}: not done after {:?}",
            options.workers.timeout
        )),
        Outcome::Rejected { message } | Outcome::Crashed { message } => {
            Some(format!("{name}: {message}"))
        }
    })
}

/// The work of one process: stops at the first mutant that fails and leaves it in `job.mutant`.
pub fn fuzz_one(job: &FuzzJob) -> Result<ExitCode, String> {
    let bytes = fs::read(&job.source)
        .map_err(|error| format!("cannot read {}: {error}", job.source.display()))?;
    let source = String::from_utf8_lossy(&bytes);
    let mut random = Random::new(job.seed ^ hash(&job.source));
    for _ in 0..job.count {
        let mutant = mutate(&source, &source, &mut random);
        // written before, as an exhausted stack ends the process
        write_file(&job.mutant, mutant.as_bytes())?;
        check(&mutant, &job.source)?;
    }
    fs::remove_file(&job.mutant)
        .map_err(|error| format!("cannot remove {}: {error}", job.mutant.display()))?;
    Ok(ExitCode::SUCCESS)
}

fn hash(path: &Path) -> u64 {
    let mut hasher = DefaultHasher::new();
    path.file_name().hash(&mut hasher);
    hasher.finish()
}

/// Renders a source on the stack the application gives; says what a host would suffer from.
fn check(source: &str, path: &Path) -> Result<(), String> {
    let started = Instant::now();
    let outcome = thread::scope(|scope| {
        let render = || engine::render_scene(source, path, RENDER_TIMEOUT);
        let render = thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, render);
        render
            .map_err(|error| format!("cannot start a thread: {error}"))?
            .join()
            .map_err(|_| "panicked".to_owned())
    })?;
    if started.elapsed() > RENDER_TIMEOUT + GRACE {
        return Err(format!(
            "took {:?} with a timeout of {RENDER_TIMEOUT:?}",
            started.elapsed()
        ));
    }
    match outcome {
        Ok(scene) => check_numbers(&scene),
        Err(_) => Ok(()),
    }
}

fn check_numbers(scene: &Scene) -> Result<(), String> {
    // every number is in there, whatever shapes there are; the odd pieces lie outside of quotes
    let text = format!("{scene:?}").replace("\\\"", "");
    let numbers = [": NaN", ": inf", ": -inf"];
    let found = text
        .split('"')
        .step_by(2)
        .find_map(|piece| numbers.into_iter().find(|number| piece.contains(number)));
    found.map_or(Ok(()), |number| {
        Err(format!("the scene has a number{number}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Selection;

    #[test]
    fn should_survive_damaged_fixtures() {
        // given
        let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/corpus");
        let entries = corpus::load(&Selection {
            corpus,
            family: None,
            path: None,
        })
        .unwrap();
        let folder = tempfile::tempdir().unwrap();
        // when
        let failures = pool::map(&entries, 8, |entry| {
            let mutant = folder.path().join(entry.path.replace('/', "_"));
            let job = FuzzJob {
                source: entry.file.clone(),
                mutant: mutant.clone(),
                seed: 1,
                count: 20,
            };
            let failure = fuzz_one(&job).err()?;
            Some(format!(
                "{}: {failure}\n{}",
                entry.path,
                fs::read_to_string(mutant).unwrap_or_default()
            ))
        });
        // then
        let failures: Vec<String> = failures.into_iter().flatten().collect();
        assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    }
}
