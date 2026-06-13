//! Phase 1 — tracer-bullet launch: detached worktree, literal argv passthrough,
//! exec inside the worktree, exit-code mirror.

mod common;

use assert_cmd::Command;
use assert_fs::prelude::*;
use common::{git, init_repo};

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

#[cfg(unix)]
#[test]
fn unix_exec_replaces_wtr_before_running_child() {
    let repo = init_repo();
    let out = repo.child("parent.out");
    repo.child("parent.sh")
        .write_str("#!/bin/sh\nps -p \"$PPID\" -o comm= > \"$REC_OUT\"\n")
        .unwrap();
    git(repo.path(), &["add", "parent.sh"]);
    git(repo.path(), &["commit", "-qm", "parent script"]);

    Command::cargo_bin("wtr")
        .unwrap()
        .current_dir(repo.path())
        .env("REC_OUT", out.path())
        .args(["--", "sh", "parent.sh"])
        .assert()
        .success();

    let parent_comm = std::fs::read_to_string(out.path()).unwrap();
    let parent_name = std::path::Path::new(parent_comm.trim())
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(parent_comm.trim());
    assert!(
        parent_name != "wtr",
        "child should not have wtr as its parent after exec, got {parent_comm:?}"
    );
}
