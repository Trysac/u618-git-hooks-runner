use git_hooks_runner::{Config, ConfigError};

fn parse_err(text: &str) -> ConfigError {
    let err = Config::parse(text).unwrap_err();
    assert_ne!(err.to_string(), "");
    err
}

#[test]
fn invalid_documents_return_errors() {
    assert!(matches!(parse_err("5"), ConfigError::Parse(_)));
    assert!(matches!(
        parse_err("jobs = 1\n"),
        ConfigError::MissingKey { .. }
    ));
    assert!(matches!(
        parse_err("hooks = 5\n"),
        ConfigError::InvalidValue { .. }
    ));
    assert!(matches!(
        parse_err("[hooks]\npre-commit = 5\n"),
        ConfigError::InvalidValue { .. }
    ));
    assert!(matches!(
        parse_err("[hooks.pre-commit]\njobs = 2\n"),
        ConfigError::MissingKey { .. }
    ));
    assert!(matches!(
        parse_err("[hooks.pre-commit]\ncommands = 5\n"),
        ConfigError::InvalidValue { .. }
    ));
    assert!(matches!(
        parse_err("[hooks.pre-commit.commands]\nlint = 5\n"),
        ConfigError::InvalidValue { .. }
    ));
}

#[test]
fn invalid_command_values_return_errors() {
    let base = "[hooks.pre-commit.commands.a]\nrun = \"x\"\n";
    assert!(matches!(
        parse_err(&format!("{base}env = 5\n")),
        ConfigError::InvalidValue { .. }
    ));
    assert!(matches!(
        parse_err(&format!("{base}[hooks.pre-commit.commands.a.env]\nK = 5\n")),
        ConfigError::InvalidValue { .. }
    ));
    assert!(matches!(
        parse_err(&format!("{base}glob = \"{{\"\n")),
        ConfigError::InvalidValue { .. }
    ));
    assert!(matches!(
        parse_err(&format!("{base}parallel = \"yes\"\n")),
        ConfigError::InvalidValue { .. }
    ));
    assert!(matches!(
        parse_err(&format!("{base}timeout_s = -1\n")),
        ConfigError::InvalidValue { .. }
    ));
    assert!(matches!(
        parse_err(&format!("{base}timeout_s = \"1\"\n")),
        ConfigError::InvalidValue { .. }
    ));
}

#[test]
fn invalid_root_values_return_errors() {
    let base = "[hooks.pre-commit.commands.a]\nrun = \"x\"\n";
    assert!(matches!(
        parse_err(&format!("max_command_bytes = \"big\"\n{base}")),
        ConfigError::InvalidValue { .. }
    ));
    assert!(matches!(
        parse_err(&format!("jobs = -1\n{base}")),
        ConfigError::InvalidValue { .. }
    ));
    assert!(matches!(
        parse_err(&format!("bogus = 1\n{base}")),
        ConfigError::UnknownKey { .. }
    ));
}

#[test]
fn parses_valid_config() {
    let text = r#"
max_command_bytes = 1000
fail_fast = true
jobs = 4

[hooks.pre-commit.commands.lint]
run = "cargo fmt -- --check {staged_files}"
glob = "*.rs"
parallel = true
pass_files = true
timeout_s = 10

[hooks.pre-commit.commands.lint.env]
RUST_BACKTRACE = "1"
"#;
    let config = Config::parse(text).unwrap();
    assert_eq!(config.jobs, 4);
    assert!(config.fail_fast);
    assert_eq!(config.max_command_bytes, 1000);
    let hook = config.hooks.get("pre-commit").unwrap();
    assert_eq!(hook.commands.len(), 1);
    let cmd = &hook.commands[0];
    assert_eq!(cmd.name, "lint");
    assert_eq!(cmd.run, "cargo fmt -- --check {staged_files}");
    assert!(
        cmd.glob
            .as_ref()
            .unwrap()
            .compile_matcher()
            .is_match("src/lib.rs")
    );
    assert!(cmd.parallel);
    assert!(cmd.pass_files);
    assert_eq!(cmd.timeout_s, Some(10));
    assert_eq!(cmd.env.get("RUST_BACKTRACE"), Some(&"1".to_string()));
}

#[test]
fn unknown_key_reports_line() {
    let text = "[hooks.pre-commit.commands.lint]\nrun = \"echo hi\"\nunknown = 5\n";
    let err = Config::parse(text).unwrap_err();
    match err {
        ConfigError::UnknownKey { table, key, line } => {
            assert_eq!(key, "unknown");
            assert_eq!(line, 3);
            assert!(table.contains("lint"));
        }
        other => panic!("expected UnknownKey, got {other:?}"),
    }
}

#[test]
fn missing_run_returns_missing_key() {
    let text = "[hooks.pre-commit.commands.lint]\n";
    let err = Config::parse(text).unwrap_err();
    match err {
        ConfigError::MissingKey { key, .. } => assert_eq!(key, "run"),
        other => panic!("expected MissingKey, got {other:?}"),
    }
}

#[test]
fn invalid_type_returns_invalid_value() {
    let text = "[hooks.pre-commit.commands.lint]\nrun = 5\n";
    let err = Config::parse(text).unwrap_err();
    match err {
        ConfigError::InvalidValue { message, .. } => assert!(message.contains("string")),
        other => panic!("expected InvalidValue, got {other:?}"),
    }
}

#[test]
fn defaults_match_specification() {
    let text = "[hooks.pre-commit.commands.lint]\nrun = \"echo hi\"\n";
    let config = Config::parse(text).unwrap();
    assert_eq!(config.jobs, 1);
    assert!(!config.fail_fast);
    assert_eq!(config.max_command_bytes, 24_000);
    let cmd = &config.hooks.get("pre-commit").unwrap().commands[0];
    assert!(!cmd.parallel);
    assert!(cmd.pass_files);
    assert_eq!(cmd.timeout_s, None);
    assert!(cmd.glob.is_none());
    assert!(cmd.env.is_empty());
}

#[test]
fn zero_timeout_is_invalid() {
    let text = "[hooks.pre-commit.commands.slow]\nrun = \"echo hi\"\ntimeout_s = 0\n";
    let err = Config::parse(text).unwrap_err();
    match err {
        ConfigError::InvalidValue { key, message, .. } => {
            assert_eq!(key, "timeout_s");
            assert!(message.contains("positive"));
        }
        other => panic!("expected InvalidValue, got {other:?}"),
    }
}

#[test]
fn unknown_hook_key_reports_line() {
    let text = "[hooks.pre-commit]\ncommands = {}\njobs = 2\nbogus = true\n";
    let err = Config::parse(text).unwrap_err();
    match err {
        ConfigError::UnknownKey { key, line, .. } => {
            assert_eq!(key, "bogus");
            assert_eq!(line, 4);
        }
        other => panic!("expected UnknownKey, got {other:?}"),
    }
}
