//! Phase 3 — reuse & safety: reuse a matching clean worktree, fail on a dirty
//! one (unless `--allow-dirty`), and fail when the path is not a matching
//! worktree. Never remove worktrees implicitly.

mod common;

use assert_cmd::Command;
use common::{init_repo, named_worktree};
use std::path::Path;

/// Build a `wtr` invocation rooted at `repo` running `true` as the child.
fn wtr(repo: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::cargo_bin("wtr").unwrap();
    cmd.current_dir(repo);
    cmd.args(args);
    cmd.args(["--", "true"]);
    cmd
}

#[test]
fn reuses_matching_clean_worktree() {
    let repo = init_repo();
    wtr(repo.path(), &["-n", "x"]).assert().success();

    // A second run against the same clean target reuses it. (A blind
    // `git worktree add` on the existing path would fail, so success here
    // proves the reuse path was taken.)
    wtr(repo.path(), &["-n", "x"]).assert().success();
    assert!(named_worktree(repo.path(), "x").is_dir());
}

#[test]
fn dirty_worktree_fails_without_allow_dirty() {
    let repo = init_repo();
    wtr(repo.path(), &["-n", "x"]).assert().success();

    // Dirty the worktree with an untracked file.
    std::fs::write(named_worktree(repo.path(), "x").join("dirty.txt"), "wip").unwrap();

    wtr(repo.path(), &["-n", "x"]).assert().failure();

    // The worktree is untouched and reusable with the explicit opt-in.
    assert!(named_worktree(repo.path(), "x").join("dirty.txt").exists());
    wtr(repo.path(), &["-n", "x", "--allow-dirty"])
        .assert()
        .success();
    assert!(named_worktree(repo.path(), "x").is_dir());
}

#[test]
fn reuse_with_branch_mismatch_fails() {
    let repo = init_repo();
    wtr(repo.path(), &["-n", "x"]).assert().success(); // branch worktree/x

    // Same path, but a different requested branch must not silently reuse.
    wtr(repo.path(), &["-n", "x", "--branch", "other"])
        .assert()
        .failure();
}

#[test]
fn path_that_is_not_a_worktree_fails() {
    let repo = init_repo();
    std::fs::create_dir_all(named_worktree(repo.path(), "x")).unwrap();
    std::fs::write(
        named_worktree(repo.path(), "x").join("file.txt"),
        "not a worktree",
    )
    .unwrap();

    wtr(repo.path(), &["-n", "x"]).assert().failure();
}
