//! Phase 1 — tracer-bullet launch: detached ULID worktree, literal argv
//! passthrough, exec inside the worktree, exit-code mirror.

use assert_cmd::Command;
use assert_fs::prelude::*;
use std::path::Path;
use std::process::Command as StdCommand;

/// Run a git command in `dir`, asserting success.
fn git(dir: &Path, args: &[&str]) {
    let status = StdCommand::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed");
}

/// A temp git repo with one commit. It carries `record.sh`, a recorder that
/// writes its cwd then each argv element to `$REC_OUT` and exits 7. Because the
/// script is committed, it appears in every worktree checkout.
fn init_repo() -> assert_fs::TempDir {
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

#[test]
fn detached_launch_passes_argv_verbatim_runs_in_worktree_and_mirrors_exit() {
    let repo = init_repo();
    let out = repo.child("rec.out");

    Command::cargo_bin("wtr")
        .unwrap()
        .current_dir(repo.path())
        .env("REC_OUT", out.path())
        .args([
            "--",
            "sh",
            "record.sh",
            "--permission-mode",
            "bypassPermissions",
        ])
        .assert()
        .code(7);

    // A worktree was created under the default root.
    assert!(
        repo.path().join(".worktrees").is_dir(),
        "default .worktrees root created"
    );

    let recorded = std::fs::read_to_string(out.path()).unwrap();
    let mut lines = recorded.lines();

    // The child ran with cwd inside the worktree.
    let cwd_line = lines.next().unwrap();
    assert!(
        cwd_line.contains("/.worktrees/"),
        "child ran inside the worktree, got {cwd_line}"
    );

    // argv after `--` reached the child literally — flags were not interpreted.
    let argv: Vec<&str> = lines.collect();
    assert_eq!(argv, ["--permission-mode", "bypassPermissions"]);
}

#[test]
fn propagates_nonzero_exit_code() {
    let repo = init_repo();

    Command::cargo_bin("wtr")
        .unwrap()
        .current_dir(repo.path())
        .args(["--", "sh", "-c", "exit 3"])
        .assert()
        .code(3);
}
