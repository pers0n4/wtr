//! Worktree resolution: path/branch/base derivation and reuse/safety policy.
//! Reuse/safety land in Phase 3.

use crate::identifier;
use std::path::{Path, PathBuf};

/// A resolved worktree to create and run in.
#[derive(Debug)]
pub struct Plan {
    /// Filesystem path of the worktree.
    pub path: PathBuf,
    /// Branch to create; `None` means a detached worktree.
    pub branch: Option<String>,
    /// Base ref for a newly created branch; `None` means current HEAD.
    pub base: Option<String>,
}

/// Derive the worktree path, branch, and base from the CLI inputs.
///
/// Branch policy: `--detached` forces detached; otherwise an explicit `--branch`
/// wins; otherwise a name yields `worktree/<name>`; with neither name nor branch
/// the worktree is detached.
pub fn resolve(
    cwd: &Path,
    name: Option<&str>,
    root: &Path,
    path: Option<PathBuf>,
    branch: Option<String>,
    base: Option<String>,
    detached: bool,
) -> Plan {
    let id = match name {
        Some(n) => n.to_string(),
        None => identifier::generate(),
    };

    let path = path.unwrap_or_else(|| cwd.join(root).join(&id));

    let branch = if detached {
        None
    } else if branch.is_some() {
        branch
    } else if name.is_some() {
        Some(format!("worktree/{id}"))
    } else {
        None
    };

    Plan { path, branch, base }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cwd() -> PathBuf {
        PathBuf::from("/repo")
    }

    #[test]
    fn name_derives_branch_and_default_path() {
        let p = resolve(
            &cwd(),
            Some("fix-login"),
            Path::new(".worktrees"),
            None,
            None,
            None,
            false,
        );
        assert_eq!(p.path, PathBuf::from("/repo/.worktrees/fix-login"));
        assert_eq!(p.branch.as_deref(), Some("worktree/fix-login"));
    }

    #[test]
    fn explicit_branch_wins_over_derived() {
        let p = resolve(
            &cwd(),
            Some("x"),
            Path::new(".worktrees"),
            None,
            Some("feature/x".to_string()),
            None,
            false,
        );
        assert_eq!(p.branch.as_deref(), Some("feature/x"));
    }

    #[test]
    fn detached_forces_none_branch_even_with_name() {
        let p = resolve(
            &cwd(),
            Some("x"),
            Path::new(".worktrees"),
            None,
            None,
            None,
            true,
        );
        assert_eq!(p.branch, None);
    }

    #[test]
    fn no_name_no_branch_is_detached() {
        let p = resolve(
            &cwd(),
            None,
            Path::new(".worktrees"),
            None,
            None,
            None,
            false,
        );
        assert_eq!(p.branch, None);
        assert!(p.path.starts_with("/repo/.worktrees/"));
    }

    #[test]
    fn path_override_and_base_pass_through() {
        let p = resolve(
            &cwd(),
            Some("x"),
            Path::new(".worktrees"),
            Some(PathBuf::from("/tmp/scratch")),
            None,
            Some("main".to_string()),
            false,
        );
        assert_eq!(p.path, PathBuf::from("/tmp/scratch"));
        assert_eq!(p.base.as_deref(), Some("main"));
    }
}
