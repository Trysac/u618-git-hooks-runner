use std::collections::HashSet;
use std::env;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::Command;

use crate::config::Config;
use crate::install;
use crate::runner::{CommandStatus, Report, Runner};

const CONFIG_FILE: &str = ".git-hooks-runner.toml";

/// Entry point for the command-line interface.
///
/// `args` should not include the program name (callers may pass
/// `std::env::args_os().skip(1)`). The function returns the process exit code:
/// 0 on success, 1 when a hook command failed, and 2 on configuration or
/// usage errors.
#[must_use]
pub fn run<I, T>(args: I, _stdin: impl Read, mut stdout: impl Write, mut stderr: impl Write) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let args: Vec<String> = args
        .into_iter()
        .map(|s| s.into().to_string_lossy().into_owned())
        .collect();

    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        let _ = writeln!(
            stdout,
            "Usage: trysac-git-hooks-runner <run|install|uninstall> <hook> [--config <file>]"
        );
        return 0;
    }

    let subcommand = args[0].as_str();
    match subcommand {
        "run" => run_hook(&args[1..], &mut stdout, &mut stderr),
        "install" => install_hook(&args[1..], &mut stderr),
        "uninstall" => uninstall_hook(&args[1..], &mut stderr),
        _ => {
            let _ = writeln!(stderr, "unknown command: {subcommand}");
            2
        }
    }
}

fn run_hook(args: &[String], stdout: &mut impl Write, stderr: &mut impl Write) -> i32 {
    let Some(hook) = args.first() else {
        let _ = writeln!(stderr, "run requires a hook name");
        return 2;
    };
    let mut config_path = PathBuf::from(CONFIG_FILE);
    if let Some(pos) = args.iter().position(|a| a == "--config") {
        let Some(value) = args.get(pos + 1) else {
            let _ = writeln!(stderr, "--config requires a file path");
            return 2;
        };
        config_path = PathBuf::from(value);
    }
    let config_text = match std::fs::read_to_string(&config_path) {
        Ok(t) => t,
        Err(e) => {
            let _ = writeln!(stderr, "cannot read config {}: {e}", config_path.display());
            return 2;
        }
    };
    let config = match Config::parse(&config_text) {
        Ok(c) => c,
        Err(e) => {
            let _ = writeln!(stderr, "configuration error: {e}");
            return 2;
        }
    };

    let staged_files = match get_staged_files() {
        Ok(files) => files,
        Err(e) => {
            let _ = writeln!(stderr, "cannot list staged files: {e}");
            return 2;
        }
    };

    let skip = get_skip_set();
    let runner = Runner::new(config);
    let report = match runner.run(hook, &staged_files, &skip) {
        Ok(r) => r,
        Err(e) => {
            let _ = writeln!(stderr, "runner error: {e}");
            return 2;
        }
    };

    print_report(&report, stdout);
    let any_failed = report.commands.iter().any(|c| {
        !matches!(
            c.status,
            CommandStatus::Passed | CommandStatus::Skipped { .. }
        )
    });
    i32::from(any_failed)
}

fn install_hook(args: &[String], stderr: &mut impl Write) -> i32 {
    let Some(hook) = args.first() else {
        let _ = writeln!(stderr, "install requires a hook name");
        return 2;
    };
    let mut hooks_dir: Option<PathBuf> = None;
    if let Some(pos) = args.iter().position(|a| a == "--hooks-dir") {
        let Some(value) = args.get(pos + 1) else {
            let _ = writeln!(stderr, "--hooks-dir requires a directory");
            return 2;
        };
        hooks_dir = Some(PathBuf::from(value));
    }
    match install::install(hook, hooks_dir.as_deref()) {
        Ok(()) => 0,
        Err(e) => {
            let _ = writeln!(stderr, "install failed: {e}");
            1
        }
    }
}

fn uninstall_hook(args: &[String], stderr: &mut impl Write) -> i32 {
    let Some(hook) = args.first() else {
        let _ = writeln!(stderr, "uninstall requires a hook name");
        return 2;
    };
    let mut hooks_dir: Option<PathBuf> = None;
    if let Some(pos) = args.iter().position(|a| a == "--hooks-dir") {
        let Some(value) = args.get(pos + 1) else {
            let _ = writeln!(stderr, "--hooks-dir requires a directory");
            return 2;
        };
        hooks_dir = Some(PathBuf::from(value));
    }
    match install::uninstall(hook, hooks_dir.as_deref()) {
        Ok(()) => 0,
        Err(e) => {
            let _ = writeln!(stderr, "uninstall failed: {e}");
            1
        }
    }
}

fn get_staged_files() -> Result<Vec<PathBuf>, io::Error> {
    let output = Command::new("git")
        .args(["diff", "--cached", "--name-only", "--diff-filter=ACMR"])
        .output()?;
    if !output.status.success() {
        // Not a Git repository (or no index yet): there are no staged files.
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if !line.is_empty() {
            files.push(PathBuf::from(line));
        }
    }
    Ok(files)
}

fn get_skip_set() -> HashSet<String> {
    env::var("GIT_HOOKS_RUNNER_SKIP")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn print_report(report: &Report, mut writer: impl Write) {
    let hook = &report.hook;
    let _ = writeln!(writer, "Hook: {hook}");
    for cmd in &report.commands {
        let name = &cmd.name;
        let status = &cmd.status;
        let duration = cmd.duration_ms;
        let _ = writeln!(writer, "  {name}: {status:?} ({duration} ms)");
        if !cmd.output.is_empty() {
            let _ = writeln!(writer, "    output:");
            let _ = writer.write_all(&cmd.output);
            let _ = writer.write_all(b"\n");
        }
    }
}
