//! `.wtr.toml` discovery and loading. Both fields are optional; a missing file
//! is not an error and yields an empty config.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;

/// Project configuration read from `<repo root>/.wtr.toml`.
#[derive(Debug, Default, Deserialize)]
pub struct Config {
    /// Paths/globs copied from the source worktree into each new worktree.
    #[serde(default)]
    pub copy: Vec<String>,
    /// Command run inside the new worktree after copy, before the launched command.
    #[serde(default)]
    pub setup: Option<String>,
}

/// Load `<repo_root>/.wtr.toml`. A missing file yields a default (empty) config.
pub fn load(repo_root: &Path) -> Result<Config> {
    let path = repo_root.join(".wtr.toml");
    match std::fs::read_to_string(&path) {
        Ok(s) => toml::from_str(&s).with_context(|| format!("failed to parse {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(anyhow::Error::new(e).context(format!("failed to read {}", path.display()))),
    }
}
