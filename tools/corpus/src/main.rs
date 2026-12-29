//! Measures the diagram crates against a corpus of real files; see the README beside this crate.
mod cli;
mod coordinates;
mod corpus;
mod diff;
mod dotfile;
mod engine;
mod fuzz;
mod look;
mod marks;
mod mutate;
mod original;
mod picture;
mod places;
mod pool;
mod raster;
mod report;
mod scene;
mod sheet;
mod stdlib;
mod svek;
mod worker;

use cli::{Command, RunOptions};
use std::process::ExitCode;

fn main() -> ExitCode {
    match cli::parse(std::env::args().skip(1)).and_then(execute) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("diagram-corpus: {message}");
            ExitCode::from(2)
        }
    }
}

fn execute(command: Command) -> Result<ExitCode, String> {
    match command {
        Command::Help => println!("{}", cli::HELP),
        Command::RenderOne(job) => return Ok(worker::render_one(&job)),
        Command::Fuzz(options) => return fuzz::run(&options),
        Command::FuzzOne(job) => return fuzz::fuzz_one(&job),
        Command::Run(options) => run(&options)?,
        Command::Diff { old, new } => {
            print!(
                "{}",
                diff::describe(&report::load(&old)?, &report::load(&new)?)
            );
        }
        Command::Scene(options, refs) => scene::run(&options, &refs)?,
        Command::Svek(options) => svek::run(&options)?,
        Command::Coordinates(options) => coordinates::run(&options)?,
        Command::Places(options) => places::run(&options)?,
        Command::Sheet(options) => sheet::write_pages(&options)?,
    }
    Ok(ExitCode::SUCCESS)
}

fn run(options: &RunOptions) -> Result<(), String> {
    let entries = corpus::load(&options.selection)?;
    let report = report::Report::from_results(worker::render_all(&entries, options)?);
    print!("{}", report.describe(options.top));
    if let Some(path) = &options.json {
        report::save(&report, path)?;
    }
    if let Some(path) = &options.baseline {
        print!("{}", diff::describe(&report::load(path)?, &report));
    }
    Ok(())
}
