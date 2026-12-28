//! yester: a work log for developers.
//!
//! `cli` describes the commands, `commands` runs them, and `journal` owns the
//! note format and files. See docs/ARCHITECTURE.md for the full map.

mod cli;
mod commands;
mod config;
mod dates;
mod editor;
mod git;
mod github;
mod journal;
mod project;
mod prompt;
mod spinner;

use clap::Parser;
use std::io::ErrorKind;
use std::process::ExitCode;

fn main() -> ExitCode {
    match commands::run(cli::Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        // `yester list | head` closes our output early. That is not a failure.
        Err(err) if is_broken_pipe(&err) => ExitCode::SUCCESS,
        Err(err) => {
            anstream::eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn is_broken_pipe(err: &anyhow::Error) -> bool {
    err.downcast_ref::<std::io::Error>()
        .is_some_and(|err| err.kind() == ErrorKind::BrokenPipe)
}
