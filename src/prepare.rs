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
    excluded_worktrees: &[std::path::PathBuf],
    patterns: &[String],
    setup: Option<&str>,
) -> Result<()> {
    copy_files(source_root, worktree, excluded_worktrees, patterns)?;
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
fn copy_files(
    source_root: &Path,
    worktree: &Path,
    excluded_worktrees: &[std::path::PathBuf],
    patterns: &[String],
) -> Result<()> {
    if patterns.is_empty() {
        return Ok(());
    }
    let root = std::fs::canonicalize(source_root)
        .with_context(|| format!("resolving {}", source_root.display()))?;
    let excluded = excluded_worktrees
        .iter()
        .filter_map(|p| std::fs::canonicalize(p).ok())
        .collect::<Vec<_>>();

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
            if excluded.iter().any(|p| src.starts_with(p)) {
                continue;
            }
            let rel = src.strip_prefix(&root).map_err(|_| {
                anyhow::anyhow!(
                    "copy pattern {pat:?} matches {} outside the repository",
                    src.display()
                )
            })?;

            let dest = worktree.join(rel);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("creating {}", parent.display()))?;
            }
            match std::fs::symlink_metadata(&dest) {
                Ok(meta) if meta.file_type().is_file() => {
                    let existing = std::fs::read(&dest)
                        .with_context(|| format!("reading existing {}", dest.display()))?;
                    let incoming = std::fs::read(&src)
                        .with_context(|| format!("reading {}", src.display()))?;
                    if existing == incoming {
                        continue;
                    }
                    bail!(
                        "refusing to overwrite existing file {} with {}",
                        dest.display(),
                        src.display()
                    );
                }
                Ok(_) => {
                    bail!(
                        "refusing to overwrite existing non-file {} with {}",
                        dest.display(),
                        src.display()
                    );
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(e).with_context(|| format!("reading {}", dest.display()));
                }
            }
            std::fs::copy(&src, &dest)
                .with_context(|| format!("copying {} -> {}", src.display(), dest.display()))?;
        }
    }
    Ok(())
}

/// Run `cmd` as a shell command (`sh -c`) with `worktree` as the working
/// directory, so it can use pipes, `&&`, redirection, and variable expansion.
/// A non-zero exit aborts before the child command runs.
fn run_setup(worktree: &Path, cmd: &str) -> Result<()> {
    let status = Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .current_dir(worktree)
        .status()
        .with_context(|| format!("failed to run setup command {cmd:?}"))?;

    if !status.success() {
        bail!("setup command {cmd:?} failed ({status})");
    }
    Ok(())
}
