//! Calls of free functions into another file of a Rust or Swift project: the forms of the call that
//! are followed, and those that are not.
use crate::project::{check, project};

const CARGO: (&str, &str) = ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const PACKAGE: (&str, &str) = ("Package.swift", "let package = Package(name: \"Shop\", targets: [.target(name: \"Core\")])\n");

const SINK: &str = "use std::process::Command;\n\npub fn run(line: String) {\n    let program: String = line.into();\n    Command::new(program).status().unwrap();\n}\n";
const INPUT: &str = "pub fn wanted() -> String {\n    std::env::var(\"CMD\").unwrap()\n}\n";
const SWIFT_SINK: &str = "import Foundation\n\nfunc runCommand(_ line: String) {\n    system(line)\n}\n";
const SWIFT_INPUT: &str = "import Foundation\n\nfunc wanted(_ url: URL) -> String {\n    return url.query ?? \"\"\n}\n";

/// The number of findings of the injection rule a full check of `files` reports.
fn found(language: &str, injection: &str, glob: &str, files: &[(&str, &str)]) -> usize {
    let select = format!("preset = \"none\"\ninclude = [\"{language}.{injection}\"]");
    check(&project(glob, &select, "", files), &[]).findings.len()
}

/// The findings of a crate of `shell.rs`, `input.rs` and a `web.rs` whose body of `serve` is `body`
/// after `uses`.
fn rust(main: &str, shell: &str, input: &str, uses: &str, body: &str) -> usize {
    let web = format!("{uses}\npub fn serve() {{\n    {body}\n}}\n");
    let main = format!("{main}mod shell;\nmod input;\nmod web;\n\nfn main() {{}}\n");
    found("rust", "command-injection", "**/*.rs", &[CARGO, ("src/main.rs", &main), ("src/shell.rs", shell), ("src/input.rs", input), ("src/web.rs", &web)])
}

const TAINT: &str = "std::env::var(\"CMD\").unwrap()";

#[test]
fn a_rust_sink_in_a_free_function_is_found_through_each_form_of_path_and_import() {
    let cases = [
        ("use crate::shell;", format!("shell::run({TAINT});")),
        ("use crate::shell;", format!("crate::shell::run({TAINT});")),
        ("use crate::shell;", format!("super::shell::run({TAINT});")),
        ("use crate::shell::run;", format!("run({TAINT});")),
        ("use super::shell::run;", format!("run({TAINT});")),
        ("use crate::shell::run as start;", format!("start({TAINT});")),
        ("use crate::{shell::{self, run as start}};", format!("shell::run({TAINT}); start(String::new());")),
        ("use crate::shell as tool;", format!("tool::run({TAINT});")),
        ("", format!("use crate::shell::run;\n    run({TAINT});")),
        ("mod inner {\n    use super::super::shell;\n    pub fn go() {\n        shell::run(std::env::var(\"CMD\").unwrap());\n    }\n}", String::new()),
    ];
    for (uses, body) in cases {
        assert_eq!(rust("", SINK, "", uses, &body), 1, "{uses} {body}");
    }
}

#[test]
fn a_rust_sink_in_a_child_module_or_an_inline_module_is_found() {
    let child = format!("mod shell;\n\npub fn serve() {{\n    shell::run({TAINT});\n}}\n");
    assert_eq!(found("rust", "command-injection", "**/*.rs", &[CARGO, ("src/lib.rs", "mod web;\n"), ("src/web/mod.rs", &child), ("src/web/shell.rs", SINK)]), 1);
    let inline = format!("pub mod tools {{\n{SINK}}}\n");
    assert_eq!(rust("", &inline, "", "use crate::shell::tools;", &format!("tools::run({TAINT});")), 1);
}

#[test]
fn a_rust_value_returned_by_a_free_function_is_followed() {
    let shell = "use std::process::Command;\n";
    let body = "std::process::Command::new(input::wanted()).status().unwrap();";
    assert_eq!(rust("", shell, INPUT, "use crate::input;", body), 1);
    let imported = "std::process::Command::new(wanted()).status().unwrap();";
    assert_eq!(rust("", shell, INPUT, "use crate::input::wanted;", imported), 1);
}

#[test]
fn a_rust_call_that_gives_no_flow_is_not_reported() {
    let cases = [
        // a constant argument
        (SINK.to_owned(), "use crate::shell;", "shell::run(\"ls\".to_owned());".to_owned()),
        // a value the callee makes safe
        (SINK.replace("line.into()", "line.parse::<u32>().unwrap().to_string()"), "use crate::shell;", format!("shell::run({TAINT});")),
        // a crate and the standard library with a function of the same name
        (SINK.to_owned(), "use crate::shell;", format!("other::run({TAINT}); std::run({TAINT});")),
        (SINK.to_owned(), "use other::run;\nuse crate::shell;", format!("run({TAINT});")),
        // a parameter and a local of the same name hide the import
        (SINK.to_owned(), "use crate::shell::run;", format!("let go = |run: fn(String)| run({TAINT});")),
        (SINK.to_owned(), "use crate::shell::run;", format!("let run = |_: String| (); run({TAINT});")),
        // two functions of one name: which one is called is not known
        (format!("#[cfg(unix)]\n{SINK}#[cfg(windows)]\npub fn run(_: String) {{}}\n"), "use crate::shell;", format!("shell::run({TAINT});")),
        // a function inside another function is not reached by a path
        (format!("pub fn outer() {{\n{}}}\n", SINK.replace("pub fn", "fn")), "use crate::shell;", format!("shell::run({TAINT});")),
        // a glob import is not followed
        (SINK.to_owned(), "use crate::shell::*;", format!("run({TAINT});")),
    ];
    for (shell, uses, body) in cases {
        assert_eq!(rust("", &shell, "", uses, &body), 0, "{uses} {body}\n{shell}");
    }
}

