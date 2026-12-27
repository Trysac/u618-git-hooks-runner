use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_trysac-git-hooks-runner");

fn path_with_hook_binary(dir: &Path) -> std::ffi::OsString {
    let binary_name = if cfg!(windows) {
        "git-hooks-runner.exe"
    } else {
        "git-hooks-runner"
    };
    let shim = dir.join(binary_name);
    std::fs::copy(BIN, &shim).unwrap();
    let mut paths = vec![dir.to_path_buf()];
    if let Some(existing) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&existing));
    }
    std::env::join_paths(paths).unwrap()
}

#[test]
fn git_commit_fails_when_hook_fails() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path();

    // git init creates a real repository in the temporary folder.
    let git_init = Command::new("git")
        .arg("init")
        .current_dir(repo)
        .env("GIT_AUTHOR_NAME", "Test User")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "Test User")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .output()
        .unwrap();
    assert!(git_init.status.success(), "git init failed");

    let bin_path = BIN.replace('\\', "/");
    let bin_literal = format!("\"{bin_path}\"");
    std::fs::write(
        repo.join(".git-hooks-runner.toml"),
        format!("[hooks.pre-commit.commands.fail]\nrun = '{bin_literal} no-such-subcommand'\n"),
    )
    .unwrap();

    // Install the hook.
    let install = Command::new(BIN)
        .arg("install")
        .arg("pre-commit")
        .current_dir(repo)
        .output()
        .unwrap();
    assert!(install.status.success());

    // Create and stage a file.
    std::fs::write(repo.join("test.txt"), "data").unwrap();
    let add = Command::new("git")
        .arg("add")
        .arg("test.txt")
        .current_dir(repo)
        .output()
        .unwrap();
    assert!(add.status.success());

    // git commit should fail because the hook command exits non-zero.
    let bin_dir = tempfile::tempdir().unwrap();
    let commit = Command::new("git")
        .arg("commit")
        .arg("-m")
        .arg("test commit")
        .current_dir(repo)
        .env("PATH", path_with_hook_binary(bin_dir.path()))
        .env("GIT_AUTHOR_NAME", "Test User")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "Test User")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .output()
        .unwrap();
    assert!(!commit.status.success(), "git commit should fail");
}
