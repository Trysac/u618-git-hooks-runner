# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

- Hook scripts written by `install` and the CLI usage text now name the installed binary `trysac-git-hooks-runner`; the previous `git-hooks-runner` name did not exist on `PATH`, so generated hooks failed.

### Added

- Added `git-hooks-runner` library and CLI with TOML configuration, parallel and sequential command execution, file chunking, timeouts, fail-fast, hook installation/removal and line-numbered config errors.
- Initial project structure from the factory utility template.
