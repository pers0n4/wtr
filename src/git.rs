//! Thin wrapper over the installed `git` CLI. Keeps git execution behind one
//! seam so an alternate backend could be evaluated later.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::worktree::Plan;

/// A worktree registered with the repository.
#[derive(Debug)]
pub struct WorktreeEntry {
    pub path: PathBuf,
    /// Short branch name, or `None` if the worktree is detached.
    pub branch: Option<String>,
}

/// List the worktrees registered for the repository at `repo_cwd`.
pub fn list_worktrees(repo_cwd: &Path) -> Result<Vec<WorktreeEntry>> {
    let out = Command::new("git")
        .current_dir(repo_cwd)
        .args(["worktree", "list", "--porcelain"])
        .output()
        .context("failed to spawn git")?;
    if !out.status.success() {
        bail!("git worktree list failed ({})", out.status);
    }
    Ok(parse_worktree_list(&String::from_utf8_lossy(&out.stdout)))
}

/// Parse the `--porcelain` output of `git worktree list`. Each record starts
/// with a `worktree <path>` line and ends at a blank line; `branch
/// refs/heads/<name>` names the branch, a `detached` line leaves it `None`.
fn parse_worktree_list(s: &str) -> Vec<WorktreeEntry> {
    let mut entries = Vec::new();
    let mut path: Option<PathBuf> = None;
    let mut branch: Option<String> = None;

    for line in s.lines() {
        if let Some(p) = line.strip_prefix("worktree ") {
            path = Some(PathBuf::from(p));
            branch = None;
        } else if let Some(b) = line.strip_prefix("branch ") {
            branch = Some(b.strip_prefix("refs/heads/").unwrap_or(b).to_string());
        } else if line.is_empty()
            && let Some(p) = path.take()
        {
            entries.push(WorktreeEntry {
                path: p,
                branch: branch.take(),
            });
        }
    }
    if let Some(p) = path.take() {
        entries.push(WorktreeEntry { path: p, branch });
    }
    entries
}

/// The top-level directory of the repository containing `cwd`.
pub fn repo_root(cwd: &Path) -> Result<PathBuf> {
    let out = Command::new("git")
        .current_dir(cwd)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .context("failed to spawn git")?;
    if !out.status.success() {
        bail!("not inside a git repository");
    }
    let s = String::from_utf8(out.stdout).context("git output was not UTF-8")?;
    Ok(PathBuf::from(s.trim()))
}

/// Whether the worktree at `worktree_path` has uncommitted changes (tracked or
/// untracked).
pub fn is_dirty(worktree_path: &Path) -> Result<bool> {
    let out = Command::new("git")
        .current_dir(worktree_path)
        .args(["status", "--porcelain"])
        .output()
        .context("failed to spawn git")?;
    if !out.status.success() {
        bail!("git status failed ({})", out.status);
    }
    Ok(!out.stdout.is_empty())
}

/// Validate a user-facing local branch name before invoking a mutating git
/// command. This keeps invalid refs from reaching `git worktree add`.
pub fn validate_branch(repo_cwd: &Path, branch: &str) -> Result<()> {
    let out = Command::new("git")
        .current_dir(repo_cwd)
        .args(["check-ref-format", "--branch", branch])
        .output()
        .context("failed to spawn git")?;
    if !out.status.success() {
        bail!("invalid branch {branch:?}");
    }
    Ok(())
}

/// Create the worktree described by `plan`, run from `repo_cwd` so git resolves
/// the invoking repository. Inherits stdio so git's own output reaches the user.
///
/// New branch: `git worktree add -b <branch> <path> [<base>]`.
/// Existing branch: `git worktree add <path> <branch>` (checked out as-is;
/// `<base>` does not apply to an already-created branch).
/// Detached: `git worktree add --detach <path> [<base>]`.
pub fn worktree_add(repo_cwd: &Path, plan: &Plan) -> Result<()> {
    let mut cmd = Command::new("git");
    cmd.current_dir(repo_cwd).arg("worktree").arg("add");

    match &plan.branch {
        Some(branch) if branch_exists(repo_cwd, branch)? => {
            if plan.base.is_some() {
                eprintln!("wtr: branch {branch} already exists; --base is ignored");
            }
            cmd.arg(&plan.path).arg(branch);
        }
        Some(branch) => {
            cmd.arg("-b").arg(branch).arg(&plan.path);
            if let Some(base) = &plan.base {
                cmd.arg(base);
            }
        }
        None => {
            cmd.arg("--detach").arg(&plan.path);
            if let Some(base) = &plan.base {
                cmd.arg(base);
            }
        }
    }

    let status = cmd.status().context("failed to spawn git")?;
    if !status.success() {
        bail!("git worktree add failed ({status})");
    }
    Ok(())
}

/// Whether a local branch named `branch` already exists.
fn branch_exists(repo_cwd: &Path, branch: &str) -> Result<bool> {
    let status = Command::new("git")
        .current_dir(repo_cwd)
        .args([
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ])
        .status()
        .context("failed to spawn git")?;
    Ok(status.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_branch_and_detached_records() {
        let out = "worktree /repo\nHEAD abc\nbranch refs/heads/main\n\n\
                   worktree /repo/.worktrees/x\nHEAD def\nbranch refs/heads/worktree/x\n\n\
                   worktree /repo/.worktrees/y\nHEAD 012\ndetached\n";
        let entries = parse_worktree_list(out);

        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].path, PathBuf::from("/repo"));
        assert_eq!(entries[0].branch.as_deref(), Some("main"));
        assert_eq!(entries[1].branch.as_deref(), Some("worktree/x"));
        assert_eq!(entries[2].path, PathBuf::from("/repo/.worktrees/y"));
        assert_eq!(entries[2].branch, None);
    }
}