#[test]
fn a_rust_sink_in_a_free_function_of_another_crate_of_the_workspace_is_found() {
    let manifest = |name: &str, more: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{more}");
    let app = manifest("app", "\n[dependencies]\ncore-lib = { path = \"../core-lib\" }\n");
    let library = manifest("core-lib", "");
    for (uses, call) in [("use core_lib::shell;\n", "shell::run"), ("use core_lib::shell::run;\n", "run")] {
        let main = format!("{uses}\nfn main() {{\n    {call}({TAINT});\n}}\n");
        let files = [
            ("Cargo.toml", "[workspace]\nmembers = [\"app\", \"core-lib\"]\n"),
            ("app/Cargo.toml", app.as_str()),
            ("app/src/main.rs", main.as_str()),
            ("core-lib/Cargo.toml", library.as_str()),
            ("core-lib/src/lib.rs", "pub mod shell;\n"),
            ("core-lib/src/shell.rs", SINK),
        ];
        let select = "preset = \"none\"\ninclude = [\"rust.command-injection\"]";
        let warm = project("**/*.rs", select, "", &files);
        assert_eq!(check(&warm, &[]).findings.len(), 1, "{uses} {call}");
        // the name of the crate is in the key of what was lowered with it
        warm.write("core-lib/Cargo.toml", &manifest("renamed", ""));
        assert!(check(&warm, &[]).findings.is_empty(), "{uses} {call}");
    }
}

const QUERY_SINK: &str = "pub fn run_query(_: String) {}\n\npub fn execute(_: String) {}\n";

/// The number of SQL injections of a call of `call` after `uses`, with an input of the program.
fn queries(uses: &str, call: &str) -> usize {
    let web = format!("{uses}\npub fn serve() {{\n    {call}({TAINT});\n}}\n");
    let files = [CARGO, ("src/main.rs", "mod db;\nmod web;\n\nfn main() {}\n"), ("src/db.rs", QUERY_SINK), ("src/web.rs", &web)];
    found("rust", "sql-injection", "**/*.rs", &files)
}

#[test]
fn a_rust_as_name_of_a_library_sink_matches_as_it_is_written() {
    // `execute` is a sink by its name alone: a project function renamed to it still is one, and the
    // project's `execute` renamed to another name does not become one
    assert_eq!(queries("use crate::db::run_query as execute;", "execute"), 1);
    assert_eq!(queries("use crate::db::execute as run_it;", "run_it"), 0);
}

/// The findings of a Swift module of `Shell.swift` and a `Web.swift` with `web`.
fn swift(shell: &str, web: &str) -> usize {
    let web = format!("import Foundation\n\n{web}\n");
    found("swift", "command-injection", "**/*.swift", &[PACKAGE, ("Sources/Core/Shell.swift", shell), ("Sources/Core/Web.swift", &web)])
}

const QUERY: &str = "url.query ?? \"\"";

#[test]
fn a_swift_sink_or_value_in_a_free_function_is_followed() {
    let top = format!("func serve(_ url: URL) {{\n    runCommand({QUERY})\n}}");
    assert_eq!(swift(SWIFT_SINK, &top), 1);
    let method = format!("struct Page {{\n    func serve(_ url: URL) {{\n        runCommand({QUERY})\n    }}\n}}");
    assert_eq!(swift(SWIFT_SINK, &method), 1);
    assert_eq!(swift(SWIFT_INPUT, "func serve(_ url: URL) {\n    system(wanted(url))\n}"), 1);
}

#[test]
fn a_swift_call_that_gives_no_flow_is_not_reported() {
    let call = format!("func serve(_ url: URL) {{\n    runCommand({QUERY})\n}}");
    let cases = [
        // a constant argument and a value the callee makes safe
        (SWIFT_SINK.to_owned(), "func serve(_ url: URL) {\n    runCommand(\"ls\")\n}".to_owned()),
        (SWIFT_SINK.replace("system(line)", "system(String(Int(line) ?? 0))"), call.clone()),
        // two functions of one name, and one that other files cannot call
        (format!("{SWIFT_SINK}\nfunc runCommand(_ count: Int) {{}}\n"), call.clone()),
        (SWIFT_SINK.replace("func runCommand", "private func runCommand"), call.clone()),
        // a parameter and a local of the same name
        (SWIFT_SINK.to_owned(), format!("func serve(_ url: URL, runCommand: (String) -> Void) {{\n    runCommand({QUERY})\n}}")),
        (SWIFT_SINK.to_owned(), format!("func serve(_ url: URL) {{\n    let runCommand = {{ (_: String) in }}\n    runCommand({QUERY})\n}}")),
        // a method of the type, also one that an extension in the other file declares
        (SWIFT_SINK.to_owned(), format!("struct Page {{\n    func runCommand(_ line: String) {{}}\n    func serve(_ url: URL) {{\n        runCommand({QUERY})\n    }}\n}}")),
        (format!("{SWIFT_SINK}\nextension Page {{\n    func runCommand(_ line: String) {{}}\n}}\n"), format!("struct Page {{\n    func serve(_ url: URL) {{\n        runCommand({QUERY})\n    }}\n}}")),
    ];
    for (shell, web) in cases {
        assert_eq!(swift(&shell, &web), 0, "{web}\n{shell}");
    }
}

#[test]
fn a_swift_free_function_with_the_name_of_a_library_sink_matches_as_before() {
    // `system` is a sink by its name alone, with or without the owner of the project's function
    let web = format!("func serve(_ url: URL) {{\n    system({QUERY})\n}}");
    assert_eq!(swift("import Foundation\n\nfunc system(_ line: String) {}\n", &web), 1);
}
