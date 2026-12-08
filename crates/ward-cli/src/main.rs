//! The `ward` binary: hands the process arguments and streams to the CLI adapter.
#![forbid(unsafe_code)]

use std::process::ExitCode;

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    ExitCode::from(u8::try_from(ward_cli::infrastructure::run_process()).unwrap_or(2))
}
