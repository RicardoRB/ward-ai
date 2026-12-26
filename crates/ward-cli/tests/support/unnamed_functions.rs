//! #1395: a comment above a file that others read, and that holds functions without a name
//! (lambdas, closures, anonymous functions), analyses that file alone. The project has JavaScript
//! too: it has the run build the files that depend on others, so the units of the other language key
//! on what they read of them.

use crate::{Edit, Project, configuration};

const WEB_HANDLER: &str = "const cp = require('child_process');\n\nexport function handle(req) {\n  cp.exec(req.query.cmd);\n}\n";
const WEB_HELPER: &str = "export function size() {\n  return () => 1;\n}\n";

/// A project of `language` and JavaScript, a taint rule of each, after a comment above `helper`,
/// the first of `files`, which starts with code.
fn a_comment_analyses_one_file(language: &str, extension: &str, files: &[(&'static str, &str)]) {
    let web = [("web/handler.js", WEB_HANDLER), ("web/size.js", WEB_HELPER)];
    let project = Project::new(&files.iter().map(|(path, text)| (*path, *text)).chain(web).collect::<Vec<_>>());
    let rules = if language == "javascript" { "javascript.command-injection".to_owned() } else { format!("{language}.command-injection\", \"javascript.command-injection") };
    for (path, text) in &configuration(&format!("**/*.{extension}\", \"**/*.js"), &rules) {
        project.write(path, text);
    }
    let (base, _) = project.check();
    assert!(!base.is_empty(), "{language}: the project finds something");
    let comment = if extension == "py" { "# a note\n" } else { "// a note\n" };
    project.apply(&Edit::Prepend(files[0].0, comment));
    let (found, analysed, log) = project.run();
    assert_eq!(found, project.cold().check().0, "{language}: warm and cold differ");
    assert_eq!(analysed, 1, "{language}: {log}");
}

#[test]
fn a_comment_above_a_swift_file_with_closures_analyses_it_alone() {
    let helper = "public func first(_ values: [String]) -> [String] {\n    return values.map { value in value }\n}\n\npublic class Shell {\n    public init() {}\n    public func run(_ command: String) {\n        let line = [command].map { $0 }.joined()\n        system(line)\n    }\n}\n";
    a_comment_analyses_one_file("swift", "swift", &[
        ("Sources/Core/Shell.swift", helper),
        ("Sources/App/main.swift", "import Core\n\nfunc open(_ name: String) {\n    Shell().run(name)\n}\n"),
        ("Package.swift", "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Shop\",\n    targets: [\n        .target(name: \"Core\"),\n        .executableTarget(name: \"App\", dependencies: [\"Core\"]),\n    ]\n)\n"),
    ]);
}

#[test]
fn a_comment_above_a_rust_file_with_closures_analyses_it_alone() {
    let helper = "pub fn first(values: Vec<String>) -> usize {\n    values.iter().map(|value| value.len()).sum()\n}\n\npub struct Shell;\n\nimpl Shell {\n    pub fn run(&self, text: String) {\n        let line = Some(text).map(|value| value).unwrap_or_default();\n        std::process::Command::new(line).status().unwrap();\n    }\n}\n";
    a_comment_analyses_one_file("rust", "rs", &[
        ("src/shell.rs", helper),
        ("src/main.rs", "mod shell;\n\nfn main() {\n    shell::Shell.run(String::new());\n}\n"),
        ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
    ]);
}

#[test]
fn a_comment_above_a_java_file_with_lambdas_analyses_it_alone() {
    let helper = "public class Shell {\n    public static String run(String command) throws Exception {\n        java.util.function.Function<String, String> same = value -> value;\n        Runnable later = new Runnable() {\n            public void run() {\n                Runnable inner = () -> {};\n            }\n        };\n        Runtime.getRuntime().exec(same.apply(command));\n        return command;\n    }\n}\n";
    a_comment_analyses_one_file("java", "java", &[
        ("src/main/java/Shell.java", helper),
        ("src/main/java/Main.java", "public class Main {\n    void open(String name) throws Exception {\n        Shell.run(name);\n    }\n}\n"),
    ]);
}

#[test]
fn a_comment_above_a_kotlin_file_with_lambdas_analyses_it_alone() {
    let helper = "class Shell {\n    fun run(command: String) {\n        val same = { value: String -> value.let { it } }\n        val other = fun(value: String): String = value\n        Runtime.getRuntime().exec(other(same(command)))\n    }\n}\n";
    a_comment_analyses_one_file("kotlin", "kt", &[
        ("src/main/kotlin/Shell.kt", helper),
        ("src/main/kotlin/Main.kt", "fun open(name: String) {\n    Shell().run(name)\n}\n"),
    ]);
}

#[test]
fn a_comment_above_a_python_file_with_lambdas_analyses_it_alone() {
    let helper = "class Shell:\n    def run(self, q):\n        f = lambda v: v\n        def inner(a):\n            class Local:\n                def m(self):\n                    return lambda: a\n            return Local().m()\n        return [f(x) for x in inner(q)]\n";
    a_comment_analyses_one_file("python", "py", &[
        ("shell.py", helper),
        ("main.py", "from shell import Shell\n\n\ndef open_it(name):\n    Shell().run(name)\n"),
    ]);
}

const SCRIPT_SHELL: &str = "export function first(values) {\n  return values.map((value) => value);\n}\n\nexport function run(command) {\n  const same = function (value) { return value; };\n  require('child_process').exec(same(command));\n}\n";

#[test]
fn a_comment_above_a_typescript_file_with_arrow_functions_analyses_it_alone() {
    let helper = "export function first(values: string[]) {\n  return values.map((value) => value);\n}\n\nexport function run(command: string) {\n  const same = function (value: string) { return value; };\n  require('child_process').exec(same(command));\n}\n";
    a_comment_analyses_one_file("typescript", "ts", &[
        ("src/shell.ts", helper),
        ("src/main.ts", "import { run } from './shell';\n\nexport function open(name: string) {\n  run(name);\n}\n"),
    ]);
}

#[test]
fn a_comment_above_a_javascript_file_with_arrow_functions_analyses_it_alone() {
    a_comment_analyses_one_file("javascript", "js", &[
        ("src/shell.js", SCRIPT_SHELL),
        ("src/main.js", "import { run } from './shell';\n\nexport function open(name) {\n  run(name);\n}\n"),
    ]);
}
