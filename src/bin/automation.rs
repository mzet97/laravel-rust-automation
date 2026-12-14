//! Dedicated `automation` CLI binary (`Master Prompt §20`).
//!
//! Provides ergonomic aliases (`worker` -> `queue:work`, `scheduler` -> `schedule:work`)
//! and exposes all native `Laravel Rust Automation` commands (`setup`, `doctor`, `migrate`,
//! `serve`, `make:node`, `make:trigger`, `make:integration`, `make:workflow`,
//! `workflow:validate`, `workflow:import`, `workflow:export`, `workflow:execute`,
//! `credentials:rotate`, `backup`, `version`).

use std::process::{Command, ExitCode};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();

    if let Some(sub) = args.get(1).map(String::as_str) {
        let mapped = match sub {
            "worker" => Some("queue:work"),
            "scheduler" => Some("schedule:work"),
            _ => None,
        };

        if let Some(native_cmd) = mapped {
            let exe = match std::env::current_exe() {
                Ok(path) => path,
                Err(err) => {
                    eprintln!("Failed to resolve current executable: {err}");
                    return ExitCode::FAILURE;
                }
            };
            let status = Command::new(exe).arg(native_cmd).args(&args[2..]).status();
            return match status {
                Ok(s) if s.success() => ExitCode::SUCCESS,
                Ok(s) => ExitCode::from(u8::try_from(s.code().unwrap_or(1)).unwrap_or(1)),
                Err(err) => {
                    eprintln!("Failed to run `{native_cmd}`: {err}");
                    ExitCode::FAILURE
                }
            };
        }
    }

    app::configure().run()
}
