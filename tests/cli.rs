use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_trysac-git-hooks-runner");

fn bin_literal() -> String {
    let path = BIN.replace('\\', "/");
    format!("\"{path}\"")
}

fn write_config(dir: &std::path::Path, body: &str) -> std::path::PathBuf {
    let path = dir.join(".git-hooks-runner.toml");
    std::fs::write(&path, body).unwrap();
    path
}

#[test]
fn run_exits_zero_on_success() {
    let dir = tempfile::tempdir().unwrap();
    let bin = bin_literal();
    let config_path = write_config(
        dir.path(),
        &format!("[hooks.pre-commit.commands.hello]\nrun = '{bin} --help'\n"),
    );
    let output = Command::new(BIN)
        .arg("run")
        .arg("pre-commit")
        .arg("--config")
        .arg(&config_path)
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Usage:"));
}

#[test]
fn run_exits_one_when_command_fails() {
    let dir = tempfile::tempdir().unwrap();
    let bin = bin_literal();
    let config_path = write_config(
        dir.path(),
        &format!("[hooks.pre-commit.commands.fail]\nrun = '{bin} no-such-subcommand'\n"),
    );
    let output = Command::new(BIN)
        .arg("run")
        .arg("pre-commit")
        .arg("--config")
        .arg(&config_path)
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn run_exits_two_on_config_error() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = write_config(dir.path(), "invalid toml [[");
    let output = Command::new(BIN)
        .arg("run")
        .arg("pre-commit")
        .arg("--config")
        .arg(&config_path)
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("configuration error"));
}

#[test]
fn skip_environment_variable_skips_commands() {
    let dir = tempfile::tempdir().unwrap();
    let bin = bin_literal();
    let config_path = write_config(
        dir.path(),
        &format!(
            "[hooks.pre-commit.commands.lint]\nrun = '{bin} --help'\n[hooks.pre-commit.commands.test]\nrun = '{bin} --help'\n"
        ),
    );
    // Literal form used in the documentation.
    let spec = "GIT_HOOKS_RUNNER_SKIP=lint,test";
    let (key, value) = spec.split_once('=').unwrap();
    let output = Command::new(BIN)
        .arg("run")
        .arg("pre-commit")
        .arg("--config")
        .arg(&config_path)
        .current_dir(dir.path())
        .env(key, value)
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("GIT_HOOKS_RUNNER_SKIP"));
}

#[test]
fn help_and_unknown_commands() {
    let help = Command::new(BIN).output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage:"));
    let unknown = Command::new(BIN).arg("bogus").output().unwrap();
    assert_eq!(unknown.status.code(), Some(2));
}

#[test]
fn missing_arguments_exit_two() {
    let cases: [&[&str]; 6] = [
        &["run"],
        &["run", "pre-commit", "--config"],
        &["install"],
        &["install", "pre-commit", "--hooks-dir"],
        &["uninstall"],
        &["uninstall", "pre-commit", "--hooks-dir"],
    ];
    for args in cases {
        let output = Command::new(BIN).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
    }
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.toml");
    let output = Command::new(BIN)
        .arg("run")
        .arg("pre-commit")
        .arg("--config")
        .arg(&missing)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn install_foreign_hook_fails() {
    let dir = tempfile::tempdir().unwrap();
    let hooks_dir = dir.path().join("hooks");
    std::fs::create_dir_all(&hooks_dir).unwrap();
    std::fs::write(hooks_dir.join("pre-commit"), "#!/bin/sh\necho hi\n").unwrap();
    let output = Command::new(BIN)
        .arg("install")
        .arg("pre-commit")
        .arg("--hooks-dir")
        .arg(&hooks_dir)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("install failed"));
}

#[test]
fn install_and_uninstall_through_cli() {
    let dir = tempfile::tempdir().unwrap();
    let hooks_dir = dir.path().join("hooks");
    let installed = Command::new(BIN)
        .arg("install")
        .arg("pre-commit")
        .arg("--hooks-dir")
        .arg(&hooks_dir)
        .output()
        .unwrap();
    assert!(installed.status.success());
    let hook_path = hooks_dir.join("pre-commit");
    let content = std::fs::read_to_string(&hook_path).unwrap();
    assert!(content.contains("# git-hooks-runner"));
    let removed = Command::new(BIN)
        .arg("uninstall")
        .arg("pre-commit")
        .arg("--hooks-dir")
        .arg(&hooks_dir)
        .output()
        .unwrap();
    assert!(removed.status.success());
    assert!(!hook_path.exists());
}
