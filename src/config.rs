use std::collections::HashMap;
use std::fmt;

use globset::Glob;
use toml::Value;

/// How many jobs may run in parallel by default.
pub const DEFAULT_JOBS: usize = 1;
/// Default maximal size of one command line in bytes.
pub const DEFAULT_MAX_COMMAND_BYTES: usize = 24_000;

const ROOT_KEYS: &[&str] = &["hooks", "jobs", "fail_fast", "max_command_bytes"];
const HOOK_KEYS: &[&str] = &["commands", "jobs", "fail_fast"];
const COMMAND_KEYS: &[&str] = &["run", "glob", "parallel", "env", "timeout_s", "pass_files"];

/// A parsed hook configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Hooks keyed by hook name (for example `pre-commit`).
    pub hooks: HashMap<String, HookConfig>,
    /// How many parallel commands may run at the same time.
    pub jobs: usize,
    /// Stop launching new commands after the first failure.
    pub fail_fast: bool,
    /// Split long file lists so that each command line stays under this size.
    pub max_command_bytes: usize,
}

/// Configuration for one hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookConfig {
    /// Commands in declaration order.
    pub commands: Vec<CommandSpec>,
    /// Per-hook parallel job limit; falls back to the global value.
    pub jobs: Option<usize>,
    /// Per-hook fail-fast override; falls back to the global value.
    pub fail_fast: Option<bool>,
}

/// One command definition inside a hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    /// Stable name used by `GIT_HOOKS_RUNNER_SKIP` and the report.
    pub name: String,
    /// Shell-less command line. `{staged_files}` becomes separate arguments.
    pub run: String,
    /// Optional glob pattern; commands with no matching staged file are skipped.
    pub glob: Option<Glob>,
    /// Whether this command may run at the same time as other parallel commands.
    pub parallel: bool,
    /// Environment variables added to the child process.
    pub env: HashMap<String, String>,
    /// Optional timeout in seconds.
    pub timeout_s: Option<u64>,
    /// Whether to pass the list of staged files to the command.
    pub pass_files: bool,
}

/// Why a configuration could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// The TOML document itself is invalid.
    Parse(String),
    /// A key is not allowed at this position.
    UnknownKey {
        /// Human-readable table path such as `hooks.pre-commit.commands.lint`.
        table: String,
        /// The unknown key.
        key: String,
        /// 1-based line number of the key.
        line: usize,
    },
    /// A value has the wrong type or an invalid value.
    InvalidValue {
        /// Table path.
        table: String,
        /// Key name.
        key: String,
        /// 1-based line number.
        line: usize,
        /// Explanation of the problem.
        message: String,
    },
    /// A required key is missing.
    MissingKey {
        /// Table path.
        table: String,
        /// Missing key.
        key: String,
        /// 1-based line number of the table header (or 0 if unknown).
        line: usize,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(msg) => write!(f, "invalid TOML: {msg}"),
            Self::UnknownKey { table, key, line } => {
                write!(f, "unknown key `{key}` in {table} at line {line}")
            }
            Self::InvalidValue {
                table,
                key,
                line,
                message,
            } => write!(
                f,
                "invalid value for `{key}` in {table} at line {line}: {message}"
            ),
            Self::MissingKey { table, key, line } => {
                write!(f, "missing key `{key}` in {table} at line {line}")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Parses a TOML configuration.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] on invalid TOML, unknown keys, bad values or
    /// missing required keys.
    ///
    /// # Examples
    ///
    /// ```
    /// let config = git_hooks_runner::Config::parse(
    ///     r#"
    /// [hooks.pre-commit.commands.lint]
    /// run = "cargo fmt -- --check {staged_files}"
    /// glob = "*.rs"
    /// parallel = true
    /// pass_files = true
    /// timeout_s = 10
    /// "#,
    /// )
    /// .unwrap();
    /// assert!(config.hooks.contains_key("pre-commit"));
    /// ```
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let value: Value = toml::from_str(text).map_err(|e| ConfigError::Parse(e.to_string()))?;
        let lines = LineIndex::new(text);
        let root = value
            .as_table()
            .ok_or_else(|| ConfigError::Parse("configuration must be a TOML table".to_string()))?;
        reject_unknown_keys(root, &[], "<root>", ROOT_KEYS, &lines)?;

        let jobs = parse_usize(root, "jobs", &[], &lines, DEFAULT_JOBS)?;
        let fail_fast = parse_bool(root, "fail_fast", &[], &lines, false)?;
        let max_command_bytes = parse_usize(
            root,
            "max_command_bytes",
            &[],
            &lines,
            DEFAULT_MAX_COMMAND_BYTES,
        )?;

        let hooks_value = root.get("hooks").ok_or_else(|| ConfigError::MissingKey {
            table: "<root>".to_string(),
            key: "hooks".to_string(),
            line: 0,
        })?;
        let hooks_table = hooks_value
            .as_table()
            .ok_or_else(|| ConfigError::InvalidValue {
                table: "<root>".to_string(),
                key: "hooks".to_string(),
                line: lines.line(&[], "hooks"),
                message: "must be a table".to_string(),
            })?;

        let mut hooks = HashMap::new();
        for (hook_name, hook_value) in hooks_table {
            hooks.insert(
                hook_name.clone(),
                parse_hook(hook_name, hook_value, &lines, jobs, fail_fast)?,
            );
        }

        Ok(Self {
            hooks,
            jobs,
            fail_fast,
            max_command_bytes,
        })
    }
}

