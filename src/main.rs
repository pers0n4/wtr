//! `wtr` — Worktree Runner.
//!
//! Prepares a git worktree and runs an arbitrary command inside it. See
//! `SPEC.md` for the behavior contract. This is the Phase 0 scaffold; the real
//! CLI lands in Phase 1 (tracer-bullet launch).

mod cli;
mod config;
mod error;
mod git;
mod identifier;
mod prepare;
mod run;
mod worktree;

use clap::Parser;

/// Prepare a git worktree and run a command inside it.
#[derive(Parser)]
#[command(name = "wtr", version, about)]
struct Cli;

fn main() {
    Cli::parse();
}
