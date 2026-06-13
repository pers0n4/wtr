//! Lifecycle orchestration: decide -> create-or-reuse -> exec child, then return
//! the child's exit code. Copy/setup land in Phase 4.

use anyhow::{Context, Result, bail};
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

use crate::cli::Cli;
use crate::worktree::Plan;
use crate::{config, error, git, identifier, prepare, worktree};

/// What to do about the resolved target path.
enum Action {
    /// Path is free — create the worktree.
    Create,
    /// Path is an existing, matching worktree — run in it as-is.
    Reuse,
}

/// Prepare the worktree described by `cli` and run its command inside it.
/// Returns the child's exit code for the caller to propagate.
pub fn launch(cli: &Cli) -> Result<i32> {
    let (program, args) = cli
        .command
        .split_first()
        .context("no command given to run")?;

    let cwd = std::env::current_dir().context("cannot determine current directory")?;
    let repo_root = git::repo_root(&cwd)?;

    if let Some(name) = &cli.name {
        identifier::validate_name(name)
            .with_context(|| format!("invalid worktree name {name:?}"))?;
    }

    let project = repo_root.file_name().and_then(|s| s.to_str());
    let plan = worktree::resolve(
        &cwd,
        worktree::Request {
            name: cli.name.as_deref(),
            project,
            root: &cli.root,
            path: cli.path.clone(),
            branch: cli.branch.clone(),
            base: cli.base.clone(),
            detached: cli.detached,
        },
    )
    .context("failed to resolve worktree plan")?;

    if let Some(branch) = &plan.branch {
        let branch_context = if cli.branch.is_some() {
            format!("invalid branch {branch:?}")
        } else {
            format!(
                "invalid worktree name {:?}",
                cli.name.as_deref().unwrap_or_default()
            )
        };
        git::validate_branch(&cwd, branch).with_context(|| branch_context)?;
    }

    match decide(&cwd, &plan, cli.allow_dirty)? {
        Action::Create => git::worktree_add(&cwd, &plan)?,
        Action::Reuse => {}
    }

    let cfg = config::load(&repo_root)?;
    let copy = if cli.no_copy {
        Vec::new()
    } else {
        let mut v = cfg.copy.clone();
        v.extend(cli.copy.iter().cloned());
        v
    };
    let setup = if cli.no_setup {
        None
    } else {
        cli.setup.as_deref().or(cfg.setup.as_deref())
    };
    let canonical_repo_root = std::fs::canonicalize(&repo_root)
        .with_context(|| format!("cannot resolve {}", repo_root.display()))?;
    let excluded_worktrees = git::list_worktrees(&cwd)?
        .into_iter()
        .map(|entry| entry.path)
        .filter(|path| std::fs::canonicalize(path).is_ok_and(|p| p != canonical_repo_root))
        .collect::<Vec<_>>();
    prepare::prepare(&repo_root, &plan.path, &excluded_worktrees, &copy, setup)?;

    Ok(run_child(program, args, &plan.path))
}

#[cfg(unix)]
fn run_child(program: &OsStr, args: &[OsString], cwd: &Path) -> i32 {
    use std::os::unix::process::CommandExt;

    let e = Command::new(program).args(args).current_dir(cwd).exec();
    eprintln!("wtr: failed to launch {}: {e}", program.to_string_lossy());
    error::spawn_exit_code(e.kind())
}

#[cfg(not(unix))]
fn run_child(program: &OsStr, args: &[OsString], cwd: &Path) -> i32 {
    let status = match Command::new(program).args(args).current_dir(cwd).status() {
        Ok(status) => status,
        Err(e) => {
            eprintln!("wtr: failed to launch {}: {e}", program.to_string_lossy());
            return error::spawn_exit_code(e.kind());
        }
    };

    exit_code(status)
}

#[cfg(not(unix))]
fn exit_code(status: std::process::ExitStatus) -> i32 {
    status.code().unwrap_or(error::WTR_ERROR)
}

/// Decide whether to create the worktree or reuse an existing one, failing
/// closed on a dirty or non-matching target.
fn decide(cwd: &Path, plan: &Plan, allow_dirty: bool) -> Result<Action> {
    if !plan.path.exists() {
        return Ok(Action::Create);
    }

    // The path exists, so it must be a registered worktree matching the target.
    let target = std::fs::canonicalize(&plan.path)
        .with_context(|| format!("cannot resolve {}", plan.path.display()))?;
    let entry = git::list_worktrees(cwd)?
        .into_iter()
        .find(|e| std::fs::canonicalize(&e.path).is_ok_and(|p| p == target));

    let Some(entry) = entry else {
        bail!(
            "target path {} exists but is not a git worktree",
            plan.path.display()
        );
    };

    if entry.branch != plan.branch {
        bail!(
            "worktree at {} does not match the requested target (branch mismatch)",
            plan.path.display()
        );
    }

    if git::is_dirty(&plan.path)? && !allow_dirty {
        bail!(
            "worktree at {} has uncommitted changes; pass --allow-dirty to reuse it",
            plan.path.display()
        );
    }

    Ok(Action::Reuse)
}
