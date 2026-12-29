//! The edit sequences of Rust and Swift projects whose flow goes through a free function of another file.
use super::{Edit, Step, pair, run, steps};

const RUST_FREE_MAIN: &str = "mod shell;\nmod safe;\n\nuse shell::run;\n\nfn main() {\n    run(std::env::args().nth(1).unwrap());\n}\n\nfn direct() {\n    let program = std::env::args().nth(2).unwrap();\n    std::process::Command::new(program).status().unwrap();\n}\n";
const RUST_FREE_BASE: &str = "use std::process::Command;\n\npub fn run(text: String) {\n    let line = text;\n    Command::new(line).status().unwrap();\n}\n";

#[test]
fn rust_free_functions_of_another_file_agree_warm_and_cold_after_every_edit() {
    let safe = "pub fn run(_: String) {}\n";
    let files = vec![
        pair("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        pair("src/main.rs", RUST_FREE_MAIN),
        pair("src/safe.rs", safe),
        pair("src/shell.rs", RUST_FREE_BASE),
    ];
    let mut sequence = steps(
        "src/shell.rs",
        "src/shell2.rs",
        [
            "use std::process::Command;\n\npub fn run(text: String) {\n    let unused = 3;\n    let line = text;\n    Command::new(line).status().unwrap();\n}\n",
            "use std::process::Command;\n\npub fn run(text: String) {\n    let line = String::from(\"ls\");\n    Command::new(line).status().unwrap();\n}\n",
            RUST_FREE_BASE,
            "use std::process::Command;\n\npub fn start(text: String) {\n    let line = text;\n    Command::new(line).status().unwrap();\n}\n",
        ],
        ("src/extra.rs", "pub fn extra() {}\n"),
        Some(1),
    );
    let to_safe = RUST_FREE_MAIN.replace("use shell::run;", "use safe::run;");
    let uses = [("another use", to_safe), ("the use again", RUST_FREE_MAIN.to_owned())];
    sequence.splice(5..5, uses.map(|(name, main)| Step { name, edits: vec![Edit::Write("src/main.rs", Box::leak(main.into_boxed_str()))], analysed: None }));
    run("rust", "**/*.rs", "rust.command-injection", files, sequence);
}

const SWIFT_FREE_APP: &str = "import Foundation\nimport Core\n\nfunc open(_ url: URL) {\n    runCommand(url.query ?? \"\")\n}\n\nfunc direct(_ url: URL) {\n    let command = url.query ?? \"\"\n    system(command)\n}\n";
const SWIFT_FREE_BASE: &str = "import Foundation\n\npublic func runCommand(_ command: String) {\n    let line = command\n    system(line)\n}\n";

#[test]
fn swift_free_functions_of_another_file_agree_warm_and_cold_after_every_edit() {
    let files = vec![
        pair("Package.swift", "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Shop\",\n    targets: [\n        .target(name: \"Core\"),\n        .executableTarget(name: \"App\", dependencies: [\"Core\"]),\n    ]\n)\n"),
        pair("Sources/App/main.swift", SWIFT_FREE_APP),
        pair("Sources/Core/Shell.swift", SWIFT_FREE_BASE),
    ];
    let mut sequence = steps(
        "Sources/Core/Shell.swift",
        "Sources/Core/Shell2.swift",
        [
            "import Foundation\n\npublic func runCommand(_ command: String) {\n    let unused = 3\n    let line = command\n    system(line)\n}\n",
            "import Foundation\n\npublic func runCommand(_ command: String) {\n    let line = \"ls\"\n    system(line)\n}\n",
            SWIFT_FREE_BASE,
            "import Foundation\n\npublic func start(_ command: String) {\n    let line = command\n    system(line)\n}\n",
        ],
        ("Sources/Core/Extra.swift", "public struct Extra {}\n"),
        Some(1),
    );
    let without = SWIFT_FREE_APP.replace("import Core\n", "");
    let with_method = "public struct Extra {\n    func runCommand(_ line: String) {}\n}\n";
    sequence.splice(5..5, [
        Step { name: "no import", edits: vec![Edit::Write("Sources/App/main.swift", Box::leak(without.into_boxed_str()))], analysed: None },
        Step { name: "the import again", edits: vec![Edit::Write("Sources/App/main.swift", SWIFT_FREE_APP)], analysed: None },
        Step { name: "a method of the same name", edits: vec![Edit::Write("Sources/Core/Extra.swift", with_method)], analysed: None },
    ]);
    run("swift", "**/*.swift", "swift.command-injection", files, sequence);
}

const SWIFT_CALLER: &str = "import Foundation\n\nfunc open(_ url: URL) {\n    let command = url.query ?? \"\"\n    system(command)\n}\n";
const SWIFT_HELPERS: &str = "import Foundation\n\nfunc first() {}\n";

/// One module, so a file depends on another only once it names something of it: a file that already
/// depends on the edited one is analysed again for any new declaration there.
#[test]
fn a_new_swift_free_function_analyses_the_other_files_only_when_one_calls_it() {
    let files = vec![
        pair("Package.swift", "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(name: \"Shop\", targets: [.target(name: \"Core\")])\n"),
        pair("Sources/Core/Web.swift", SWIFT_CALLER),
        pair("Sources/Core/Helpers.swift", SWIFT_HELPERS),
        pair("Sources/Core/Other.swift", "struct Other {}\n"),
    ];
    let added = "import Foundation\n\nfunc first() {}\n\nfunc start(_ command: String) {\n    system(command)\n}\n\nfunc twice() {\n    start(\"ls\")\n}\n";
    let calling = SWIFT_CALLER.replace("system(command)", "start(command)");
    let sequence = vec![
        Step { name: "a function no other file calls", edits: vec![Edit::Write("Sources/Core/Helpers.swift", added)], analysed: Some(1) },
        Step { name: "summary", edits: vec![Edit::Write("Sources/Core/Web.swift", Box::leak(calling.into_boxed_str()))], analysed: None },
        Step { name: "the last call removed", edits: vec![Edit::Write("Sources/Core/Web.swift", SWIFT_CALLER)], analysed: None },
    ];
    run("swift", "**/*.swift", "swift.command-injection", files, sequence);
}
