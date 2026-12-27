# git-hooks-runner

Runs Git hooks from one TOML file, in parallel, only over staged files, and prints a clear report with the time of each command.

Shell scripts in `.git/hooks` are not versioned, run one after another and check the whole repository for a one-line commit. `git-hooks-runner` reads `.git-hooks-runner.toml`, filters commands by staged files, executes them without a shell, and installs versioned hook scripts that call the runner.

## Installation

The package is not published to a registry. Install from the repository:

```
cargo install --git https://github.com/Trysac/u618-git-hooks-runner
```

The hook scripts written by `install` call `trysac-git-hooks-runner`, the binary that `cargo install` puts on `PATH`. The integration tests start the built test binary target `trysac-git-hooks-runner` through `CARGO_BIN_EXE_trysac-git-hooks-runner`.

## Configuration

Create `.git-hooks-runner.toml` in the repository root. The CLI reads `--config <file>` or defaults to `.git-hooks-runner.toml`:

```toml
max_command_bytes = 24000
jobs = 1
fail_fast = false

[hooks.pre-commit.commands.lint]
run = "cargo fmt -- --check {staged_files}"
glob = "*.rs"
parallel = false
pass_files = true
timeout_s = 10

[hooks.pre-commit.commands.lint.env]
RUST_BACKTRACE = "1"
```

Root keys: `hooks` (required), `jobs` (default `1`), `fail_fast` (default `false`), `max_command_bytes` (default `24000`). Hook keys: `commands` (required), `jobs`, `fail_fast`. Command keys: `run` (required), `glob`, `parallel` (default `false`), `env`, `timeout_s` (positive integer seconds), `pass_files` (default `true`). Unknown keys return `ConfigError::UnknownKey` with a 1-based line number where available.

`run` is parsed into arguments without a shell. The placeholder `{staged_files}` becomes separate arguments, so a staged file named `a b;c.txt` arrives as one argument. Long file lists are split into chunks whose token-length estimate stays near `max_command_bytes`; a single path longer than the limit still forms its own chunk. A command with `glob` matching no staged file is reported as `Skipped` and is not started. `GIT_HOOKS_RUNNER_SKIP=lint,test` skips commands by name and the report says so.

## Usage

Install the `pre-commit` hook:

```
trysac-git-hooks-runner install pre-commit
```

This writes the hook into the directory from `git rev-parse --git-path hooks`, or into `--hooks-dir <dir>`. The file contains `# git-hooks-runner` and `exec trysac-git-hooks-runner run pre-commit "$@"`. An existing hook file without the marker is left untouched and `install` returns `InstallError::ForeignHook`.

Run the hook manually:

```
trysac-git-hooks-runner run pre-commit
trysac-git-hooks-runner run pre-commit --config path/to/file.toml
```

Remove a hook installed by this tool:

```
trysac-git-hooks-runner uninstall pre-commit
```

`uninstall` removes only files containing the `# git-hooks-runner` marker. If the file does not exist or lacks the marker, it is left untouched.

Library usage:

```rust
use std::collections::HashSet;
use std::path::PathBuf;
use git_hooks_runner::{Config, Runner};

fn main() {
    let config = Config::parse("[hooks.pre-commit.commands.lint]\nrun = \"echo {staged_files}\"\n").unwrap();
    let report = Runner::new(config).run("pre-commit", &[PathBuf::from("src/lib.rs")], &HashSet::new()).unwrap();
    println!("{}", report.commands.len());
}
```

The public API also exports `ConfigError`, `Report`, `CommandReport`, `CommandStatus`, `install`, `uninstall`, `InstallError`, and `cli::run(args, stdin, stdout, stderr) -> i32`.

Exit codes: `0` when all commands are `Passed` or `Skipped`; `1` when any command failed, timed out or was not run; `2` for configuration or usage errors. `install` and `uninstall` also exit `1` when their operation fails.

Security notes: [docs/SECURITY.md](docs/SECURITY.md).

## How to verify

Run the test suite:

```
cargo test
```

The tests use no network and no remote services. Tests that need a repository create one with `git init` in a temporary directory and set local author and committer values through environment variables.
