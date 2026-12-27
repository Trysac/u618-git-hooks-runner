# Project record

## Objective

Runs Git hooks from one TOML file, in parallel, only over staged files, and prints a clear report with the time of each command.

## Scope

In scope:

- TOML configuration parsing through `Config::parse`, with `hooks.<hook>.commands.<name>` and keys `run`, `glob`, `parallel`, `env`, `timeout_s` and `pass_files`; root and hook options `jobs`, `fail_fast` and `max_command_bytes`.
- Execution over staged files through `Runner`, including shell-less `{staged_files}` substitution, glob filtering, command-line chunking, parallel jobs, `fail_fast`, timeouts and `GIT_HOOKS_RUNNER_SKIP`.
- Hook installation and removal through `install` and `uninstall`, using the `# git-hooks-runner` marker.
- CLI `git-hooks-runner <run|install|uninstall> <hook> [--config <file>] [--hooks-dir <dir>]` with exit codes `0`, `1` and `2`.
- Public library API: `Config`, `ConfigError`, `Runner`, `Report`, `CommandReport`, `CommandStatus`, `install`, `uninstall`, `InstallError` and `cli::run`.

Out of scope:

- Downloading tools.
- Stashing unstaged changes.
- Server-side hooks.

## Timeline

| Date | Event                                                 |
| ---- | ----------------------------------------------------- |
| 2026 | Repository created from the factory utility template. |

## Effort metrics

Measured values only; a value that has not been measured stays "pending measurement".

| Metric                  | Value               |
| ----------------------- | ------------------- |
| Tokens (input / output) | 2793128 / 117727    |
| Hours (human)           | pending measurement |
| Cost (USD)              | 0.1586              |
