use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Why a hook could not be installed or removed.
#[derive(Debug)]
pub enum InstallError {
    /// The target hook file already exists and does not contain our marker.
    ForeignHook(PathBuf),
    /// The `git` executable could not be found or failed.
    GitFailure(String),
    /// An I/O error occurred.
    Io(io::Error),
}

impl From<io::Error> for InstallError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl std::fmt::Display for InstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ForeignHook(path) => {
                write!(
                    f,
                    "hook file {} is not managed by git-hooks-runner",
                    path.display()
                )
            }
            Self::GitFailure(msg) => write!(f, "git failure: {msg}"),
            Self::Io(e) => write!(f, "I/O error: {e}"),
        }
    }
}

impl std::error::Error for InstallError {}

const MARKER: &str = "# git-hooks-runner";

/// Installs a hook script that runs `trysac-git-hooks-runner run <hook>`.
///
/// If `hooks_dir` is `None`, the hooks directory of the current repository is
/// discovered with `git rev-parse --git-path hooks`.
///
/// # Errors
///
/// Returns [`InstallError::ForeignHook`] if the target file exists and does not
/// contain the marker. Returns [`InstallError::GitFailure`] if the hooks
/// directory cannot be determined.
pub fn install(hook_name: &str, hooks_dir: Option<&Path>) -> Result<(), InstallError> {
    let dir = match hooks_dir {
        Some(d) => d.to_path_buf(),
        None => git_hooks_dir()?,
    };
    fs::create_dir_all(&dir)?;
    let hook_path = dir.join(hook_name);
    if hook_path.exists() {
        let content = fs::read_to_string(&hook_path)?;
        if !content.contains(MARKER) {
            return Err(InstallError::ForeignHook(hook_path));
        }
    }
    let script =
        format!("#!/bin/sh\n{MARKER}\nexec trysac-git-hooks-runner run {hook_name} \"$@\"\n");
    fs::write(&hook_path, script)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook_path, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// Removes a hook script installed by [`install`].
///
/// If the file does not exist or does not contain the marker, it is left
/// untouched and the function returns `Ok(())`.
///
/// # Errors
///
/// Returns an I/O error if the file cannot be read or removed.
pub fn uninstall(hook_name: &str, hooks_dir: Option<&Path>) -> Result<(), InstallError> {
    let dir = match hooks_dir {
        Some(d) => d.to_path_buf(),
        None => git_hooks_dir()?,
    };
    let hook_path = dir.join(hook_name);
    if hook_path.exists() {
        let content = fs::read_to_string(&hook_path)?;
        if content.contains(MARKER) {
            fs::remove_file(&hook_path)?;
        }
    }
    Ok(())
}

fn git_hooks_dir() -> Result<PathBuf, InstallError> {
    let output = Command::new("git")
        .args(["rev-parse", "--git-path", "hooks"])
        .output()
        .map_err(|e| InstallError::GitFailure(e.to_string()))?;
    if !output.status.success() {
        return Err(InstallError::GitFailure(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    let path = String::from_utf8_lossy(&output.stdout);
    Ok(PathBuf::from(path.trim()))
}
