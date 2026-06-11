//! Lifecycle orchestration: create -> copy -> setup -> exec child, then return
//! the child's exit code. Copy/setup land in Phase 4.

use anyhow::{Context, Result};
use std::process::Command;

use crate::cli::Cli;
use crate::{git, identifier, worktree};

/// Prepare the worktree described by `cli` and run its command inside it.
/// Returns the child's exit code for the caller to propagate.
pub fn launch(cli: &Cli) -> Result<i32> {
    let (program, args) = cli
        .command
        .split_first()
        .context("no command given to run")?;

    let cwd = std::env::current_dir().context("cannot determine current directory")?;

    if let Some(name) = &cli.name {
        identifier::validate_name(name)
            .with_context(|| format!("invalid worktree name {name:?}"))?;
    }

    let plan = worktree::resolve(
        &cwd,
        cli.name.as_deref(),
        &cli.root,
        cli.path.clone(),
        cli.branch.clone(),
        cli.base.clone(),
        cli.detached,
    );

    git::worktree_add(&cwd, &plan)?;

    let status = Command::new(program)
        .args(args)
        .current_dir(&plan.path)
        .status()
        .with_context(|| format!("failed to launch {}", program.to_string_lossy()))?;

    Ok(status.code().unwrap_or(1))
}
