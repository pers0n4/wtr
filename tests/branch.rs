//! Phase 2 — named branch launch and path options: branch derivation,
//! `--branch`/`--base`/`--detached`, `--root`/`--path`, and name validation.

mod common;

use assert_cmd::Command;
use assert_fs::prelude::*;
use common::{git, git_stdout, init_repo, named_worktree};
use std::path::Path;

/// Build a `wtr` invocation rooted at `repo` running `true` as the child.
fn wtr(repo: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::cargo_bin("wtr").unwrap();
    cmd.current_dir(repo);
    cmd.args(args);
    cmd.args(["--", "true"]);
    cmd
}

fn branch_of(worktree: &Path) -> String {
    git_stdout(worktree, &["rev-parse", "--abbrev-ref", "HEAD"])
}

#[test]
fn named_launch_creates_derived_branch_and_default_path() {
    let repo = init_repo();
    wtr(repo.path(), &["-n", "fix-login"]).assert().success();

    let wt = named_worktree(repo.path(), "fix-login");
    assert!(wt.is_dir(), "default path .worktrees/<project>-<name>");
    assert_eq!(branch_of(&wt), "worktree/fix-login");
}

#[test]
fn positional_name_is_shorthand_for_name_option() {
    let repo = init_repo();
    wtr(repo.path(), &["fix-login"]).assert().success();

    let wt = named_worktree(repo.path(), "fix-login");
    assert!(wt.is_dir(), "positional name derives the default path");
    assert_eq!(branch_of(&wt), "worktree/fix-login");
}

#[test]
fn positional_name_conflicts_with_name_option() {
    let repo = init_repo();
    wtr(repo.path(), &["fix-login", "-n", "other"])
        .assert()
        .failure();
}

#[test]
fn explicit_branch_overrides_derived_name() {
    let repo = init_repo();
    wtr(repo.path(), &["--branch", "feature/x", "-n", "fix-login"])
        .assert()
        .success();

    let wt = named_worktree(repo.path(), "fix-login");
    assert_eq!(branch_of(&wt), "feature/x");
}

#[test]
fn detached_forces_detached_even_with_name() {
    let repo = init_repo();
    wtr(repo.path(), &["-n", "x", "--detached"])
        .assert()
        .success();

    let wt = named_worktree(repo.path(), "x");
    assert_eq!(branch_of(&wt), "HEAD", "detached worktree has no branch");
}

#[test]
fn base_ref_bases_branch_on_given_ref_not_current_head() {
    let repo = init_repo();
    let main_sha = git_stdout(repo.path(), &["rev-parse", "HEAD"]);

    // Advance a different branch so the current HEAD differs from main.
    git(repo.path(), &["checkout", "-q", "-b", "dev"]);
    repo.child("more.txt").write_str("x").unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "dev work"]);

    wtr(repo.path(), &["--base", "main", "-n", "x"])
        .assert()
        .success();

    let wt = named_worktree(repo.path(), "x");
    assert_eq!(
        git_stdout(&wt, &["rev-parse", "HEAD"]),
        main_sha,
        "branch based on main, not the current (dev) HEAD"
    );
}

#[test]
fn root_option_changes_parent_directory() {
    let repo = init_repo();
    wtr(repo.path(), &["--root", ".branches", "-n", "x"])
        .assert()
        .success();

    let wt = named_worktree(repo.path(), "x")
        .strip_prefix(repo.path().join(".worktrees"))
        .unwrap()
        .to_path_buf();
    assert!(repo.path().join(".branches").join(wt).is_dir());
}

#[test]
fn path_override_places_worktree_at_exact_path() {
    let repo = init_repo();
    wtr(repo.path(), &["--path", "scratch/here", "-n", "x"])
        .assert()
        .success();

    let wt = repo.path().join("scratch/here");
    assert!(wt.is_dir(), "exact path override");
    assert_eq!(
        branch_of(&wt),
        "worktree/x",
        "identifier still drives branch"
    );
}

#[test]
fn reuses_an_existing_branch_for_a_new_worktree() {
    let repo = init_repo();
    // The branch a named launch derives already exists.
    git(repo.path(), &["branch", "worktree/x"]);

    wtr(repo.path(), &["-n", "x"]).assert().success();

    let wt = named_worktree(repo.path(), "x");
    assert!(wt.is_dir());
    assert_eq!(branch_of(&wt), "worktree/x");
}

#[test]
fn branch_already_checked_out_elsewhere_fails() {
    let repo = init_repo();
    wtr(repo.path(), &["-n", "x"]).assert().success();

    // Same branch requested at a different path — git refuses to check a branch
    // out twice; wtr must surface that as a failure, not silently misbehave.
    wtr(repo.path(), &["-n", "x", "--path", "other"])
        .assert()
        .failure();
}

#[test]
fn base_is_ignored_with_a_warning_when_branch_exists() {
    let repo = init_repo();
    git(repo.path(), &["branch", "worktree/x"]);

    wtr(repo.path(), &["-n", "x", "--base", "main"])
        .assert()
        .success()
        .stderr(predicates::str::contains("--base is ignored"));
}

#[test]
fn generated_id_is_prefixed_with_slugified_project_name() {
    // A repo directory whose name needs slugifying (space, dot, uppercase).
    let tmp = assert_fs::TempDir::new().unwrap();
    let repo = tmp.child("My Cool.Proj");
    repo.create_dir_all().unwrap();
    let p = repo.path();
    git(p, &["init", "-q", "-b", "main"]);
    git(p, &["config", "user.email", "t@example.com"]);
    git(p, &["config", "user.name", "Test"]);
    repo.child("f.txt").write_str("x").unwrap();
    git(p, &["add", "."]);
    git(p, &["commit", "-qm", "init"]);

    Command::cargo_bin("wtr")
        .unwrap()
        .current_dir(p)
        .args(["--", "true"])
        .assert()
        .success();

    let entry = std::fs::read_dir(p.join(".worktrees"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name()
        .into_string()
        .unwrap();
    assert!(
        entry.starts_with("my-cool-proj-"),
        "generated id prefixed with project slug, got {entry}"
    );
    assert_eq!(
        entry.strip_prefix("my-cool-proj-").unwrap().len(),
        12,
        "12-char id follows the prefix"
    );
}

#[test]
fn rejects_name_with_path_separator() {
    let repo = init_repo();
    wtr(repo.path(), &["-n", "a/b"]).assert().failure();
    assert!(
        !repo.path().join(".worktrees").exists(),
        "no worktree created for an invalid name"
    );
}

#[test]
fn rejects_parent_directory_name() {
    let repo = init_repo();
    wtr(repo.path(), &["-n", "../evil"]).assert().failure();
    assert!(!repo.path().join(".worktrees").exists());
}

#[test]
fn rejects_name_with_leading_or_trailing_whitespace() {
    let repo = init_repo();
    wtr(repo.path(), &["-n", " x"]).assert().failure();
    wtr(repo.path(), &["-n", "x "]).assert().failure();
    assert!(!repo.path().join(".worktrees").exists());
}

#[test]
fn rejects_names_that_would_make_invalid_git_branches() {
    let repo = init_repo();
    wtr(repo.path(), &["-n", "bad.lock"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("invalid worktree name"));
    assert!(!repo.path().join(".worktrees").exists());
}

#[test]
fn rejects_invalid_explicit_branch_before_creating_worktree() {
    let repo = init_repo();
    wtr(repo.path(), &["--branch", "bad..branch", "-n", "x"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("invalid branch"));
    assert!(!repo.path().join(".worktrees").exists());
}
