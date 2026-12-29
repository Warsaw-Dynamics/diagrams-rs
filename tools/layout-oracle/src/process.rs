//! Child processes with a timeout, so that a crash or a hang costs one file only.
use std::{
    io::Read,
    process::{Child, Command, ExitStatus, Stdio},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// What a child wrote and how it ended; no status means that it was stopped at the timeout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    pub status: Option<ExitStatus>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

pub fn run(command: &mut Command, timeout: Duration) -> std::io::Result<Finished> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let readers = (
        child.stdout.take().map(read_all),
        child.stderr.take().map(read_all),
    );
    let status = wait(&mut child, timeout)?;
    Ok(Finished {
        status,
        stdout: collect(readers.0),
        stderr: collect(readers.1),
    })
}

fn read_all(mut pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        // a pipe that breaks still leaves the bytes read before
        let _ = pipe.read_to_end(&mut bytes);
        bytes
    })
}

fn collect(reader: Option<JoinHandle<Vec<u8>>>) -> Vec<u8> {
    reader
        .and_then(|reader| reader.join().ok())
        .unwrap_or_default()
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn run_shell(script: &str) -> Finished {
        run(
            Command::new("sh").args(["-c", script]),
            Duration::from_millis(500),
        )
        .unwrap()
    }

    #[test]
    fn should_keep_both_outputs_apart() {
        // given
        let script = "echo out; echo err >&2; exit 3";

        // when
        let finished = run_shell(script);

        // then
        assert_eq!(finished.stdout, b"out\n");
        assert_eq!(finished.stderr, b"err\n");
        assert_eq!(finished.status.unwrap().code(), Some(3));
    }

    #[test]
    fn should_stop_a_child_at_the_timeout() {
        // given
        let script = "exec sleep 30";

        // when
        let finished = run_shell(script);

        // then
        assert_eq!(finished.status, None);
    }
}
