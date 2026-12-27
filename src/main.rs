use std::process::ExitCode;

fn main() -> ExitCode {
    let code = git_hooks_runner::cli::run(
        std::env::args_os().skip(1),
        std::io::stdin(),
        std::io::stdout(),
        std::io::stderr(),
    );
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
