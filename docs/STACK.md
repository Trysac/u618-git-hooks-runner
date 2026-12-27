# Stack

## Used

| Tool | Why |
|---|---|
| Rust (edition 2024) | Library and binary. |
| Cargo | Build, test and dependency management. |
| `toml` | Parses `.git-hooks-runner.toml` into `toml::Value`. |
| `globset` | Compiles and matches command `glob` patterns. |
| `proptest` (dev) | Property tests in `tests/proptest.rs`. |
| `tempfile` (dev) | Temporary directories in tests. |
| `git` | Lists staged files with `git diff --cached` and resolves the hooks directory with `git rev-parse --git-path hooks`; integration tests create real repositories with `git init`. |

## Discarded

| Tool | Why not |
|---|---|
| A shell for `run` | The command line is tokenized in Rust and `{staged_files}` is passed as separate arguments; this avoids shell metacharacter issues. |
| TOML derive structs | The parser reads `toml::Value` manually to report table and key line numbers. |
| Downloading tools or stashing unstaged changes | These are outside the scope of this utility. |
