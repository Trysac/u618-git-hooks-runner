use std::collections::HashSet;
use std::path::PathBuf;

use git_hooks_runner::{CommandStatus, Config, Runner};

const BIN: &str = env!("CARGO_BIN_EXE_trysac-git-hooks-runner");

fn bin_literal() -> String {
    let path = BIN.replace('\\', "/");
    format!("\"{path}\"")
}

fn ok_run() -> String {
    let bin = bin_literal();
    format!("{bin} --help")
}

fn fail_run() -> String {
    let bin = bin_literal();
    format!("{bin} no-such-subcommand")
}

#[cfg(unix)]
#[test]
fn staged_files_placeholder_splits_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a b;c.txt");
    std::fs::write(&file, "").unwrap();
    let config = Config::parse(
        r#"
[hooks.pre-commit.commands.show]
run = "printf '%s\n' {staged_files}"
"#,
    )
    .unwrap();
    let runner = Runner::new(config);
    let report = runner.run("pre-commit", &[file], &HashSet::new()).unwrap();
    let cmd = &report.commands[0];
    assert!(matches!(cmd.status, CommandStatus::Passed));
    let output = String::from_utf8_lossy(&cmd.output);
    assert!(output.contains("a b;c.txt"));
}

#[test]
fn glob_no_match_skips() {
    let run = ok_run();
    let config = Config::parse(&format!(
        r#"
[hooks.pre-commit.commands.lint]
run = '{run}'
glob = "*.rs"
"#
    ))
    .unwrap();
    let runner = Runner::new(config);
    let report = runner
        .run("pre-commit", &[PathBuf::from("file.txt")], &HashSet::new())
        .unwrap();
    assert_eq!(report.commands.len(), 1);
    assert!(matches!(
        report.commands[0].status,
        CommandStatus::Skipped { .. }
    ));
    assert_eq!(report.commands[0].runs, 0);
}

#[test]
fn long_file_list_chunks() {
    let run = ok_run();
    let mut config = Config::parse(&format!(
        r"
[hooks.pre-commit.commands.cat]
run = '{run} {{staged_files}}'
"
    ))
    .unwrap();
    config.max_command_bytes = 20; // very small
    let runner = Runner::new(config);
    let files: Vec<PathBuf> = (0..5)
        .map(|i| PathBuf::from(format!("file{i}.txt")))
        .collect();
    let report = runner.run("pre-commit", &files, &HashSet::new()).unwrap();
    assert_eq!(report.commands[0].runs, 5);
    assert!(matches!(report.commands[0].status, CommandStatus::Passed));
}

const fn sleep_run() -> &'static str {
    if cfg!(windows) {
        "ping -n 6 127.0.0.1"
    } else {
        "sleep 5"
    }
}

#[test]
fn timeout_is_reported() {
    let run = sleep_run();
    let config = Config::parse(&format!(
        r#"
[hooks.pre-commit.commands.slow]
run = "{run}"
timeout_s = 1
"#
    ))
    .unwrap();
    let runner = Runner::new(config);
    let report = runner
        .run("pre-commit", &[PathBuf::from("file")], &HashSet::new())
        .unwrap();
    assert_eq!(report.commands[0].status, CommandStatus::TimedOut);
}

#[test]
fn fail_fast_stops_later_commands() {
    let first = fail_run();
    let second = ok_run();
    let config = Config::parse(&format!(
        r"
fail_fast = true
[hooks.pre-commit.commands.first]
run = '{first}'
[hooks.pre-commit.commands.second]
run = '{second}'
"
    ))
    .unwrap();
    let runner = Runner::new(config);
    let report = runner
        .run("pre-commit", &[PathBuf::from("file")], &HashSet::new())
        .unwrap();
    assert_eq!(report.commands.len(), 2);
    assert!(matches!(
        report.commands[0].status,
        CommandStatus::Failed { .. }
    ));
    assert_eq!(report.commands[1].status, CommandStatus::NotRun);
}

#[test]
fn skip_list_skips_commands() {
    let run = ok_run();
    let config = Config::parse(&format!(
        r"
[hooks.pre-commit.commands.lint]
run = '{run}'
[hooks.pre-commit.commands.test]
run = '{run}'
"
    ))
    .unwrap();
    let runner = Runner::new(config);
    let skip: HashSet<String> = ["lint".to_string()].into_iter().collect();
    let report = runner
        .run("pre-commit", &[PathBuf::from("file")], &skip)
        .unwrap();
    assert!(matches!(
        report.commands[0].status,
        CommandStatus::Skipped { .. }
    ));
    assert_eq!(report.commands[1].status, CommandStatus::Passed);
}

#[test]
fn unknown_hook_has_no_commands() {
    let config = Config::parse(&format!(
        r"
[hooks.pre-commit.commands.a]
run = '{run}'
",
        run = ok_run()
    ))
    .unwrap();
    let runner = Runner::new(config);
    let report = runner
        .run("post-commit", &[PathBuf::from("file")], &HashSet::new())
        .unwrap();
    assert_eq!(
        report.commands,
        Vec::<git_hooks_runner::CommandReport>::new()
    );
}

#[test]
fn spawn_failure_is_an_io_error() {
    let config = Config::parse(
        r"
[hooks.pre-commit.commands.missing]
run = 'definitely-not-a-real-program-xyz'
",
    )
    .unwrap();
    let runner = Runner::new(config);
    let result = runner.run("pre-commit", &[PathBuf::from("file")], &HashSet::new());
    assert!(result.is_err());
}

#[test]
fn placeholder_with_no_files_runs_once() {
    let run = ok_run();
    let config = Config::parse(&format!(
        r"
[hooks.pre-commit.commands.a]
run = '{run} {{staged_files}}'
"
    ))
    .unwrap();
    let runner = Runner::new(config);
    let report = runner.run("pre-commit", &[], &HashSet::new()).unwrap();
    assert_eq!(report.commands[0].runs, 1);
    assert_eq!(report.commands[0].status, CommandStatus::Passed);
}

#[test]
fn matching_glob_without_pass_files_runs() {
    let run = ok_run();
    let config = Config::parse(&format!(
        r#"
[hooks.pre-commit.commands.a]
run = '{run}'
glob = "*.txt"
pass_files = false
"#
    ))
    .unwrap();
    let runner = Runner::new(config);
    let report = runner
        .run("pre-commit", &[PathBuf::from("file.txt")], &HashSet::new())
        .unwrap();
    assert_eq!(report.commands[0].status, CommandStatus::Passed);
}

#[test]
fn parallel_commands_run_and_keep_order() {
    let run = ok_run();
    let config = Config::parse(&format!(
        r"
jobs = 2
[hooks.pre-commit.commands.first]
run = '{run}'
parallel = true
[hooks.pre-commit.commands.second]
run = '{run}'
parallel = true
"
    ))
    .unwrap();
    let runner = Runner::new(config);
    let report = runner
        .run("pre-commit", &[PathBuf::from("file")], &HashSet::new())
        .unwrap();
    assert_eq!(report.commands.len(), 2);
    assert_eq!(report.commands[0].name, "first");
    assert_eq!(report.commands[1].name, "second");
    assert_eq!(report.commands[0].status, CommandStatus::Passed);
    assert_eq!(report.commands[1].status, CommandStatus::Passed);
}
