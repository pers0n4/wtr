//! Worktree resolution: path/branch/base derivation and reuse/safety policy.

use crate::identifier;
use anyhow::Result;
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

/// The worktree-shaping inputs for [`resolve`], mirroring the CLI options.
pub struct Request<'a> {
    /// User-supplied name, already validated.
    pub name: Option<&'a str>,
    /// Repository-root basename, used to prefix a generated identifier.
    pub project: Option<&'a str>,
    /// Parent directory for the generated path.
    pub root: &'a Path,
    /// Exact path override.
    pub path: Option<PathBuf>,
    /// Explicit branch override.
    pub branch: Option<String>,
    /// Base ref for a new branch.
    pub base: Option<String>,
    /// Force a detached worktree.
    pub detached: bool,
}

/// Derive the worktree path, branch, and base from the request.
///
/// Branch policy: `detached` forces detached; otherwise an explicit `branch`
/// wins; otherwise a name yields `worktree/<name>`; with neither name nor branch
/// the worktree is detached.
pub fn resolve(cwd: &Path, req: Request) -> Result<Plan> {
    let Request {
        name,
        project,
        root,
        path,
        branch,
        base,
        detached,
    } = req;

    let path_id = match name {
        Some(n) => named_id(project, n),
        None => generated_id(project)?,
    };

    let path = path.unwrap_or_else(|| cwd.join(root).join(&path_id));

    let branch = if detached {
        None
    } else if branch.is_some() {
        branch
    } else {
        name.map(|n| format!("worktree/{n}"))
    };

    Ok(Plan { path, branch, base })
}

/// Build a generated identifier `<project>-<id>`, falling back to just `<id>`
/// when the project name has no usable slug.
fn generated_id(project: Option<&str>) -> Result<String> {
    let id = identifier::generate()?;
    Ok(named_id(project, &id))
}

fn named_id(project: Option<&str>, name: &str) -> String {
    match project.map(identifier::slug).filter(|s| !s.is_empty()) {
        Some(prefix) => format!("{prefix}-{name}"),
        None => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req<'a>(name: Option<&'a str>) -> Request<'a> {
        Request {
            name,
            project: None,
            root: Path::new(".worktrees"),
            path: None,
            branch: None,
            base: None,
            detached: false,
        }
    }

    #[test]
    fn generated_id_prefixes_project_slug() {
        let id = generated_id(Some("My Proj")).unwrap();
        assert!(id.starts_with("my-proj-"), "got {id}");
        assert_eq!(id.strip_prefix("my-proj-").unwrap().len(), 12);
    }

    #[test]
    fn generated_id_without_usable_project_is_bare() {
        assert_eq!(generated_id(Some("...")).unwrap().len(), 12);
        assert_eq!(generated_id(None).unwrap().len(), 12);
    }

    #[test]
    fn name_derives_branch_and_default_path() {
        let p = resolve(
            Path::new("/repo"),
            Request {
                project: Some("my-repo"),
                ..req(Some("fix-login"))
            },
        )
        .unwrap();
        assert_eq!(p.path, PathBuf::from("/repo/.worktrees/my-repo-fix-login"));
        assert_eq!(p.branch.as_deref(), Some("worktree/fix-login"));
    }

    #[test]
    fn explicit_branch_wins_over_derived() {
        let p = resolve(
            Path::new("/repo"),
            Request {
                branch: Some("feature/x".to_string()),
                ..req(Some("x"))
            },
        )
        .unwrap();
        assert_eq!(p.branch.as_deref(), Some("feature/x"));
    }

    #[test]
    fn detached_forces_none_branch_even_with_name() {
        let p = resolve(
            Path::new("/repo"),
            Request {
                detached: true,
                ..req(Some("x"))
            },
        )
        .unwrap();
        assert_eq!(p.branch, None);
    }

    #[test]
    fn no_name_no_branch_is_detached() {
        let p = resolve(Path::new("/repo"), req(None)).unwrap();
        assert_eq!(p.branch, None);
        assert!(p.path.starts_with("/repo/.worktrees/"));
    }

    #[test]
    fn path_override_and_base_pass_through() {
        let p = resolve(
            Path::new("/repo"),
            Request {
                path: Some(PathBuf::from("/tmp/scratch")),
                base: Some("main".to_string()),
                ..req(Some("x"))
            },
        )
        .unwrap();
        assert_eq!(p.path, PathBuf::from("/tmp/scratch"));
        assert_eq!(p.base.as_deref(), Some("main"));
    }
}
