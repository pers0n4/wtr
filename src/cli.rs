//! CLI parsing: clap derive structs and literal argv-after-`--` capture.

use clap::Parser;
use std::ffi::OsString;
use std::path::PathBuf;

/// Prepare a git worktree and run a command inside it.
#[derive(Parser, Debug)]
#[command(name = "wtr", version, about)]
pub struct Cli {
    /// Logical name for the worktree; validated and used as the identifier.
    #[arg(short = 'n', long)]
    pub name: Option<String>,

    /// Logical name shorthand; equivalent to `--name <NAME>`.
    #[arg(value_name = "NAME", conflicts_with = "name")]
    pub positional_name: Option<String>,

    /// Parent directory for the generated worktree path.
    #[arg(long, default_value = ".worktrees")]
    pub root: PathBuf,

    /// Exact worktree path, overriding the derived path.
    #[arg(long)]
    pub path: Option<PathBuf>,

    /// Branch to create, overriding the derived `worktree/<name>`.
    #[arg(long)]
    pub branch: Option<String>,

    /// Base ref for a newly created branch (defaults to current HEAD).
    #[arg(long)]
    pub base: Option<String>,

    /// Force a detached worktree even when a name is present.
    #[arg(long)]
    pub detached: bool,

    /// Reuse a matching worktree even if it has uncommitted changes.
    #[arg(long)]
    pub allow_dirty: bool,

    /// Extra path/glob to copy into the new worktree (repeatable; adds to config).
    #[arg(long)]
    pub copy: Vec<String>,

    /// Skip all configured and flag copies.
    #[arg(long)]
    pub no_copy: bool,

    /// Override the post-create setup command.
    #[arg(long)]
    pub setup: Option<String>,

    /// Skip the post-create setup command.
    #[arg(long)]
    pub no_setup: bool,

    /// Command and arguments to run inside the worktree (everything after `--`).
    ///
    /// Captured literally — flags here belong to the child, not to `wtr`.
    #[arg(last = true, required = true, value_name = "COMMAND")]
    pub command: Vec<OsString>,
}
