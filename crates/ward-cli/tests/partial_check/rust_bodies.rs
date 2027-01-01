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

/// A caller that passes a borrowed temporary where the bound is `Send`: a finding only when the
/// value's type is `Send`, which the analyzer reads through the hidden type of `impl Trait`.
const SENDS: &str = "fn take<T: Send>(_: T) {}\n\npub fn read() {\n    take(&crate::own::make());\n    take(&crate::own::Code::make());\n}\n";
const BORROWS: &str = "rust.needless-borrows-for-generic-args";

#[test]
fn a_rust_hidden_type_that_another_file_reads_is_part_of_its_key() {
    let own = "pub struct Code;\n\nimpl Code {\n    pub fn make() -> impl Sized {\n        1u8\n    }\n}\n\npub fn make() -> impl Sized {\n    1u16\n}\n";
    for (sent, kept) in [("1u8", "std::rc::Rc::new(1u8)"), ("1u16", "std::rc::Rc::new(1u16)")] {
        let (first, second) = edited(BORROWS, SENDS, own, &own.replace(sent, kept));
        assert_eq!((first.findings.len(), second.findings.len()), (2, 1), "{sent}: {}", first.output);
    }
}

#[test]
fn an_async_body_edit_that_no_other_file_reads() {
    let own = "pub struct Code;\n\nimpl Code {\n    pub async fn make() -> u8 {\n        let held = 1u8;\n        std::future::ready(()).await;\n        held\n    }\n}\n\npub async fn make() -> u8 {\n    let other = 1u16;\n    std::future::ready(()).await;\n    other as u8\n}\n";
    // the future holds an `Rc` across an `await` afterwards
    for (held, rc) in [("let held = 1u8;", "let held = *std::rc::Rc::new(1u8);\n        let _rc = std::rc::Rc::new(held);"), ("let other = 1u16;", "let other = 1u16;\n    let _rc = std::rc::Rc::new(other);")] {
        let (first, second) = edited(BORROWS, SENDS, own, &own.replace(held, rc));
        assert_eq!((first.findings.len(), second.findings.len(), second.analysed), (2, 2, 1), "{rc}: {}", first.output);
    }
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
