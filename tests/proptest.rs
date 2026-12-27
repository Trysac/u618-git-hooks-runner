use git_hooks_runner::Config;
use proptest::prelude::*;

proptest! {
    #[test]
    fn run_string_round_trips(
        run in "[a-zA-Z0-9 _{}-]{1,60}",
        key in "[A-Z][A-Z0-9_]{0,10}",
        value in "[a-zA-Z0-9 _-]{0,20}",
    ) {
        let text = format!(
            "[hooks.pre-commit.commands.cmd]\nrun = \"{run}\"\n\n[hooks.pre-commit.commands.cmd.env]\n{key} = \"{value}\"\n"
        );
        let config = Config::parse(&text).unwrap();
        let cmd = &config.hooks.get("pre-commit").unwrap().commands[0];
        prop_assert_eq!(&cmd.run, &run);
        prop_assert_eq!(cmd.env.get(&key), Some(&value));
    }

    #[test]
    fn max_command_bytes_round_trips(size in 1_usize..100_000) {
        let text = format!("max_command_bytes = {size}\n[hooks.pre-commit.commands.cmd]\nrun = \"tool\"\n");
        let config = Config::parse(&text).unwrap();
        prop_assert_eq!(config.max_command_bytes, size);
    }
}
