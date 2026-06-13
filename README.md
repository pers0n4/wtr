# wtr — Worktree Runner

`wtr` prepares a git worktree and runs any command inside it, passing the
command's arguments through untouched and exiting with its exit code. It gives
agent and developer tools (Codex, Claude, opencode, …) one consistent worktree
policy instead of each reinventing its own.

```bash
wtr -- codex
wtr fix-auth -- claude --permission-mode bypassPermissions
wtr --root .. --branch feature/search -- codex
wtr --detached -- opencode
```

Everything after `--` belongs to the child command and is preserved literally.

## Demo

A `.wtr.toml` declaring what to bring into each worktree:

```toml
copy = [".env"]
setup = "git branch --show-current"
```

Running `wtr` against it — a detached worktree (project-prefixed id), a named
run on its own `worktree/<name>` branch, `copy` + `setup` priming the worktree,
and the child's exit code passing straight through:

![wtr preparing git worktrees and running commands inside them](docs/demo.gif)

The full sequence, including `--root`/`--branch`/`--path`, as a still:

![wtr demo final state](docs/demo.png)

## Install

### Prerequisites

- **Git** — `wtr` drives your installed `git` directly.
- **Rust toolchain** — edition 2024 (Rust ≥ 1.85).

### Build from source

```bash
git clone <repo-url> && cd wtr
mise install            # pinned Rust toolchain + git-hook tools (optional)
cargo build --release   # binary at target/release/wtr
```

### Install the binary

```bash
# from a local checkout:
cargo install --path .

# or straight from git:
cargo install --git <repo-url>
```

`cargo install` drops `wtr` into `~/.cargo/bin`; make sure that is on your `PATH`.
Run `wtr --help` to confirm the install.

## Usage

```
wtr [options] [name] -- <command> [args...]
```

| Option | Description |
|--------|-------------|
| `[name]`, `-n, --name <name>` | Logical name; used for the `{project}-{name}` directory and `worktree/<name>` branch. |
| `--root <dir>` | Parent directory for the worktree (default `.worktrees`). |
| `--path <path>` | Exact worktree path, overriding the derived path. |
| `--branch <ref>` | Branch to create, overriding the derived `worktree/<name>`. |
| `--base <ref>` | Base ref for a new branch (default current `HEAD`). |
| `--detached` | Force a detached worktree even with a name. |
| `--allow-dirty` | Reuse a matching worktree that has uncommitted changes. |
| `--copy <glob>` | Extra path/glob to copy into the worktree (repeatable). |
| `--no-copy` | Skip all configured and flag copies. |
| `--setup <cmd>` | Override the post-create setup command. |
| `--no-setup` | Skip the post-create setup command. |

### Identifier and branch

- With `[name]` or `--name`, the worktree is `.worktrees/<project>-<name>` on
  branch `worktree/<name>`.
- Without `--name`, the identifier is `<project>-<id>` (the repository's slugified
  basename plus a short time-sortable key, e.g. `wtr-0mq911v7nydf`), and the
  worktree is detached.
- `--branch` overrides the branch; `--detached` forces detached; `--base` chooses
  what a new branch is created from.

### Reuse and safety

- A matching, clean worktree is reused. A dirty one fails unless `--allow-dirty`.
- A path that exists but is not a matching worktree fails. Worktrees are never
  removed implicitly.

## Configuration: `.wtr.toml`

Optional, read from the repository root. Both fields are optional.

```toml
# Files/globs copied from the main worktree into each new worktree.
copy = [".env", ".env.local"]

# Command run inside the new worktree after copy, before the launched command.
setup = "scripts/wtr-setup.sh"
```

Lifecycle: **create/reuse → copy → setup → run**. The setup command runs via
`sh -c` with the new worktree as its working directory (so pipes, `&&`,
redirection, and `$VARS` work); a failing copy or setup aborts before the
command runs.

> **Trust.** `setup` and `copy` are driven by `.wtr.toml` inside the repository,
> so running `wtr` there executes that repo's setup command — much like a
> `Makefile` or npm `postinstall`. There is no trust gate yet, so only run `wtr`
> in repositories you trust, or pass `--no-setup`/`--no-copy`. `copy` cannot
> reach files outside the repository (`..`/symlink escapes are rejected), and
> worktree runtime directories are not valid copy sources.

## Exit codes

Following the `env`/`timeout` convention:

- the child's exit code is propagated exactly (`128 + signo` on signal death);
- `125` — wtr failed around launch (git error, dirty target, bad name, setup failure);
- `126` — the child was found but is not executable;
- `127` — the child could not be found.

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at
your option. Unless you explicitly state otherwise, any contribution
intentionally submitted for inclusion in this project, as defined in the
Apache-2.0 license, shall be dual licensed as above, without any additional
terms or conditions.
