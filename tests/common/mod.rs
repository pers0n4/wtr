//! Shared helpers for integration tests. Each `tests/*.rs` file is its own
//! crate, so this module is included via `mod common;` and not every helper is
//! used by every file.
#![allow(dead_code)]

use assert_fs::prelude::*;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;

/// Run a git command in `dir`, asserting success.
pub fn git(dir: &Path, args: &[&str]) {
    let status = StdCommand::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed");
}

/// Run a git command in `dir` and return its trimmed stdout.
pub fn git_stdout(dir: &Path, args: &[&str]) -> String {
    let out = StdCommand::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?} failed");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

pub fn named_worktree(repo: &Path, name: &str) -> PathBuf {
    let project = repo.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let prefix = slug(project);
    let dirname = if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}-{name}")
    };
    repo.join(".worktrees").join(dirname)
}

fn slug(input: &str) -> String {
    let mut out = String::new();
    for ch in input.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// A temp git repo on branch `main` with one commit. It carries `record.sh`, a
/// recorder that writes its cwd then each argv element to `$REC_OUT` and exits
/// 7. Because the script is committed, it appears in every worktree checkout.
pub fn init_repo() -> assert_fs::TempDir {
    let repo = assert_fs::TempDir::new().unwrap();
    git(repo.path(), &["init", "-q", "-b", "main"]);
    git(repo.path(), &["config", "user.email", "t@example.com"]);
    git(repo.path(), &["config", "user.name", "Test"]);
    repo.child("record.sh")
        .write_str(
            "#!/bin/sh\npwd > \"$REC_OUT\"\nfor a in \"$@\"; do printf '%s\\n' \"$a\" >> \"$REC_OUT\"; done\nexit 7\n",
        )
        .unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "init"]);
    repo
}
