//! Phase 4 — prepare: `.wtr.toml`-driven file copy and post-create setup.
//! Lifecycle is create -> copy -> setup -> exec, fail-closed on setup failure.

mod common;

use assert_cmd::Command;
use assert_fs::prelude::*;
use common::{git, init_repo, named_worktree};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Commit an executable script into the repo so it appears in worktree checkouts.
fn commit_script(repo: &assert_fs::TempDir, name: &str, body: &str) {
    let f = repo.child(name);
    f.write_str(body).unwrap();
    std::fs::set_permissions(f.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    git(repo.path(), &["add", name]);
    git(repo.path(), &["commit", "-qm", "script"]);
}

fn wtr(repo: &Path) -> Command {
    let mut c = Command::cargo_bin("wtr").unwrap();
    c.current_dir(repo);
    c
}

#[test]
fn copies_files_listed_in_config() {
    let repo = init_repo();
    repo.child(".wtr.toml")
        .write_str("copy = [\".env\"]\n")
        .unwrap();
    repo.child(".env").write_str("SECRET=1\n").unwrap();

    wtr(repo.path())
        .args(["-n", "x", "--", "true"])
        .assert()
        .success();

    let copied = named_worktree(repo.path(), "x").join(".env");
    assert_eq!(std::fs::read_to_string(copied).unwrap(), "SECRET=1\n");
}

#[test]
fn copy_flag_appends_and_no_copy_skips() {
    let repo = init_repo();
    repo.child(".wtr.toml")
        .write_str("copy = [\".env\"]\n")
        .unwrap();
    repo.child(".env").write_str("E\n").unwrap();
    repo.child("extra.txt").write_str("X\n").unwrap();

    wtr(repo.path())
        .args(["-n", "a", "--copy", "extra.txt", "--", "true"])
        .assert()
        .success();
    assert!(named_worktree(repo.path(), "a").join(".env").exists());
    assert!(named_worktree(repo.path(), "a").join("extra.txt").exists());

    wtr(repo.path())
        .args(["-n", "b", "--no-copy", "--", "true"])
        .assert()
        .success();
    assert!(!named_worktree(repo.path(), "b").join(".env").exists());
}

#[test]
fn copy_does_not_overwrite_changed_file_when_reusing_dirty_worktree() {
    let repo = init_repo();
    repo.child(".wtr.toml")
        .write_str("copy = [\".env\"]\n")
        .unwrap();
    repo.child(".env").write_str("SOURCE=1\n").unwrap();

    wtr(repo.path())
        .args(["-n", "x", "--", "true"])
        .assert()
        .success();

    let copied = named_worktree(repo.path(), "x").join(".env");
    std::fs::write(&copied, "DIRTY=1\n").unwrap();

    wtr(repo.path())
        .args(["-n", "x", "--allow-dirty", "--", "true"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("refusing to overwrite"));

    assert_eq!(std::fs::read_to_string(copied).unwrap(), "DIRTY=1\n");
}

#[test]
fn copy_globs_ignore_registered_worktree_matches() {
    let repo = init_repo();

    wtr(repo.path())
        .args(["-n", "x", "--", "true"])
        .assert()
        .success();
    std::fs::write(
        named_worktree(repo.path(), "x").join("runtime.txt"),
        "runtime\n",
    )
    .unwrap();

    repo.child(".wtr.toml")
        .write_str("copy = [\".worktrees/**/*.txt\"]\n")
        .unwrap();

    wtr(repo.path())
        .args(["-n", "y", "--", "true"])
        .assert()
        .success();

    let nested_runtime = named_worktree(repo.path(), "y")
        .join(".worktrees")
        .join(named_worktree(repo.path(), "x").file_name().unwrap())
        .join("runtime.txt");
    assert!(
        !nested_runtime.exists(),
        "copy must not use registered worktree contents as sources"
    );
}

#[test]
fn copies_glob_matches_preserving_subdirectories() {
    let repo = init_repo();
    repo.child(".wtr.toml")
        .write_str("copy = [\"secrets/*.env\"]\n")
        .unwrap();
    repo.child("secrets/a.env").write_str("A\n").unwrap();
    repo.child("secrets/b.env").write_str("B\n").unwrap();
    repo.child("secrets/skip.txt").write_str("no\n").unwrap();

    wtr(repo.path())
        .args(["-n", "x", "--", "true"])
        .assert()
        .success();

    let wt = named_worktree(repo.path(), "x");
    assert_eq!(
        std::fs::read_to_string(wt.join("secrets/a.env")).unwrap(),
        "A\n"
    );
    assert!(
        wt.join("secrets/b.env").exists(),
        "glob matched both .env files"
    );
    assert!(
        !wt.join("secrets/skip.txt").exists(),
        "glob excluded the non-matching file"
    );
}

#[test]
fn missing_copy_entry_is_skipped() {
    let repo = init_repo();
    repo.child(".wtr.toml")
        .write_str("copy = [\".env\"]\n")
        .unwrap();
    // .env intentionally does not exist.

    wtr(repo.path())
        .args(["-n", "x", "--", "true"])
        .assert()
        .success();
    assert!(!named_worktree(repo.path(), "x").join(".env").exists());
}

#[test]
fn copy_pattern_escaping_the_repo_is_rejected() {
    let tmp = assert_fs::TempDir::new().unwrap();
    // A secret living outside the repository.
    tmp.child("secret.txt").write_str("TOPSECRET\n").unwrap();

    let repo = tmp.child("repo");
    repo.create_dir_all().unwrap();
    let p = repo.path();
    git(p, &["init", "-q", "-b", "main"]);
    git(p, &["config", "user.email", "t@example.com"]);
    git(p, &["config", "user.name", "Test"]);
    repo.child(".wtr.toml")
        .write_str("copy = [\"../secret.txt\"]\n")
        .unwrap();
    repo.child("f.txt").write_str("x").unwrap();
    git(p, &["add", "."]);
    git(p, &["commit", "-qm", "init"]);

    // wtr must refuse to copy a file from outside the repository.
    Command::cargo_bin("wtr")
        .unwrap()
        .current_dir(p)
        .args(["-n", "x", "--", "true"])
        .assert()
        .failure();
    assert!(!p.join(".worktrees/secret.txt").exists());
    assert!(!named_worktree(p, "x").join("secret.txt").exists());
}

#[test]
fn copy_following_a_symlink_outside_the_repo_is_rejected() {
    let tmp = assert_fs::TempDir::new().unwrap();
    tmp.child("secret.txt").write_str("S\n").unwrap();

    let repo = tmp.child("repo");
    repo.create_dir_all().unwrap();
    let p = repo.path();
    git(p, &["init", "-q", "-b", "main"]);
    git(p, &["config", "user.email", "t@example.com"]);
    git(p, &["config", "user.name", "Test"]);
    // A committed symlink inside the repo pointing at a file outside it.
    std::os::unix::fs::symlink("../secret.txt", p.join("link")).unwrap();
    repo.child(".wtr.toml")
        .write_str("copy = [\"link\"]\n")
        .unwrap();
    git(p, &["add", "."]);
    git(p, &["commit", "-qm", "init"]);

    Command::cargo_bin("wtr")
        .unwrap()
        .current_dir(p)
        .args(["-n", "x", "--", "true"])
        .assert()
        .failure();
    assert!(!named_worktree(p, "x").join("link").exists());
}

#[test]
fn failing_setup_aborts_before_child_runs() {
    let repo = init_repo();
    commit_script(&repo, "setup.sh", "#!/bin/sh\nexit 1\n");
    repo.child(".wtr.toml")
        .write_str("setup = \"./setup.sh\"\n")
        .unwrap();
    let out = repo.child("rec.out");

    wtr(repo.path())
        .env("REC_OUT", out.path())
        .args(["-n", "x", "--", "sh", "record.sh", "marker"])
        .assert()
        .failure();

    assert!(!out.path().exists(), "child must not run when setup fails");
}

#[test]
fn setup_runs_as_a_shell_command() {
    let repo = init_repo();
    // Shell-only behavior: redirection. Under plain argv exec, `echo` would just
    // print "configured > marker.txt" and create no file.
    repo.child(".wtr.toml")
        .write_str("setup = \"echo configured > marker.txt\"\n")
        .unwrap();

    wtr(repo.path())
        .args(["-n", "x", "--", "true"])
        .assert()
        .success();

    let marker = named_worktree(repo.path(), "x").join("marker.txt");
    assert_eq!(
        std::fs::read_to_string(marker).unwrap().trim(),
        "configured"
    );
}

#[test]
fn successful_setup_runs_in_worktree() {
    let repo = init_repo();
    commit_script(&repo, "setup.sh", "#!/bin/sh\ntouch setup-ran\n");
    repo.child(".wtr.toml")
        .write_str("setup = \"./setup.sh\"\n")
        .unwrap();

    wtr(repo.path())
        .args(["-n", "x", "--", "true"])
        .assert()
        .success();
    assert!(named_worktree(repo.path(), "x").join("setup-ran").exists());
}

#[test]
fn no_setup_skips_configured_setup() {
    let repo = init_repo();
    commit_script(&repo, "setup.sh", "#!/bin/sh\nexit 1\n");
    repo.child(".wtr.toml")
        .write_str("setup = \"./setup.sh\"\n")
        .unwrap();

    wtr(repo.path())
        .args(["-n", "x", "--no-setup", "--", "true"])
        .assert()
        .success();
}

#[test]
fn setup_flag_overrides_config() {
    let repo = init_repo();
    commit_script(&repo, "ok.sh", "#!/bin/sh\ntouch ran\n");

    wtr(repo.path())
        .args(["-n", "x", "--setup", "./ok.sh", "--", "true"])
        .assert()
        .success();
    assert!(named_worktree(repo.path(), "x").join("ran").exists());
}
