mod builder;
mod commands;
mod exec;
mod help;
mod print;
mod query;
mod ui;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match commands::dispatch(&commands::expand(&args)) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("vpx: {e}");
            ExitCode::FAILURE
        }
    }
}
