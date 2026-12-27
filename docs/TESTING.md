# Testing

## Running

```sh
cargo test
```

The tests use no network and no remote services. Repository tests create a real repository with `git init` inside a temporary directory and set `GIT_AUTHOR_NAME`, `GIT_AUTHOR_EMAIL`, `GIT_COMMITTER_NAME` and `GIT_COMMITTER_EMAIL` to local test values through environment variables.

## Policy

- Tests exercise the public API: `Config::parse`, `Runner::new`, `Runner::run`, `install`, `uninstall`, and the CLI binary through `CARGO_BIN_EXE_trysac-git-hooks-runner`.
- Error cases assert the `ConfigError` or `InstallError` variant and, where tested, the reported table, key and line number.
- Property tests in `tests/proptest.rs` check round trips for `run`, `env` and `max_command_bytes`.
- The example in the `Config::parse` documentation is compiled as a doc test.
- Tests are deterministic and do not depend on network access or remote services.

## Tiers

There is one test tier: `cargo test` runs unit, integration, property and doc tests. No external tool or download is required.

## Layout

- `src/runner.rs` — private unit tests `placeholder_becomes_separate_arguments` and `chunks_stay_under_limit`.
- `tests/config.rs` — valid parsing, defaults, invalid documents, invalid command and root values, unknown keys, missing keys and line numbers.
- `tests/runner.rs` — placeholder splitting, glob skip, long file list chunking, timeout, `fail_fast`, skip list, unknown hook and related runner behavior.
- `tests/install.rs` — foreign hook is refused, installed marker is written, `uninstall` removes only marked files and is a no-op for unmarked files.
- `tests/cli.rs` — exit codes `0`, `1` and `2`, help and unknown commands, missing arguments, `GIT_HOOKS_RUNNER_SKIP`, and install/uninstall through the CLI.
- `tests/integration_git.rs` — real `git init` repository, hook installation, staged file and a failing `git commit` when the configured command exits non-zero.
- `tests/proptest.rs` — property tests for configuration parsing round trips.

There is no `tests/fixtures/` directory in this repository.
