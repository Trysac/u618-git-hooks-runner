//! Runs Git hooks from one TOML file, in parallel, only over staged files.
//!
//! The crate provides [`Config`] parsing, [`Runner`] execution, hook
//! installation and removal, and a command-line interface.
#![warn(missing_docs)]

/// Command-line interface for running hooks and managing hook files.
pub mod cli;
/// Parsing of the TOML hook configuration.
pub mod config;
/// Installation and removal of hook scripts.
pub mod install;
/// Execution of hook commands over staged files.
pub mod runner;

pub use config::{Config, ConfigError};
pub use install::{InstallError, install, uninstall};
pub use runner::{CommandReport, CommandStatus, Report, Runner};
