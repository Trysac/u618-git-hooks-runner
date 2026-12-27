# Security notes

## Threat model

`git-hooks-runner` is a local developer tool. It reads a TOML configuration and executes the commands in it, so the configuration and hook commands are trusted input: running a hook is equivalent to running those commands with the user's privileges.

Defended:

- No shell is used to parse `run` or to pass staged files. `parse_command_line` splits the command into arguments, and `{staged_files}` is inserted as separate arguments, so a staged filename such as `a b;c.txt` is not interpreted by a shell.
- Configuration is validated with `toml` and `globset`. Unknown keys, wrong types, missing `hooks`, `commands` or `run`, invalid globs and non-positive `timeout_s` return `ConfigError` with table, key and line information where available.
- `install` refuses to overwrite an existing hook file that does not contain the marker `# git-hooks-runner` and returns `InstallError::ForeignHook`.
- `uninstall` removes only files containing the marker; unmarked files are left untouched.
- Commands run with stdout and stderr captured. A command that exceeds `timeout_s` is killed and reported as `TimedOut`.
- `GIT_HOOKS_RUNNER_SKIP` skips named commands without starting them.
- File lists are split into chunks under `max_command_bytes` (default `24000`) using string lengths plus one byte per token, to avoid overlong command lines.
- The test suite uses no network and no remote service.

Not defended:

- The configuration file and command lines are not sandboxed, signed or privilege-separated. Anyone who can edit `.git-hooks-runner.toml` can run arbitrary programs as the user invoking the hook.
- Child processes inherit the parent environment, plus any `env` entries from the command; no environment filtering is performed.
- A timeout kills the direct child process. Processes spawned by that child are not tracked or killed.
- `max_command_bytes` is an estimate, not an OS enforcement: a single path longer than the limit is still placed in a chunk, and the estimate does not include environment size or other OS-specific overhead.
- The marker check is a substring test. Any existing hook file that contains `# git-hooks-runner` is treated as managed and may be overwritten by `install` or removed by `uninstall`.
- `git` is located through `PATH` when listing staged files or discovering the hooks directory; the generated hook script also invokes `git-hooks-runner` through `PATH`.
- Command output is printed as-is. The tool does not redact secrets or sanitize terminal control sequences.
- Server-side hooks, stashing unstaged changes and downloading tools are not implemented.

## Publishing

Releases are git tags. Publishing to a registry requires a registry token that is not stored in the repository.

To report a vulnerability, see [SECURITY.md](../SECURITY.md).