fn reject_unknown_keys(
    table: &toml::map::Map<String, Value>,
    path: &[&str],
    table_name: &str,
    allowed: &[&str],
    lines: &LineIndex,
) -> Result<(), ConfigError> {
    for key in table.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(ConfigError::UnknownKey {
                table: table_name.to_string(),
                key: key.clone(),
                line: lines.line(path, key),
            });
        }
    }
    Ok(())
}

fn parse_hook(
    hook_name: &str,
    value: &Value,
    lines: &LineIndex,
    default_jobs: usize,
    default_fail_fast: bool,
) -> Result<HookConfig, ConfigError> {
    let hook_path = ["hooks", hook_name];
    let table_name = format!("hooks.{hook_name}");
    let hook_table = value.as_table().ok_or_else(|| ConfigError::InvalidValue {
        table: "hooks".to_string(),
        key: hook_name.to_string(),
        line: lines.line(&["hooks"], hook_name),
        message: "must be a table".to_string(),
    })?;
    reject_unknown_keys(hook_table, &hook_path, &table_name, HOOK_KEYS, lines)?;

    let jobs = hook_table
        .contains_key("jobs")
        .then(|| parse_usize(hook_table, "jobs", &hook_path, lines, default_jobs))
        .transpose()?;
    let fail_fast = hook_table
        .contains_key("fail_fast")
        .then(|| {
            parse_bool(
                hook_table,
                "fail_fast",
                &hook_path,
                lines,
                default_fail_fast,
            )
        })
        .transpose()?;

    let commands_value = hook_table
        .get("commands")
        .ok_or_else(|| ConfigError::MissingKey {
            table: table_name.clone(),
            key: "commands".to_string(),
            line: lines.line(&hook_path, "commands"),
        })?;
    let commands_table = commands_value
        .as_table()
        .ok_or_else(|| ConfigError::InvalidValue {
            table: table_name,
            key: "commands".to_string(),
            line: lines.line(&hook_path, "commands"),
            message: "must be a table".to_string(),
        })?;
    let mut commands = Vec::with_capacity(commands_table.len());
    for (cmd_name, cmd_value) in commands_table {
        commands.push(parse_command(hook_name, cmd_name, cmd_value, lines)?);
    }
    Ok(HookConfig {
        commands,
        jobs,
        fail_fast,
    })
}

fn parse_command(
    hook_name: &str,
    cmd_name: &str,
    value: &Value,
    lines: &LineIndex,
) -> Result<CommandSpec, ConfigError> {
    let path = ["hooks", hook_name, "commands", cmd_name];
    let table_name = format!("hooks.{hook_name}.commands.{cmd_name}");
    let cmd_table = value.as_table().ok_or_else(|| ConfigError::InvalidValue {
        table: format!("hooks.{hook_name}.commands"),
        key: cmd_name.to_string(),
        line: lines.line(&["hooks", hook_name, "commands"], cmd_name),
        message: "must be a table".to_string(),
    })?;
    reject_unknown_keys(cmd_table, &path, &table_name, COMMAND_KEYS, lines)?;

    let Some(run_value) = cmd_table.get("run") else {
        return Err(ConfigError::MissingKey {
            table: table_name,
            key: "run".to_string(),
            line: lines.line(&path, "run"),
        });
    };
    let run = string_from_value(run_value, "run", &table_name, &path, lines)?;

    let glob = cmd_table
        .get("glob")
        .map(|v| {
            let pattern = string_from_value(v, "glob", &table_name, &path, lines)?;
            Glob::new(&pattern).map_err(|e| ConfigError::InvalidValue {
                table: table_name.clone(),
                key: "glob".to_string(),
                line: lines.line(&path, "glob"),
                message: e.to_string(),
            })
        })
        .transpose()?;
    let parallel = parse_bool(cmd_table, "parallel", &path, lines, false)?;
    let pass_files = parse_bool(cmd_table, "pass_files", &path, lines, true)?;
    let env = parse_env(cmd_table, &path, &table_name, lines)?;

    let timeout_s = cmd_table
        .get("timeout_s")
        .map(|v| {
            let ts = integer_from_value(v, "timeout_s", &table_name, &path, lines)?;
            if ts <= 0 {
                return Err(ConfigError::InvalidValue {
                    table: table_name.clone(),
                    key: "timeout_s".to_string(),
                    line: lines.line(&path, "timeout_s"),
                    message: "must be positive".to_string(),
                });
            }
            u64::try_from(ts).map_err(|_| ConfigError::InvalidValue {
                table: table_name.clone(),
                key: "timeout_s".to_string(),
                line: lines.line(&path, "timeout_s"),
                message: "must be positive".to_string(),
            })
        })
        .transpose()?;

    Ok(CommandSpec {
        name: cmd_name.to_string(),
        run,
        glob,
        parallel,
        env,
        timeout_s,
        pass_files,
    })
}

