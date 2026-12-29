//! Compares graphviz-layout with the original dot stage by stage; see the README beside this crate.
mod cli;
mod compare;
mod corpus;
mod diff;
mod dump;
mod format;
mod layout;
mod pool;
mod process;
mod report;
mod worker;

use cli::{Command, CompareOptions};
use std::process::ExitCode;

fn main() -> ExitCode {
    match cli::parse(std::env::args().skip(1)).and_then(execute) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("layout-oracle: {message}");
            ExitCode::from(2)
        }
    }
}

fn execute(command: Command) -> Result<ExitCode, String> {
    match command {
        Command::Help => println!("{}", cli::HELP),
        Command::Dump(options) => print!("{}", dump::write_all(&options)?),
        Command::CompareOne(job) => return Ok(worker::compare_one(&job)),
        Command::Compare(options) => compare(&options)?,
        Command::Diff { old, new } => {
            let (old, new) = (report::load(&old)?, report::load(&new)?);
            print!("{}", diff::describe(&old, &new));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn compare(options: &CompareOptions) -> Result<(), String> {
    let report = report::Report::from_results(worker::compare_all(options)?);
    print!("{}", report.describe(options.top));
    if let Some(path) = &options.json {
        report::save(&report, path)?;
    }
    if let Some(path) = &options.baseline {
        print!("{}", diff::describe(&report::load(path)?, &report));
    }
    Ok(())
}
