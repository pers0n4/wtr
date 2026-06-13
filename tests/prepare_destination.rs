//! Prepare destination safety: copying must not follow destination symlinks or
//! mutate files outside the target worktree.

mod common;

use assert_cmd::Command;
use assert_fs::prelude::*;
use common::{init_repo, named_worktree};
use std::path::Path;

fn wtr(repo: &Path) -> Command {
    let mut c = Command::cargo_bin("wtr").unwrap();
    c.current_dir(repo);
    c
}

#[cfg(unix)]
#[test]
fn copy_does_not_follow_destination_symlink_outside_worktree() {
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
    std::fs::remove_file(&copied).unwrap();
    let outside = repo.path().join(".outside-target.env");
    std::os::unix::fs::symlink(&outside, &copied).unwrap();

    wtr(repo.path())
        .args(["-n", "x", "--allow-dirty", "--", "true"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("refusing to overwrite"));

    assert!(!outside.exists(), "copy must not create the symlink target");
    assert!(
        std::fs::symlink_metadata(copied)
            .unwrap()
            .file_type()
            .is_symlink()
    );
}
