//! Thin wrapper over the installed `git` CLI. Keeps git execution behind one
//! seam so an alternate backend could be evaluated later.

use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Command;

/// Create a detached worktree at `path`, run from `repo_cwd` so git resolves
/// the invoking repository. Inherits stdio so git's own output reaches the user.
pub fn worktree_add_detached(repo_cwd: &Path, path: &Path) -> Result<()> {
    let status = Command::new("git")
        .arg("worktree")
        .arg("add")
        .arg("--detach")
        .arg(path)
        .current_dir(repo_cwd)
        .status()
        .context("failed to spawn git")?;

    if !status.success() {
        bail!("git worktree add failed ({status})");
    }
    Ok(())
}
