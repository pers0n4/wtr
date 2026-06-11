//! Thin wrapper over the installed `git` CLI. Keeps git execution behind one
//! seam so an alternate backend could be evaluated later.

use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Command;

use crate::worktree::Plan;

/// Create the worktree described by `plan`, run from `repo_cwd` so git resolves
/// the invoking repository. Inherits stdio so git's own output reaches the user.
///
/// With a branch: `git worktree add -b <branch> <path> [<base>]`.
/// Detached: `git worktree add --detach <path> [<base>]`.
pub fn worktree_add(repo_cwd: &Path, plan: &Plan) -> Result<()> {
    let mut cmd = Command::new("git");
    cmd.current_dir(repo_cwd).arg("worktree").arg("add");

    match &plan.branch {
        Some(branch) => {
            cmd.arg("-b").arg(branch).arg(&plan.path);
        }
        None => {
            cmd.arg("--detach").arg(&plan.path);
        }
    }
    if let Some(base) = &plan.base {
        cmd.arg(base);
    }

    let status = cmd.status().context("failed to spawn git")?;
    if !status.success() {
        bail!("git worktree add failed ({status})");
    }
    Ok(())
}
