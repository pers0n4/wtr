//! Worktree preparation: copy configured files from the source worktree, then
//! run the setup command. Runs after the worktree exists and before the child;
//! a failed copy or setup aborts the launch (fail-closed).

use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Command;

/// Copy `patterns` from `source_root` into `worktree`, then run `setup` (if any)
/// with the worktree as its working directory.
pub fn prepare(
    source_root: &Path,
    worktree: &Path,
    patterns: &[String],
    setup: Option<&str>,
) -> Result<()> {
    copy_files(source_root, worktree, patterns)?;
    if let Some(cmd) = setup {
        run_setup(worktree, cmd)?;
    }
    Ok(())
}

/// Copy each glob match (files only) from `source_root` into `worktree`,
/// preserving the path relative to `source_root`. Patterns that match nothing
/// are skipped silently — a configured file may legitimately be absent. A match
/// that resolves outside the repository (e.g. via `..` or a symlink) is rejected,
/// so a `.wtr.toml` cannot pull files in from elsewhere on the machine.
fn copy_files(source_root: &Path, worktree: &Path, patterns: &[String]) -> Result<()> {
    if patterns.is_empty() {
        return Ok(());
    }
    let root = std::fs::canonicalize(source_root)
        .with_context(|| format!("resolving {}", source_root.display()))?;

    for pat in patterns {
        let full = source_root.join(pat);
        let full = full
            .to_str()
            .with_context(|| format!("non-UTF-8 copy pattern {pat:?}"))?;

        for entry in glob::glob(full).with_context(|| format!("invalid copy pattern {pat:?}"))? {
            let src = entry.with_context(|| format!("failed to read a match for {pat:?}"))?;
            if !src.is_file() {
                continue;
            }

            let src = std::fs::canonicalize(&src)
                .with_context(|| format!("resolving {}", src.display()))?;
            if !src.starts_with(&root) {
                bail!(
                    "copy pattern {pat:?} matches {} outside the repository",
                    src.display()
                );
            }
            let rel = src.strip_prefix(&root).expect("src is under root");

            let dest = worktree.join(rel);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("creating {}", parent.display()))?;
            }
            std::fs::copy(&src, &dest)
                .with_context(|| format!("copying {} -> {}", src.display(), dest.display()))?;
        }
    }
    Ok(())
}

/// Run `cmd` (whitespace-split into argv, no shell) with `worktree` as the
/// working directory. A non-zero exit aborts before the child command runs.
fn run_setup(worktree: &Path, cmd: &str) -> Result<()> {
    let mut parts = cmd.split_whitespace();
    let program = parts.next().context("setup command is empty")?;

    let status = Command::new(program)
        .args(parts)
        .current_dir(worktree)
        .status()
        .with_context(|| format!("failed to run setup command {cmd:?}"))?;

    if !status.success() {
        bail!("setup command {cmd:?} failed ({status})");
    }
    Ok(())
}
