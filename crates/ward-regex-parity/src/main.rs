use std::process::ExitCode;

fn main() -> ExitCode {
    let path = std::env::args()
        .nth(1)
        .expect("usage: ward-regex-parity <dump.jsonl>");
    let dump = std::fs::read_to_string(&path).expect("dump is readable");
    let report = ward_regex_parity::replay(&dump);
    println!(
        "patterns={} compiled={} texts={} compile-errors={} mismatches={} by-set={:?}",
        report.patterns,
        report.compiled,
        report.texts,
        report.compile_errors.len(),
        report.mismatches.len(),
        report.mismatches_by_set
    );
    report
        .compile_errors
        .iter()
        .for_each(|e| println!("COMPILE {e}"));
    report.mismatches.iter().for_each(|m| println!("DIFF {m}"));
    if report.is_clean() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
