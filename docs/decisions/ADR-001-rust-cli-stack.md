# ADR-001: Use Rust For The Worktree Runner

## Status
Accepted

## Date
2026-06-11

## Context

`wtr` needs to prepare a git worktree and then run an arbitrary command inside
that worktree. The most important requirements are:

- exact passthrough of command argv after `--`,
- reliable cwd control for the child process,
- low startup overhead,
- easy installation as a single binary,
- good cross-platform behavior,
- direct and observable interaction with the user's installed `git`, and
- a small dependency surface for the first version.

The tool is intended to run commands such as:

```bash
wtr -n fix-login -- codex
wtr -n fix-login -- claude --permission-mode bypassPermissions
```

## Decision

Implement `wtr` in Rust.

Use the following initial stack:

```toml
[dependencies]
clap = { version = "4", features = ["derive"] }
anyhow = "1"
thiserror = "2"
rand = "0.10"

[dev-dependencies]
assert_cmd = "2"
assert_fs = "1"
predicates = "3"
tempfile = "3"
```

Use `std::process::Command` for both git invocations and child command
execution. Run git through the installed `git` CLI rather than using `git2` in
the first version.

## Rationale

Rust gives the project a fast, portable single-binary distribution model while
keeping process execution explicit and type checked.

`clap` is the default CLI parser because it provides robust help, validation,
and support for trailing command arguments. The child command must remain a
literal argv vector rather than being reconstructed through a shell string.

`std::process::Command` is preferred over higher-level command helpers because
`wtr` is primarily a launcher. It needs exact argv preservation and explicit
`current_dir` handling more than shell-like scripting convenience.

The first version should call the installed `git` executable. This keeps
behavior aligned with the user's git configuration, credentials, hooks, and
platform-specific git behavior. It also avoids introducing libgit2 differences
before there is evidence they are needed.

Generated identifiers are short custom base36 keys (a fixed-width millisecond
timestamp plus a `rand`-sourced suffix) rather than ULIDs. They keep the
time-sortable, path-friendly properties ULID offered, but at 12 characters
instead of 26 — worktree directory names are repeated on the CLI, so length
matters and the collision scope is just one repository.

## Alternatives Considered

### Go

Go is a strong alternative. It also produces simple single binaries and has
clear process execution through `os/exec`.

Rejected for now because Rust gives tighter control over path and process types,
and the expected implementation surface is small enough that Rust's extra
strictness is useful rather than costly.

### TypeScript Or Bun

TypeScript or Bun would make fast iteration easy and would resemble nearby
agent-tooling codebases.

Rejected for the first version because long-term single-binary distribution and
runtime independence are clearer with Rust.

### `git2`

`git2` provides libgit2 bindings and supports worktree concepts.

Rejected for the first version because `wtr` should behave like the user's
installed git. Native git CLI behavior around worktrees, config, credentials,
hooks, and edge cases is the compatibility target.

### Ratatui

Ratatui is useful for building terminal dashboards and interactive management
views.

Deferred because the first version is a non-interactive launcher. A future
`wtr tui` command may use Ratatui after `list`, `status`, and `clean` have
stable data contracts.

## Consequences

- The first version can be distributed as a small native binary.
- Integration tests should create real temporary git repositories and inspect
  actual `git worktree` state.
- The code should keep git execution behind a small internal wrapper so `git2`
  or alternate backends could be evaluated later.
- Configuration support can be added later with `serde`, `toml`, and
  `directories` if CLI flags and environment variables are not enough.

