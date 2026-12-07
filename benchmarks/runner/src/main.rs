//! Command line runner for the cross-framework web benchmark suite.
//!
//! See `benchmarks/README.md` for usage and `benchmarks/SPEC.md` for the contract every app
//! implements.

#[cfg(unix)]
mod cli;
#[cfg(unix)]
mod config;
#[cfg(unix)]
mod dataset;
#[cfg(unix)]
mod doctor;
#[cfg(unix)]
mod environment;
#[cfg(unix)]
mod html;
#[cfg(unix)]
mod load;
#[cfg(unix)]
mod manifest;
#[cfg(unix)]
mod markdown;
#[cfg(unix)]
mod payload;
#[cfg(unix)]
mod report;
#[cfg(unix)]
mod results;
#[cfg(unix)]
mod run;
#[cfg(unix)]
mod sampler;
#[cfg(unix)]
mod scenario;
#[cfg(unix)]
mod server;
#[cfg(unix)]
mod summary;
#[cfg(unix)]
mod units;
#[cfg(unix)]
mod verify;

use std::process::ExitCode;

#[cfg(unix)]
pub(crate) use cli::read_file;

#[cfg(unix)]
fn main() -> ExitCode {
    cli::main()
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    eprintln!("error: bench-web only runs on Unix-like systems (Linux, macOS)");
    ExitCode::FAILURE
}
