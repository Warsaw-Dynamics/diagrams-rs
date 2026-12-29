use crate::{
    cli::{CompareJob, CompareOptions},
    compare::{StageResult, compare},
    corpus::{self, Entry},
    dump,
    format::{Dump, Graph},
    layout::{Engine, GraphvizLayout, Layout},
    pool,
    process::{self, Finished},
    report::{FileResult, Outcome},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::Path,
    process::{Command, ExitCode},
};

/// The exit code of a child whose layout was refused, with the reason on stderr.
const REFUSED: u8 = 3;

/// What a child prints for one file, after a line with its size: nodes and edges.
/// The size comes first so that it is known even when the layout then fails, crashes or hangs.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Answer {
    other_engines: Vec<String>,
    stages: Vec<StageResult>,
}

pub fn compare_all(options: &CompareOptions) -> Result<Vec<FileResult>, String> {
    let entries = corpus::load(&options.selection)?;
    pool::map(&entries, options.workers.jobs, |entry| {
        compare_isolated(entry, options)
    })
    .into_iter()
    .collect()
}

fn compare_isolated(entry: &Entry, options: &CompareOptions) -> Result<FileResult, String> {
    let program = std::env::current_exe()
        .map_err(|error| format!("cannot find the path of this program: {error}"))?;
    let mut command = Command::new(program);
    command
        .args(["compare-one", "--dump"])
        .arg(corpus::dump_path(&options.dumps, entry));
    if let Some(actual) = &options.actual {
        command
            .arg("--actual")
            .arg(corpus::dump_path(actual, entry));
    }
    let finished = process::run(&mut command, options.workers.timeout)
        .map_err(|error| format!("cannot run the comparison of {}: {error}", entry.path))?;
    let (size, outcome) = classify(&finished)?;
    Ok(FileResult {
        path: entry.path.clone(),
        family: entry.family.clone(),
        size,
        outcome,
    })
}

fn classify(finished: &Finished) -> Result<(usize, Outcome), String> {
    let stdout = String::from_utf8_lossy(&finished.stdout);
    let (size, answer) = stdout.split_once('\n').unwrap_or_default();
    let size = size.parse().unwrap_or(0);
    let message = String::from_utf8_lossy(&finished.stderr).trim().to_owned();
    let Some(status) = finished.status else {
        return Ok((size, Outcome::TimedOut));
    };
    if status.code() == Some(i32::from(REFUSED)) {
        return Ok((size, Outcome::Failed { message }));
    }
    if !status.success() {
        let message = format!("{status}: {message}");
        return Ok((size, Outcome::Crashed { message }));
    }
    let answer: Answer = serde_json::from_str(answer)
        .map_err(|error| format!("cannot parse the answer of a child: {error}"))?;
    if answer.stages.is_empty() {
        let engines = answer.other_engines;
        return Ok((size, Outcome::OtherEngine { engines }));
    }
    let stages = answer.stages;
    Ok((size, Outcome::Compared { stages }))
}

/// Compares one file in this process, a child of `compare_isolated`.
pub fn compare_one(job: &CompareJob) -> ExitCode {
    let answer = dump::read(&job.dump).and_then(|original| {
        println!("{}", measure(&original));
        let answer = answer(original, job.actual.as_deref(), &GraphvizLayout)?;
        serde_json::to_string(&answer).map_err(|error| format!("cannot encode results: {error}"))
    });
    match answer {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(REFUSED)
        }
    }
}

fn measure(dump: &Dump) -> usize {
    dump.graphs
        .iter()
        .map(|graph| graph.input.nodes.len() + graph.input.edges.len())
        .sum()
}

fn answer(original: Dump, actual: Option<&Path>, engine: &impl Engine) -> Result<Answer, String> {
    let ours = match actual {
        Some(path) => encode_dump(path, &original)?,
        None => lay_out_all(&original, engine)?,
    };
    let (graphs, others): (Vec<Graph>, Vec<Graph>) = original.graphs.into_iter().partition(is_dot);
    let stages = match graphs.as_slice() {
        [] => Vec::new(),
        _ => compare(&graphs, &ours)?,
    };
    Ok(Answer {
        other_engines: others.into_iter().map(|graph| graph.engine).collect(),
        stages,
    })
}

fn is_dot(graph: &Graph) -> bool {
    graph.engine == "dot"
}

fn lay_out_all(original: &Dump, engine: &impl Engine) -> Result<Vec<Value>, String> {
    original
        .graphs
        .iter()
        .filter(|graph| is_dot(graph))
        .map(|graph| engine.lay_out(&graph.input).and_then(|ours| encode(&ours)))
        .collect()
}

fn encode(layout: &Layout) -> Result<Value, String> {
    Ok(json!({
        "components": encode_part(&layout.components)?,
        "final": encode_part(&layout.placement)?,
    }))
}

fn encode_part(part: &impl Serialize) -> Result<Value, String> {
    serde_json::to_value(part).map_err(|error| format!("cannot encode our layout: {error}"))
}

fn encode_dump(path: &Path, original: &Dump) -> Result<Vec<Value>, String> {
    let actual = dump::read(path)?;
    if actual.graphs.len() != original.graphs.len() {
        return Err(format!(
            "{} has {} graphs, not {}",
            path.display(),
            actual.graphs.len(),
            original.graphs.len()
        ));
    }
    actual
        .graphs
        .iter()
        .filter(|graph| is_dot(graph))
        .map(encode_part)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::Input;

    /// Gives back what the original did.
    struct Echo(Dump);

    impl Engine for Echo {
        fn lay_out(&self, graph: &Input) -> Result<Layout, String> {
            let found = self.0.graphs.iter().find(|known| known.input == *graph);
            found
                .map(|graph| Layout {
                    components: graph.components.clone(),
                    placement: Some(graph.placement.clone()),
                })
                .ok_or_else(|| "unknown graph".into())
        }
    }

    fn load() -> Dump {
        dump::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/small.json")).unwrap()
    }

    #[test]
    fn should_compare_what_an_engine_returns() {
        // given
        let engine = Echo(load());

        // when
        let answer = answer(load(), None, &engine).unwrap();

        // then
        assert!(answer.stages.iter().all(StageResult::is_bit_equal));
        assert_eq!((measure(&load()), answer.stages.len()), (6, 6));
    }

    #[test]
    fn should_pass_on_the_reason_of_a_refusal() {
        // given
        let engine = Echo(Dump {
            graphs: Vec::new(),
            ..load()
        });

        // when
        let error = answer(load(), None, &engine).unwrap_err();

        // then
        assert_eq!(error, "unknown graph");
    }

    #[cfg(unix)]
    #[test]
    fn should_know_the_size_of_a_file_that_crashed() {
        // given
        let script = "echo 42; kill -ABRT $$";
        let finished = process::run(
            Command::new("sh").args(["-c", script]),
            std::time::Duration::from_secs(5),
        )
        .unwrap();

        // when
        let (size, outcome) = classify(&finished).unwrap();

        // then
        assert_eq!(size, 42);
        assert!(matches!(outcome, Outcome::Crashed { .. }), "{outcome:?}");
    }
}
