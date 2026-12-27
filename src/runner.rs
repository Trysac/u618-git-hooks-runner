use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::CommandSpec;
use crate::config::Config;

/// The outcome of a single command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandStatus {
    /// Command exited successfully.
    Passed,
    /// Command failed with a non-zero exit code.
    Failed {
        /// Exit code, if known.
        code: Option<i32>,
    },
    /// Command exceeded its timeout and was killed.
    TimedOut,
    /// Command did not run because it was skipped.
    Skipped {
        /// Human-readable reason.
        reason: String,
    },
    /// Command was not started because `fail_fast` stopped it.
    NotRun,
}

/// Report for one command (possibly run multiple times due to chunking).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandReport {
    /// Command name from the configuration.
    pub name: String,
    /// Overall status.
    pub status: CommandStatus,
    /// Combined standard output and standard error.
    pub output: Vec<u8>,
    /// Total wall-clock duration in milliseconds.
    pub duration_ms: u64,
    /// How many times the command was executed (for chunked file lists).
    pub runs: usize,
}

/// Full report for one hook invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Hook name.
    pub hook: String,
    /// Reports for commands in declaration order.
    pub commands: Vec<CommandReport>,
}

/// Executes hook commands over staged files.
#[derive(Debug)]
pub struct Runner {
    config: Config,
}

impl Runner {
    /// Creates a new runner from a parsed configuration.
    #[must_use]
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    /// Runs all commands of `hook` over `staged_files`.
    ///
    /// `skip` contains command names to skip because of the
    /// `GIT_HOOKS_RUNNER_SKIP` environment variable.
    ///
    /// # Errors
    ///
    /// Returns an I/O error only if a child process cannot be spawned or its
    /// output cannot be read. Command failures are reflected in the report.
    pub fn run<S: BuildHasher>(
        &self,
        hook: &str,
        staged_files: &[PathBuf],
        skip: &HashSet<String, S>,
    ) -> io::Result<Report> {
        let Some(hook_cfg) = self.config.hooks.get(hook) else {
            return Ok(Report {
                hook: hook.to_string(),
                commands: Vec::new(),
            });
        };

        let jobs = hook_cfg.jobs.unwrap_or(self.config.jobs).max(1);
        let fail_fast = hook_cfg.fail_fast.unwrap_or(self.config.fail_fast);
        let max_bytes = self.config.max_command_bytes;

        let mut slots: Vec<Option<CommandReport>> = vec![None; hook_cfg.commands.len()];
        let mut pending: Vec<(usize, thread::JoinHandle<io::Result<CommandReport>>)> = Vec::new();
        let mut fail_fast_triggered = false;

        for (idx, cmd) in hook_cfg.commands.iter().enumerate() {
            if fail_fast_triggered {
                slots[idx] = Some(not_run_report(&cmd.name));
                continue;
            }

            if skip.contains(&cmd.name) {
                slots[idx] = Some(skipped_report(&cmd.name, "listed in GIT_HOOKS_RUNNER_SKIP"));
                continue;
            }

            let matched: Vec<PathBuf> = staged_files
                .iter()
                .filter(|p| {
                    cmd.glob
                        .as_ref()
                        .is_none_or(|g| g.compile_matcher().is_match(p))
                })
                .cloned()
                .collect();
            if cmd.glob.is_some() && matched.is_empty() {
                slots[idx] = Some(skipped_report(&cmd.name, "no staged file matches the glob"));
                continue;
            }

            let files_to_pass = if cmd.pass_files { matched } else { Vec::new() };
            let chunks = build_command_chunks(&cmd.run, &files_to_pass, max_bytes);

            if cmd.parallel {
                while pending.len() >= jobs {
                    let (done_idx, handle) = pending.remove(0);
                    let report = join_report(handle)?;
                    if fail_fast && !matches!(report.status, CommandStatus::Passed) {
                        fail_fast_triggered = true;
                    }
                    slots[done_idx] = Some(report);
                }
                let cmd_clone = cmd.clone();
                let handle = thread::spawn(move || run_command_sequence(&cmd_clone, &chunks));
                pending.push((idx, handle));
            } else {
                let report = run_command_sequence(cmd, &chunks)?;
                if fail_fast && !matches!(report.status, CommandStatus::Passed) {
                    fail_fast_triggered = true;
                }
                slots[idx] = Some(report);
            }
        }

        for (done_idx, handle) in pending {
            slots[done_idx] = Some(join_report(handle)?);
        }

        let mut commands = Vec::with_capacity(slots.len());
        for (idx, slot) in slots.into_iter().enumerate() {
            let report = slot.unwrap_or_else(|| not_run_report(&hook_cfg.commands[idx].name));
            commands.push(report);
        }

        Ok(Report {
            hook: hook.to_string(),
            commands,
        })
    }
}

