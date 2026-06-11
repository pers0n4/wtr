//! `wtr` — Worktree Runner.
//!
//! Prepares a git worktree and runs an arbitrary command inside it. See
//! `SPEC.md` for the behavior contract.

mod cli;
mod config;
mod error;
mod git;
mod identifier;
mod prepare;
mod run;
mod worktree;

use clap::Parser;

use crate::cli::Cli;

fn main() {
    let cli = Cli::parse();
    match run::launch(&cli) {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("wtr: {e:#}");
            std::process::exit(error::WTR_ERROR);
        }
    }
}
