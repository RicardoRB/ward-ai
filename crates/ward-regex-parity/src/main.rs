#![forbid(unsafe_code)]

use std::io::{self, Read, Write};
use std::process::ExitCode;

/// Replays the dump read from standard input; the result is true when it is clean.
fn run() -> Result<bool, Box<dyn std::error::Error>> {
    let mut dump = String::new();
    io::stdin().read_to_string(&mut dump)?;
    let report = ward_regex_parity::replay(&dump)?;
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "patterns={} compiled={} texts={} compile-errors={} mismatches={} by-set={:?}",
        report.patterns,
        report.compiled,
        report.texts,
        report.compile_errors.len(),
        report.mismatches.len(),
        report.mismatches_by_set
    )?;
    for error in &report.compile_errors {
        writeln!(out, "COMPILE {error}")?;
    }
    for mismatch in &report.mismatches {
        writeln!(out, "DIFF {mismatch}")?;
    }
    Ok(report.is_clean())
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            // A failed write to standard error leaves nothing more to report.
            let _ = writeln!(io::stderr(), "ward-regex-parity: {error}");
            ExitCode::from(2)
        }
    }
}