fn join_report(handle: thread::JoinHandle<io::Result<CommandReport>>) -> io::Result<CommandReport> {
    handle
        .join()
        .map_err(|_| io::Error::other("command thread panicked"))?
}

fn skipped_report(name: &str, reason: &str) -> CommandReport {
    CommandReport {
        name: name.to_string(),
        status: CommandStatus::Skipped {
            reason: reason.to_string(),
        },
        output: Vec::new(),
        duration_ms: 0,
        runs: 0,
    }
}

fn not_run_report(name: &str) -> CommandReport {
    CommandReport {
        name: name.to_string(),
        status: CommandStatus::NotRun,
        output: Vec::new(),
        duration_ms: 0,
        runs: 0,
    }
}

fn run_command_sequence(cmd: &CommandSpec, chunks: &[Vec<String>]) -> io::Result<CommandReport> {
    let start_all = Instant::now();
    let mut combined_output = Vec::new();
    let mut overall_status = CommandStatus::Passed;
    let mut runs = 0_usize;
    for argv in chunks {
        runs += 1;
        let (status, stdout, stderr) = run_once(argv, cmd.timeout_s, &cmd.env)?;
        combined_output.extend_from_slice(&stdout);
        combined_output.extend_from_slice(&stderr);
        match status {
            ExitStatus::Exited(0) => {}
            ExitStatus::Exited(code) => {
                if overall_status == CommandStatus::Passed {
                    overall_status = CommandStatus::Failed { code: Some(code) };
                }
            }
            ExitStatus::TimedOut => {
                if overall_status == CommandStatus::Passed {
                    overall_status = CommandStatus::TimedOut;
                }
            }
        }
    }
    let duration_ms = u64::try_from(start_all.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(CommandReport {
        name: cmd.name.clone(),
        status: overall_status,
        output: combined_output,
        duration_ms,
        runs,
    })
}

enum ExitStatus {
    Exited(i32),
    TimedOut,
}

fn run_once<S: BuildHasher>(
    argv: &[String],
    timeout_s: Option<u64>,
    env: &HashMap<String, String, S>,
) -> io::Result<(ExitStatus, Vec<u8>, Vec<u8>)> {
    let Some((program, rest)) = argv.split_first() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "empty command line",
        ));
    };
    let mut child = Command::new(program)
        .args(rest)
        .envs(env)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("stdout pipe missing"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| io::Error::other("stderr pipe missing"))?;

    let reader_stdout = thread::spawn(move || {
        let mut buf = Vec::new();
        let mut reader = stdout;
        let _ = reader.read_to_end(&mut buf);
        buf
    });
    let reader_stderr = thread::spawn(move || {
        let mut buf = Vec::new();
        let mut reader = stderr;
        let _ = reader.read_to_end(&mut buf);
        buf
    });

    let timeout = timeout_s.map(Duration::from_secs);
    let start = Instant::now();
    let status = loop {
        if let Some(exit) = child.try_wait()? {
            break ExitStatus::Exited(exit.code().unwrap_or(-1));
        }
        if timeout.is_some_and(|limit| start.elapsed() >= limit) {
            child.kill()?;
            let _exit = child.wait()?;
            break ExitStatus::TimedOut;
        }
        thread::sleep(Duration::from_millis(10));
    };

    let stdout_buf = reader_stdout.join().unwrap_or_default();
    let stderr_buf = reader_stderr.join().unwrap_or_default();

    Ok((status, stdout_buf, stderr_buf))
}

