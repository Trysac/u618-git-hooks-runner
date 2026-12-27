# Use a TOML configuration with shell-less command execution

Status: accepted (generated, pending human review)

## Context

Git hooks traditionally use shell scripts, which are not versioned, run sequentially, and check all files. We want a versioned configuration and safe execution over only staged files.

## Decision

Implement a TOML-based configuration parsed manually from the `toml` crate's table with line-numbered errors. Commands are tokenized without shell invocation, and `{staged_files}` is substituted as separate arguments. Execution supports parallelism, timeouts, chunking and fail-fast.

## Consequences

The configuration is declarative and safe. Line numbers require a custom line index. No shell means users must express commands without shell features, which improves security and reproducibility.
