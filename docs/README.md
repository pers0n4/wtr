# wtr

`wtr` ("Worktree Runner") is a small command-line launcher that prepares a git
worktree and runs any command inside it. It is meant for agent and developer
tools such as Codex, Claude, or other CLIs whose own worktree handling differs
or is absent.

## Why

`gajae-code` and `oh-my-codex` each consume their own worktree flags before
launching the underlying agent, using tool-specific path conventions,
detached-worktree rules, and branch naming policies. `wtr` is a small
**separate** launcher that provides one consistent worktree policy for any
command — short binary name, explicit git-worktree purpose.

## Goal

A CLI that:

- prepares a git worktree from the current repository,
- chooses a predictable worktree path and optional branch,
- runs an arbitrary command inside that worktree,
- passes command arguments through without interpreting them, and
- exits with the child command's exit code.

## Non-Goals

- Replacing git.
- Reimplementing git worktree internals with libgit2 (first version).
- An interactive terminal dashboard (first version).
- Being specific to Codex, Claude, or any single agent tool.

## Documents

- [SPEC.md](../SPEC.md) — single source of truth for behavior: command surface,
  path/identifier/branch/reuse policy, config file, and launch lifecycle.
- [ADR-001](decisions/ADR-001-rust-cli-stack.md) — records the implementation
  stack decision (Rust, `clap`, `std::process::Command`, native `git` CLI).
- [../tasks/plan.md](../tasks/plan.md) — phased implementation plan and
  dependency graph.
