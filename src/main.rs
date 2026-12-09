//! Entry point: delegate to the library CLI.

use std::process::ExitCode;

fn main() -> ExitCode {
    codebase_stats::cli::run()
}
