use git_hooks_runner::{InstallError, install, uninstall};
use tempfile::tempdir;

#[test]
fn install_and_uninstall_keeps_foreign_hook() {
    let dir = tempdir().unwrap();
    let hook_path = dir.path().join("pre-commit");
    std::fs::write(&hook_path, "#!/bin/sh\necho foreign\n").unwrap();

    let err = install("pre-commit", Some(dir.path())).unwrap_err();
    match err {
        InstallError::ForeignHook(path) => assert_eq!(path, hook_path),
        other => panic!("expected ForeignHook, got {other:?}"),
    }

    // Now install our hook (overwrite foreign is not allowed, so first remove foreign manually to test install)
    std::fs::remove_file(&hook_path).unwrap();
    install("pre-commit", Some(dir.path())).unwrap();
    let content = std::fs::read_to_string(&hook_path).unwrap();
    assert!(content.contains("# git-hooks-runner"));
    assert!(content.contains("exec trysac-git-hooks-runner run pre-commit"));

    // uninstall removes only our hook
    uninstall("pre-commit", Some(dir.path())).unwrap();
    assert!(!hook_path.exists());

    // uninstalling again is a no-op
    uninstall("pre-commit", Some(dir.path())).unwrap();
}

#[test]
fn uninstall_leaves_unmarked_file() {
    let dir = tempdir().unwrap();
    let hook_path = dir.path().join("pre-commit");
    std::fs::write(&hook_path, "#!/bin/sh\necho foreign\n").unwrap();

    uninstall("pre-commit", Some(dir.path())).unwrap();
    assert!(hook_path.exists());
}
