//! #1406: an edit of the body of a Rust method analyses the edited file alone, unless another file
//! reads that body: its value, the type it hides or its taint summary.

use crate::project::{check, project, Run};

const CARGO: (&str, &str) = ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const MAIN: (&str, &str) = ("src/main.rs", "mod own;\nmod web;\n\nfn main() {}\n");

/// The full checks of a crate whose `own.rs` is `before` and then `after`: the first, the warm one
/// after the edit and a cold one of the edited crate, which must find what the warm one finds.
fn edited(rule: &str, web: &str, before: &str, after: &str) -> (Run, Run) {
    let select = format!("preset = \"none\"\ninclude = [\"{rule}\"]");
    let files = |own| [CARGO, MAIN, ("src/web.rs", web), ("src/own.rs", own)];
    let warm = project("**/*.rs", &select, "", &files(before));
    let first = check(&warm, &[]);
    warm.write("src/own.rs", after);
    let second = check(&warm, &[]);
    let cold = check(&project("**/*.rs", &select, "", &files(after)), &[]);
    assert_eq!(second.findings, cold.findings, "warm and cold differ after\n{after}");
    (first, second)
}

#[test]
fn a_rust_const_method_body_that_another_file_reads_is_part_of_its_key() {
    let large = "pub fn read() -> Result<u8, [u8; crate::own::WIDTH]> {\n    Ok(1)\n}\n";
    let width = "pub struct Code;\n\nimpl Code {\n    pub const fn width() -> usize {\n        200\n    }\n}\npub const WIDTH: usize = Code::width();\n";
    let (first, second) = edited("rust.result-large-err", large, width, &width.replace("200", "4"));
    assert_eq!((first.findings.len(), second.findings.len(), second.analysed), (1, 0, 3), "{}", first.output);
}

#[test]
fn a_rust_method_body_edit_that_changes_a_summary_analyses_the_file_that_reads_it() {
    let web = "use crate::own::Shell;\n\npub fn serve() {\n    Shell::run(std::env::var(\"Q\").unwrap());\n}\n";
    let runs = "use std::process::Command;\n\npub struct Shell;\n\nimpl Shell {\n    pub fn run(text: String) {\n        Command::new(text).status().unwrap();\n    }\n}\n";
    let lists = runs.replace("Command::new(text)", "Command::new(\"ls\")");
    let (first, second) = edited("rust.command-injection", web, runs, &lists);
    // every file of the crate is in the closure that reads the summary
    assert_eq!((first.findings.len(), second.findings.len(), second.analysed), (1, 0, 3));
}

#[test]
fn a_rust_method_body_edit_that_no_other_file_reads_analyses_its_file_alone() {
    let web = "pub fn serve() {\n    crate::own::Shell::run();\n}\n";
    let own = "pub struct Shell;\n\nimpl Shell {\n    pub fn run() {\n        let _ = 1;\n    }\n}\n";
    let (_, second) = edited("rust.command-injection", web, own, &own.replace("= 1", "= 2"));
    assert_eq!(second.analysed, 1);
}
