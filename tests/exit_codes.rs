//! Phase 5 — exit-code policy: wtr's own failures use codes distinct from a
//! launched child's, following the `env`/`timeout` launcher convention.

mod common;

use assert_cmd::Command;
use common::init_repo;

#[test]
fn missing_child_command_exits_127() {
    let repo = init_repo();
    Command::cargo_bin("wtr")
        .unwrap()
        .current_dir(repo.path())
        .args(["--", "definitely-not-a-real-command-xyz"])
        .assert()
        .code(127);
}

#[test]
fn wtr_setup_failure_exits_125_distinct_from_child() {
    // Not a git repository: worktree creation fails before any child runs.
    let dir = assert_fs::TempDir::new().unwrap();
    Command::cargo_bin("wtr")
        .unwrap()
        .current_dir(dir.path())
        .args(["--", "true"])
        .assert()
        .code(125);
}

#[test]
fn child_exit_code_passes_through_distinct_from_wtr_errors() {
    let repo = init_repo();
    // A child exiting 1 must stay 1 — not be confused with a wtr error.
    Command::cargo_bin("wtr")
        .unwrap()
        .current_dir(repo.path())
        .args(["--", "sh", "-c", "exit 1"])
        .assert()
        .code(1);
}