/// Parses a command line into tokens. Supports double and single quotes and
/// backslash escapes. `{staged_files}` is treated as a single token that will
/// later be replaced by the list of file arguments.
fn parse_command_line(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for c in s.chars() {
        if escaped {
            current.push(c);
            escaped = false;
            continue;
        }
        match quote {
            Some(q) => {
                if c == '\\' {
                    escaped = true;
                } else if c == q {
                    quote = None;
                } else {
                    current.push(c);
                }
            }
            None => {
                if c == '\\' {
                    escaped = true;
                } else if c == '\'' || c == '"' {
                    quote = Some(c);
                } else if c.is_whitespace() {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                } else {
                    current.push(c);
                }
            }
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Splits a command and file list into chunks whose command line fits under
/// `max_command_bytes`. Returns a list of `argv` vectors, each ready to execute.
fn build_command_chunks(
    run: &str,
    staged_files: &[PathBuf],
    max_command_bytes: usize,
) -> Vec<Vec<String>> {
    let tokens = parse_command_line(run);
    let Some(pos) = tokens.iter().position(|t| t == "{staged_files}") else {
        return vec![tokens];
    };
    let prefix = &tokens[..pos];
    let suffix = &tokens[pos + 1..];
    let base_len: usize = prefix
        .iter()
        .chain(suffix.iter())
        .map(|s| s.len() + 1)
        .sum::<usize>()
        + 1;
    let mut chunks = Vec::new();

    if staged_files.is_empty() {
        chunks.push(assemble(prefix, &[], suffix));
        return chunks;
    }

    let mut current_files: Vec<String> = Vec::new();
    let mut current_len = base_len;
    for file in staged_files {
        let file_str = file.to_string_lossy().into_owned();
        let add_len = file_str.len() + 1;
        if !current_files.is_empty() && current_len + add_len > max_command_bytes {
            chunks.push(assemble(prefix, &current_files, suffix));
            current_files.clear();
            current_len = base_len;
        }
        current_len += add_len;
        current_files.push(file_str);
    }
    if !current_files.is_empty() {
        chunks.push(assemble(prefix, &current_files, suffix));
    }
    chunks
}

fn assemble(prefix: &[String], files: &[String], suffix: &[String]) -> Vec<String> {
    let mut argv = Vec::with_capacity(prefix.len() + files.len() + suffix.len());
    argv.extend_from_slice(prefix);
    argv.extend_from_slice(files);
    argv.extend_from_slice(suffix);
    argv
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_becomes_separate_arguments() {
        let chunks = build_command_chunks(
            "tool --flag {staged_files}",
            &[PathBuf::from("a b;c.txt")],
            24_000,
        );
        assert_eq!(
            chunks,
            vec![vec![
                "tool".to_string(),
                "--flag".to_string(),
                "a b;c.txt".to_string()
            ]]
        );
    }

    #[test]
    fn chunks_stay_under_limit() {
        let files: Vec<PathBuf> = (0..20)
            .map(|i| PathBuf::from(format!("some/long/path/file{i}.txt")))
            .collect();
        let chunks = build_command_chunks("tool {staged_files} --end", &files, 120);
        assert!(chunks.len() > 1);
        let total: usize = chunks.iter().map(Vec::len).sum();
        assert_eq!(total, files.len() + 2 * chunks.len());
        for argv in &chunks {
            let bytes: usize = argv.iter().map(|a| a.len() + 1).sum();
            assert!(bytes <= 120 + 2, "chunk too big: {bytes}");
        }
    }
}
