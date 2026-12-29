use crate::{
    cli::{RenderJob, RunOptions, Workers},
    corpus::Entry,
    engine, pool, raster,
    report::{FileResult, Outcome, find_offending_line},
};
use std::{
    ffi::OsStr,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, ExitCode, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

const REJECTED: u8 = 3;
const MAX_MESSAGE_BYTES: u64 = 64 * 1024;

/// Renders one file in this process, a child of `render_isolated`: a rejection is told by the exit code.
pub fn render_one(job: &RenderJob) -> ExitCode {
    match render_files(job) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(REJECTED)
        }
    }
}

fn render_files(job: &RenderJob) -> Result<(), String> {
    let bytes = fs::read(&job.source)
        .map_err(|error| format!("cannot read {}: {error}", job.source.display()))?;
    let source = decode(&job.source, bytes)?;
    let engine::Drawing { svg, diagnostics } = engine::render_svg(&source, job)?;
    for diagnostic in diagnostics {
        eprintln!("{diagnostic}");
    }
    if let Some(path) = &job.svg {
        write_file(path, svg.as_bytes())?;
    }
    if let Some(path) = &job.png {
        write_file(path, &raster::encode(&raster::rasterise(&svg)?)?)?;
    }
    Ok(())
}

/// DOT files may be in Latin-1, as the original has it.
fn decode(path: &Path, bytes: Vec<u8>) -> Result<String, String> {
    if engine::is_dot(path) {
        return Ok(diagram_dot::decode(&bytes).into_owned());
    }
    String::from_utf8(bytes).map_err(|error| format!("source is not UTF-8: {error}"))
}

/// Writes a file, creating its folders.
pub fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(path, bytes))
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

pub fn render_all(entries: &[Entry], options: &RunOptions) -> Result<Vec<FileResult>, String> {
    pool::map(entries, options.workers.jobs, |entry| {
        let job = RenderJob {
            source: entry.file.clone(),
            root: None,
            stdlib: None,
            svg: output_path(options.svg.as_deref(), entry, "svg"),
            png: output_path(options.png.as_deref(), entry, "png"),
        };
        let started = Instant::now();
        let outcome = render_isolated(&job, &options.workers)?;
        Ok(FileResult {
            path: entry.path.clone(),
            family: entry.family.clone(),
            millis: started.elapsed().as_millis() as u64,
            offending: fs::read_to_string(&entry.file)
                .ok()
                .and_then(|source| find_offending_line(outcome.message(), &source)),
            outcome,
        })
    })
    .into_iter()
    .collect()
}

fn output_path(folder: Option<&Path>, entry: &Entry, extension: &str) -> Option<PathBuf> {
    folder.map(|folder| folder.join(format!("{}.{extension}", entry.path)))
}

/// Renders in a child process, so a crash, an abort or a hang costs one file only.
pub fn render_isolated(job: &RenderJob, workers: &Workers) -> Result<Outcome, String> {
    let outputs = [
        ("--root", &job.root),
        ("--stdlib", &job.stdlib),
        ("--svg", &job.svg),
        ("--png", &job.png),
    ];
    let outputs = outputs
        .iter()
        .filter_map(|(name, path)| Some([name.as_ref(), path.as_ref()?.as_os_str()]));
    let source = [
        "render-one".as_ref(),
        "--source".as_ref(),
        job.source.as_os_str(),
    ];
    let arguments: Vec<&OsStr> = source.into_iter().chain(outputs.flatten()).collect();
    run_myself(&arguments, workers.timeout)
        .map_err(|error| format!("cannot run a render of {}: {error}", job.source.display()))
}

/// Runs this program again and tells how it ended.
pub fn run_myself(arguments: &[&OsStr], timeout: Duration) -> std::io::Result<Outcome> {
    run_child(
        Command::new(std::env::current_exe()?).args(arguments),
        timeout,
    )
}

fn run_child(command: &mut Command, timeout: Duration) -> std::io::Result<Outcome> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let reader = child
        .stderr
        .take()
        .map(|pipe| thread::spawn(|| read_message(pipe)));
    let status = wait(&mut child, timeout)?;
    let message = reader
        .and_then(|reader| reader.join().ok())
        .unwrap_or_default();
    Ok(status.map_or(Outcome::TimedOut, |status| classify(status, &message)))
}

fn read_message(pipe: impl Read) -> String {
    let mut bytes = Vec::new();
    // a pipe that breaks still leaves the bytes read before
    let _ = pipe.take(MAX_MESSAGE_BYTES).read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).trim().to_owned()
}

fn wait(child: &mut Child, timeout: Duration) -> std::io::Result<Option<ExitStatus>> {
    let started = Instant::now();
    while started.elapsed() < timeout {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        thread::sleep(Duration::from_millis(3));
    }
    child.kill()?;
    child.wait()?;
    Ok(None)
}

fn classify(status: ExitStatus, message: &str) -> Outcome {
    if status.success() {
        return Outcome::Rendered;
    }
    if status.code() == Some(i32::from(REJECTED)) {
        return Outcome::Rejected {
            message: message.to_owned(),
        };
    }
    Outcome::Crashed {
        message: format!("{status}: {message}"),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn run_shell(script: &str) -> Outcome {
        run_child(
            Command::new("sh").args(["-c", script]),
            Duration::from_millis(500),
        )
        .unwrap()
    }

    #[test]
    fn should_report_the_message_of_a_rejection() {
        // given
        let script = "echo no such arrow >&2; exit 3";

        // when
        let outcome = run_shell(script);

        // then
        let message = "no such arrow".into();
        assert_eq!(outcome, Outcome::Rejected { message });
    }

    #[test]
    fn should_tell_a_crash_from_a_rejection() {
        // given
        let script = "kill -KILL $$";

        // when
        let outcome = run_shell(script);

        // then
        assert!(matches!(outcome, Outcome::Crashed { .. }), "{outcome:?}");
    }

    #[test]
    fn should_stop_a_child_at_the_timeout() {
        // given
        let script = "exec sleep 30";

        // when
        let outcome = run_shell(script);

        // then
        assert_eq!(outcome, Outcome::TimedOut);
    }
}
