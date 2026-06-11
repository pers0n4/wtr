//! Worktree resolution: path/branch/base derivation and reuse/safety policy.
//! Phase 1 covers only the default path; branch/base/reuse land in Phase 2-3.

use std::path::{Path, PathBuf};

/// Default worktree path: `<cwd>/.worktrees/<identifier>`.
pub fn default_path(cwd: &Path, id: &str) -> PathBuf {
    cwd.join(".worktrees").join(id)
}
