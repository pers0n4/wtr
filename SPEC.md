# SPEC: wtr (Worktree Runner)

## Status
Accepted

## Date
2026-06-11

## References
- [ADR-001: Use Rust for the worktree runner](docs/decisions/ADR-001-rust-cli-stack.md)

This spec extends ADR-001. It adds a project config file (`serde` + `toml`),
which ADR-001 explicitly anticipated ("Configuration support can be added later
with `serde`, `toml`, and `directories`").

---

## 1. Objective

### What
A small, single-binary CLI launcher that prepares a git worktree from the
current repository and runs an arbitrary command inside it, passing the
command's argv through literally and exiting with the child's exit code.

### Why
Agent CLIs (`codex`, `claude`, `opencode`, etc.) each handle worktrees
differently or not at all. `wtr` provides **one consistent worktree policy** for
any command, independent of the tool being launched.

### Target users
Developers and agent-tooling users who run multiple isolated agent/dev sessions
against one repository and want predictable worktree paths, branches, and setup
without each tool reinventing it.

### v1 Scope
**Launcher core only.** The full launch lifecycle is in scope:

```
resolve identifier → resolve path → resolve branch → validate/reuse policy
  → git worktree add → copy configured files → run setup script → exec command
  → exit with child exit code
```

Management commands (`list`, `status`, `clean`) and `wtr tui` are **out of scope**
for v1 — see [Future](#future-out-of-scope-for-v1).

### Success criteria (acceptance)
1. `wtr -- codex` creates a detached worktree under `.worktrees/<project>-<id>` and runs `codex` inside it.
2. `wtr fix-login -- claude --permission-mode bypassPermissions` creates worktree `.worktrees/<project>-fix-login` on branch `worktree/fix-login`, then runs `claude` with `--permission-mode bypassPermissions` passed through **verbatim**.
3. `wtr` exits with the child command's exact exit code.
4. Argv after `--` is never reinterpreted, never passed through a shell.
5. A dirty existing target fails by default; `--allow-dirty` permits reuse
   without allowing configured copy steps to overwrite user changes.
6. If `.wtr.toml` declares `copy`/`setup`, files are copied and the setup script runs (in the new worktree) **before** the command; a failing setup aborts before the command runs.
7. Configured copy patterns never copy from registered/runtime worktree
   directories and never copy files outside the source repository.

---

## 2. Commands

### Invocation shape
```
wtr [worktree options] [name] -- <command> [args...]
```
Everything after the first `--` is the child command argv, preserved literally.

### Options

| Flag | Short | Arg | Default | Meaning |
|------|-------|-----|---------|---------|
| positional | | `[name]` | — | Shorthand logical identifier, equivalent to `--name <name>`. |
| `--name` | `-n` | `<name>` | — | Logical identifier; validated/sanitized for paths and derived Git refs. |
| `--root` | | `<dir>` | `.worktrees` | Parent directory for worktrees (relative to invocation cwd). |
| `--path` | | `<path>` | derived | Exact worktree path override. Stays separate from the identifier. |
| `--branch` | | `<ref>` | derived | Explicit branch name. Overrides the derived `worktree/<name>`. |
| `--base` | | `<ref>` | current `HEAD` | Base ref for a newly created branch. |
| `--detached` | | — | off | Force a detached worktree even when a name is present. |
| `--allow-dirty` | | — | off | Permit reuse of a dirty matching worktree. |
| `--copy` | | `<glob>` | — | Extra path/glob to copy into the new worktree (repeatable; adds to config). |
| `--no-copy` | | — | off | Skip all configured/flag copies. |
| `--setup` | | `<cmd>` | config | Override the post-create setup command. |
| `--no-setup` | | — | off | Skip the post-create setup script. |

### Identifier policy
- `[name]` or `--name` given → normalize, validate, and use as identifier.
  They are mutually exclusive. Names are
  rejected if they are empty after trimming, require rewriting, contain path
  separators, `..`, control chars, leading dots, leading/trailing whitespace, or
  any value that would make the derived `worktree/<name>` an invalid Git
  branch name.
- No `--name` → generate `<project>-<id>`, where `<project>` is the slugified
  basename of the repository root and `<id>` is the short key below
  (e.g. `wtr-0mq911v7nydf`). If the slug is empty, use just `<id>`.
- `<id>` is a fixed-width base36 millisecond timestamp plus a 3-char random
  suffix (12 chars). The padded timestamp prefix keeps lexicographic order
  equal to chronological order; the suffix only breaks same-millisecond ties.
- `<project>` slug: the repo-root basename, lowercased, with every character
  outside `[a-z0-9-]` replaced by `-`, then collapsed and trimmed of `-`.
  The project prefix is contextual only; sorting is still governed by `<id>`,
  which follows the prefix.

### Path policy
- No `--name`: `<invocation cwd>/<root>/<project>-<id>` when the repository
  basename has a usable slug, otherwise `<invocation cwd>/<root>/<id>`.
- With `--name`: `<invocation cwd>/<root>/<project>-<name>` when the repository
  basename has a usable slug, otherwise `<invocation cwd>/<root>/<name>`.
- `--path` overrides the full path; name/identifier is still used for branch naming.

### Branch policy
- `--name` present, no `--detached` → create/reuse branch `worktree/<name>`.
- `--branch <ref>` → use that branch after validating it as a local branch ref.
- No name and no branch → **detached** worktree.
- `--detached` → force detached even with a name.
- New branches are created from `--base` (default current `HEAD`).

### Reuse and safety policy (brief, unchanged)
- Reuse an existing **registered** worktree only if it matches the requested target.
- Fail on a dirty existing worktree by default; `--allow-dirty` overrides.
- Even with `--allow-dirty`, preparation must preserve user changes: copy steps
  fail closed instead of overwriting an existing destination file with different
  contents.
- Fail if the target path exists but is not a matching git worktree.
- Never remove worktrees implicitly. Preserve unrelated user work.

### Lifecycle (ordered, fail-closed)
1. Resolve identifier, path, branch, base.
2. Validate target against reuse/safety policy (abort on violation).
3. `git worktree add` (with branch/base/detached as resolved).
4. Copy configured `copy` entries (+ `--copy`) from the **source** worktree into the new worktree. Skipped by `--no-copy`. Copy matching excludes registered worktrees and runtime worktree roots (including the target path), rejects symlink/`..` escapes outside the repository, and fails rather than overwriting a different destination file.
5. Run the setup command via `sh -c` with `current_dir` = new worktree, inheriting env. Skipped by `--no-setup`. **Non-zero exit aborts before the command runs.**
6. Run the command with `current_dir` = new worktree, argv passed literally. On
   Unix, `wtr` must `exec` the command so the child replaces the `wtr` process
   instead of running underneath a waiting `wtr` parent. On non-Unix platforms,
   use the closest `Command::status` equivalent and mirror the child's exit
   code.
7. Exit with the child's exit code. On Unix this happens because the process has
   become the child command; if `exec` itself fails, `wtr` reports the launch
   failure using the documented launcher exit codes.

### Config file: `.wtr.toml`
Discovered at the git repository root of the invocation cwd. All fields optional.
```toml
# Files/globs copied from the source worktree into each new worktree.
copy = [".env", ".env.local", "config/secrets.local.yml"]

# Shell command run inside the new worktree after copy, before the launched
# command (via `sh -c`, so pipes, `&&`, redirection, and $VARS work).
setup = "pnpm install && cp .env.example .env"
```
Missing file → no copy, no setup. Flags layer on top: `--copy` appends to
`copy`; `--setup` replaces `setup`; `--no-copy`/`--no-setup` disable each.

**Trust.** `setup` runs a command and `copy` reads files, both directed by a
file that lives in the repository. Running `wtr` in a repository therefore
executes that repository's `setup` command — like a `Makefile` or an npm
`postinstall`. v1 has no trust gate (unlike `direnv allow` / `mise trust`), so
only run `wtr` in repositories you trust, or pass `--no-setup`/`--no-copy`.
`copy` matches are confined to ordinary source-repository files: a pattern
resolving outside the repository (via `..` or a symlink) is rejected, and matches
inside registered/runtime worktrees are ignored or rejected so worktree contents
are not recursively copied into new worktrees. A trust mechanism is a candidate
for a later version.

### Exit codes
Following the `env`/`timeout` launcher convention, so a child's code is never
confused with wtr's own failure:
- A launched child's exit code is propagated exactly. On Unix, the launched
  command replaces the `wtr` process with `exec`, so signal/exit handling is the
  operating system's normal handling for that command. On non-Unix platforms,
  `wtr` waits for the child and mirrors its exit status.
- `125` — wtr failed around launch (usage, git failure, dirty target, invalid
  name, failed copy, non-zero setup). Setup/copy failures never run the child.
- `126` — the child command was found but is not executable.
- `127` — the child command could not be found.

---

## 3. Project Structure

```
wtr/
├── Cargo.toml
├── SPEC.md
├── README.md                  # user-facing usage and install guide
├── docs/
│   ├── README.md
│   └── decisions/ADR-001-rust-cli-stack.md
├── src/
│   ├── main.rs                # entry: parse → dispatch → map error → exit code
│   ├── cli.rs                 # clap derive structs + argv-after-`--` capture
│   ├── config.rs              # .wtr.toml discovery + load (serde/toml)
│   ├── identifier.rs          # name validation/sanitization + short id generation
│   ├── worktree.rs            # path/branch/base resolution + reuse/dirty policy
│   ├── git.rs                 # thin wrapper over the installed `git` CLI
│   ├── prepare.rs             # copy files + run setup script
│   ├── run.rs                 # lifecycle orchestration + child exec
│   └── error.rs               # thiserror error types
└── tests/
    ├── launch.rs              # core launch + argv passthrough + exit code
    ├── branch.rs              # name/short-id/path/branch/base policy
    ├── exit_codes.rs          # child and wtr exit-code policy
    ├── reuse.rs               # reuse/dirty/non-worktree-path policy
    └── prepare.rs             # copy + setup script behavior
```

- Keep all git execution behind `git.rs` so an alternate backend (e.g. `git2`)
  could be evaluated later (ADR-001 consequence).
- `Cargo.toml` deps extend ADR-001 with `serde` (derive) + `toml` for config.

---

## 4. Code Style

- **Argv is sacred.** Child command is a literal `Vec<OsString>`, never a shell
  string, never reconstructed. Use `clap`'s trailing-vararg capture.
- **Explicit process control.** `std::process::Command` with explicit
  `current_dir` for every git call and the child. On Unix, launch the child with
  `CommandExt::exec` so terminal/process detectors see the real command (for
  example `codex`) rather than `wtr`. No implicit cwd.
- **Git through the CLI.** Shell out to the installed `git`; no libgit2 in v1.
- **Errors:** `thiserror` typed errors in library modules; `anyhow` only at the
  `main.rs` boundary for context + exit-code mapping. No `unwrap`/`expect` on
  fallible runtime paths.
- **Fail closed.** On any ambiguity (dirty, path-exists-not-worktree, failed
  copy/setup), abort before launching the child.
- **Paths stay path-shaped.** Prefer `Path`/`PathBuf`/`OsStr`/`OsString` at
  filesystem and process boundaries. UTF-8-only conversion is allowed only when
  a dependency requires it and the resulting limitation is handled as a normal
  `wtr` error, not a panic.
- Standard `rustfmt` + `clippy` clean. Match Rust idioms; keep modules small and
  single-purpose. No speculative abstraction beyond the listed modules.

---

## 5. Testing Strategy

Integration-first, against **real** temporary git repositories (`assert_fs` /
`tempfile`), driving the built binary (`assert_cmd`) and asserting on output
(`predicates`) and on actual `git worktree list` state.

### Must-cover matrix
- **Argv passthrough:** child args that look like flags survive verbatim
  (e.g. `wtr -n x -- claude --permission-mode bypassPermissions`).
- **Process identity:** on Unix, the launched command replaces `wtr`, so a
  child shell or agent is not parented by a still-running `wtr` process.
- **Exit code:** child exit `0`, `1`, and an arbitrary non-zero are propagated exactly.
- **Identifier:** `--name` normalization/validation rejects `/`, `..`, control
  chars, leading dots, leading/trailing whitespace, and names that would derive
  an invalid Git branch ref; when no name, `<project>-<id>` is generated from
  the slugified repo-root basename plus the short id; the slug strips unsafe
  chars; the `<id>` portion is fixed-length and sorts lexicographically by
  creation time.
- **Path/branch:** unnamed default `.worktrees/<project>-<id>`; named default
  `.worktrees/<project>-<name>`; `--root`; `--path` override; derived
  `worktree/<name>` branch; `--branch`; `--base`; `--detached` (incl. forcing
  detached with a name present); invalid explicit branch refs fail before
  `git worktree add`.
- **Reuse/safety:** reuse a matching worktree; dirty target fails; `--allow-dirty` reuses without permitting copy overwrite of changed destination files; path-exists-but-not-a-worktree fails.
- **Prepare:** `copy` entries land in the new worktree; `--copy` appends; `--no-copy` skips; copy rejects outside-repo escapes, excludes registered/runtime worktree directories, and refuses conflicting destination overwrites; setup script runs with cwd = new worktree; **failing setup aborts and the child never runs**; `--no-setup` skips.
- **Runtime failures:** system-clock errors, non-UTF-8/path conversion limits,
  non-executable child commands, and missing child commands are covered and map
  to the documented exit-code policy.

### Verification gate
A change is done only when: `cargo test` green, `cargo clippy` clean,
`cargo fmt --check` clean, and the acceptance criteria in §1 demonstrably pass.

---

## 6. Boundaries

### Always
- Pass child argv through literally; use Unix process replacement for launch,
  never a shell.
- Set `current_dir` explicitly for git calls and the child.
- Use the installed `git` CLI (honor user config, hooks, credentials).
- Fail closed on dirty / conflicting / non-worktree targets.
- Propagate the child's exit code exactly.
- Validate and sanitize `--name` before using it in a path or branch; validate
  explicit and derived branch refs before invoking `git worktree add`.
- Run copy + setup **before** the child; abort the launch if either fails.
- Confine `copy` matches to source-repository files; reject any that resolve
  outside it, exclude registered/runtime worktree directories, and fail before
  overwriting a different existing destination file.

### Ask first
- Removing or cleaning any worktree (no implicit removal in v1; cleanup deferred).
- Overwriting a path that exists and is not a matching git worktree.
- Any behavior that overwrites existing files in a reused worktree.
- Any `--force`-style git operation.

### Never
- Reconstruct the child command through a shell string.
- Reimplement git worktree internals (no libgit2 in v1).
- Remove or mutate unrelated user work, or the source worktree's tree/index
  (beyond creating the new worktree/branch).
- Copy files outside the configured `copy` list + `--copy` flags.
- Copy files from sibling/runtime worktree directories into a new worktree.
- Overwrite dirty or user-created files during copy without an explicit future
  force contract.
- Be specific to Codex, Claude, or any single agent tool.

---

## Future (out of scope for v1)
- `wtr list` / `wtr list --json`, `wtr status`, `wtr clean`.
- `--remove-on-exit` (remove only a clean worktree created by this invocation).
- `wtr tui` (Ratatui dashboard) after `list`/`status`/`clean` data contracts stabilize.
- `git2` backend evaluation behind the `git.rs` wrapper.
- Global/user config via `directories`.
