# Architecture

`git-hooks-runner` is a Rust library and binary that executes Git hooks from one TOML configuration file.

## Components

- **`config`** — `Config::parse` reads a `toml::Value` table and validates root, hook and command keys. Unknown keys, wrong value types, missing `hooks`, `commands` or `run`, invalid globs and non-positive `timeout_s` return `ConfigError::{Parse, UnknownKey, InvalidValue, MissingKey}`. A small `LineIndex` scans table headers and key lines so errors can report a 1-based line number. Defaults are `jobs = 1`, `fail_fast = false`, `max_command_bytes = 24_000`, `parallel = false` and `pass_files = true`.
- **`runner`** — `Runner::run` receives a hook name, staged files and a skip set. It skips names in the skip set, skips commands whose `glob` matches no staged file, splits the matching file list into command-line chunks, runs non-parallel commands in declaration order and `parallel = true` commands in threads up to the effective `jobs` limit, enforces `timeout_s`, and stops launching later commands when `fail_fast` is active. `{staged_files}` is inserted as separate arguments; no shell is spawned.
- **`install`** — `install` writes a `#!/bin/sh` hook containing `# git-hooks-runner` and `exec git-hooks-runner run <hook> "$@"`, sets mode `0755` on Unix, and returns `InstallError::ForeignHook` when an existing file does not contain the marker. `uninstall` removes only files containing the marker. Without an explicit hooks directory, both use `git rev-parse --git-path hooks`.
- **`cli`** — `cli::run(args, stdin, stdout, stderr) -> i32` handles `run`, `install`, `uninstall`, `--help` and `-h`. `run` reads `--config` (default `.git-hooks-runner.toml`), lists staged files with `git diff --cached --name-only --diff-filter=ACMR`, reads `GIT_HOOKS_RUNNER_SKIP`, runs `Runner` and prints `Hook: <name>` followed by each command's status, duration and output. Exit code `0` means all commands are `Passed` or `Skipped`, `1` means any other status, and `2` means a configuration or usage error.

## Design decisions

- **No shell** — `parse_command_line` handles quotes, whitespace and backslash escapes itself, and `{staged_files}` becomes separate arguments. Filenames with spaces or shell metacharacters are not interpreted by a shell.
- **Declaration order and parallel jobs** — commands are launched in declaration order. `parallel = true` commands run in threads, at most `jobs` pending, while other commands run synchronously. The report is assembled in declaration order.
- **Chunking** — `build_command_chunks` estimates command-line bytes from token lengths plus one byte per token and splits the staged file list so each invocation stays near `max_command_bytes`. The estimate is not an OS-enforced limit.
- **Line-numbered configuration errors** — the parser reads `toml::Value` manually instead of using derived structs, retaining a `LineIndex` for unknown, missing and invalid keys.
- **Marker-based hook ownership** — hook files are treated as managed only when they contain `# git-hooks-runner`.