fn parse_env(
    cmd_table: &toml::map::Map<String, Value>,
    path: &[&str],
    table_name: &str,
    lines: &LineIndex,
) -> Result<HashMap<String, String>, ConfigError> {
    let Some(env_value) = cmd_table.get("env") else {
        return Ok(HashMap::new());
    };
    let env_table = env_value
        .as_table()
        .ok_or_else(|| ConfigError::InvalidValue {
            table: table_name.to_string(),
            key: "env".to_string(),
            line: lines.line(path, "env"),
            message: "must be a table".to_string(),
        })?;
    let env_path: Vec<&str> = path.iter().copied().chain(["env"]).collect();
    let env_table_name = format!("{table_name}.env");
    let mut map = HashMap::new();
    for (k, v) in env_table {
        let val = string_from_value(v, k, &env_table_name, &env_path, lines)?;
        map.insert(k.clone(), val);
    }
    Ok(map)
}

fn string_from_value(
    v: &Value,
    key: &str,
    table_name: &str,
    path: &[&str],
    lines: &LineIndex,
) -> Result<String, ConfigError> {
    match v {
        Value::String(s) => Ok(s.clone()),
        _ => Err(ConfigError::InvalidValue {
            table: table_name.to_string(),
            key: key.to_string(),
            line: lines.line(path, key),
            message: "must be a string".to_string(),
        }),
    }
}

fn integer_from_value(
    v: &Value,
    key: &str,
    table_name: &str,
    path: &[&str],
    lines: &LineIndex,
) -> Result<i64, ConfigError> {
    match v {
        Value::Integer(i) => Ok(*i),
        _ => Err(ConfigError::InvalidValue {
            table: table_name.to_string(),
            key: key.to_string(),
            line: lines.line(path, key),
            message: "must be an integer".to_string(),
        }),
    }
}

fn parse_bool(
    table: &toml::map::Map<String, Value>,
    key: &str,
    path: &[&str],
    lines: &LineIndex,
    default: bool,
) -> Result<bool, ConfigError> {
    match table.get(key) {
        None => Ok(default),
        Some(Value::Boolean(b)) => Ok(*b),
        Some(_) => Err(ConfigError::InvalidValue {
            table: path.join("."),
            key: key.to_string(),
            line: lines.line(path, key),
            message: "must be a boolean".to_string(),
        }),
    }
}

fn parse_usize(
    table: &toml::map::Map<String, Value>,
    key: &str,
    path: &[&str],
    lines: &LineIndex,
    default: usize,
) -> Result<usize, ConfigError> {
    match table.get(key) {
        None => Ok(default),
        Some(Value::Integer(i)) => usize::try_from(*i).map_err(|_| ConfigError::InvalidValue {
            table: path.join("."),
            key: key.to_string(),
            line: lines.line(path, key),
            message: "must be non-negative".to_string(),
        }),
        Some(_) => Err(ConfigError::InvalidValue {
            table: path.join("."),
            key: key.to_string(),
            line: lines.line(path, key),
            message: "must be an integer".to_string(),
        }),
    }
}

/// Maps `(table_path, key)` to its 1-based line number.
struct LineIndex {
    map: HashMap<(Vec<String>, String), usize>,
}

impl LineIndex {
    fn new(text: &str) -> Self {
        let mut map = HashMap::new();
        let mut current_table: Vec<String> = Vec::new();
        for (idx, raw_line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                let inner = &line[1..line.len() - 1];
                current_table = inner
                    .split('.')
                    .map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
                    .collect();
                continue;
            }
            if let Some(eq_pos) = line.find('=') {
                let key = line[..eq_pos].trim();
                let key = key.trim_matches('"').trim_matches('\'').to_string();
                map.insert((current_table.clone(), key), line_no);
            }
        }
        Self { map }
    }

    fn line(&self, path: &[&str], key: &str) -> usize {
        let table_vec: Vec<String> = path.iter().map(|s| String::from(*s)).collect();
        self.map
            .get(&(table_vec, key.to_string()))
            .copied()
            .unwrap_or(0)
    }
}
