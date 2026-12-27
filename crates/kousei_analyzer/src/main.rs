//! Proofreads Japanese, as a language server or on the command line.

mod cli;
mod config_file;
mod convert;
mod server;

use std::process::ExitCode;

const USAGE: &str = "\
Proofreads Japanese in Markdown, text and JSON files.

usage:
  kousei_analyzer                   the language server, over stdio
  kousei_analyzer check <path>...   prints the findings; exits with 1 for errors and warnings
  kousei_analyzer fix <path>...     corrects what is clear, in the files
  kousei_analyzer rules             lists the rules

A path is a file or a directory. The settings are in the nearest `kousei.toml` above a file.
The server logs to stderr as `RUST_LOG` says, e.g. `RUST_LOG=debug`.";

fn main() -> anyhow::Result<ExitCode> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, paths) = args.split_first().map_or(("", args.as_slice()), |(first, rest)| (first.as_str(), rest));
    match command {
        // Clients of the protocol add `--stdio`.
        "" | "--stdio" => server::run().map(|()| ExitCode::SUCCESS),
        "check" if !paths.is_empty() => cli::check(paths),
        "fix" if !paths.is_empty() => cli::fix(paths),
        "rules" => {
            cli::rules();
            Ok(ExitCode::SUCCESS)
        }
        "--version" | "-V" => {
            println!("kousei_analyzer {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        "--help" | "-h" => {
            println!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        _ => {
            eprintln!("{USAGE}");
            Ok(ExitCode::from(2))
        }
    }
}
