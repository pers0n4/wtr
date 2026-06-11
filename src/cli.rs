//! CLI parsing: clap derive structs and literal argv-after-`--` capture.

use clap::Parser;
use std::ffi::OsString;

/// Prepare a git worktree and run a command inside it.
#[derive(Parser, Debug)]
#[command(name = "wtr", version, about)]
pub struct Cli {
    /// Command and arguments to run inside the worktree (everything after `--`).
    ///
    /// Captured literally — flags here belong to the child, not to `wtr`.
    #[arg(last = true, required = true, value_name = "COMMAND")]
    pub command: Vec<OsString>,
}
