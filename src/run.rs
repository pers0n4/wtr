//! Lifecycle orchestration: create -> copy -> setup -> exec child, then return
//! the child's exit code. Copy/setup land in Phase 4.

use anyhow::{Context, Result};
use std::ffi::OsString;
use std::process::Command;

use crate::{git, identifier, worktree};

/// Prepare a detached worktree and run `command` inside it. Returns the child's
/// exit code for the caller to propagate.
pub fn launch(command: &[OsString]) -> Result<i32> {
    let (program, args) = command.split_first().context("no command given to run")?;

    let cwd = std::env::current_dir().context("cannot determine current directory")?;
    let id = identifier::generate();
    let path = worktree::default_path(&cwd, &id);

    git::worktree_add_detached(&cwd, &path)?;

    let status = Command::new(program)
        .args(args)
        .current_dir(&path)
        .status()
        .with_context(|| format!("failed to launch {}", program.to_string_lossy()))?;

    Ok(status.code().unwrap_or(1))
}
