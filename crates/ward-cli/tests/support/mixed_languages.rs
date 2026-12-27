//! #1406: the two languages of a pair read each other's declarations (Java and Kotlin, TypeScript
//! and JavaScript), and a language a unit cannot read is no part of its key.

use super::{Edit, Project, configuration};

const RULES: &str = "java.close-resource\", \"kotlin.ignored-return-value";
const LENT: &str = "package shop\n\nclass Res : java.io.Closeable {\n    override fun close() {}\n}\n";
const PLAIN: &str = "package shop\n\nclass Res {\n    fun close() {}\n}\n";
const CHECKED: &str = "package shop;\n\npublic class Repo {\n    @CheckReturnValue\n    public int save(String x) {\n        return 1;\n    }\n}\n";
const UNCHECKED: &str = "package shop;\n\npublic class Repo {\n    public int save(String x) {\n        return 1;\n    }\n}\n";
const JVM: [(&str, &str); 5] = [
    ("src/main/kotlin/shop/Res.kt", LENT),
    ("src/main/java/shop/Repo.java", CHECKED),
    ("src/main/java/shop/CheckReturnValue.java", "package shop;\n\npublic @interface CheckReturnValue {}\n"),
    ("src/main/java/shop/Use.java", "package shop;\n\npublic class Use {\n    void run() {\n        Res res = new Res();\n    }\n}\n"),
    ("src/main/kotlin/shop/Run.kt", "package shop\n\nclass Run {\n    fun run(repo: Repo) {\n        repo.save(\"x\")\n    }\n}\n"),
];

fn project(files: &[(&str, &str)], rules: &str) -> Project {
    let project = Project::new(files);
    for (path, text) in &configuration("**/*", rules) {
        project.write(path, text);
    }
    project
}

/// The files with a finding, in the order of the report, after checking that a cold run agrees;
/// and how many files the warm run analysed.
fn found_in(warm: &Project, name: &str) -> (Vec<String>, usize) {
    let (found, analysed) = warm.check();
    assert_eq!(found, warm.cold().check().0, "{name}: warm and cold differ");
    let files = found.iter().map(|finding| {
        let parsed: serde_json::Value = serde_json::from_str(finding).expect("finding");
        parsed["file"].as_str().expect("file").rsplit('/').next().expect("name").to_owned()
    });
    let mut files: Vec<String> = files.collect();
    files.sort();
    (files, analysed)
}

/// An edit of a project and the files that have a finding after it.
type Change = (&'static str, Vec<Edit>, &'static [&'static str]);

/// Applies each change to `warm`, whose cache holds the run before it, and checks the findings
/// against a cold run and against what the change expects.
fn after_each(warm: &Project, changes: Vec<Change>) {
    for (name, edits, expected) in changes {
        edits.iter().for_each(|edit| warm.apply(edit));
        assert_eq!(found_in(warm, name).0, expected, "{name}");
    }
}

const RES_KT: &str = "src/main/kotlin/shop/Res.kt";
const RES_JAVA: &str = "src/main/java/shop/Res.java";
const REPO_JAVA: &str = "src/main/java/shop/Repo.java";
const REPO_KT: &str = "src/main/kotlin/shop/Repo.kt";
const OTHER_BODY: &str = "package shop\n\nclass Res : java.io.Closeable {\n    override fun close() {\n        System.gc()\n    }\n}\n";
const RES_IN_JAVA: &str = "package shop;\n\npublic class Res implements java.io.Closeable {\n    public void close() {}\n}\n";
const PLAIN_IN_JAVA: &str = "package shop;\n\npublic class Res {\n    public void close() {}\n}\n";
const OTHER_RETURN: &str = "package shop;\n\npublic class Repo {\n    @CheckReturnValue\n    public int save(String x) {\n        return 2;\n    }\n}\n";
const REPO_IN_KOTLIN: &str = "package shop\n\nclass Repo {\n    @CheckReturnValue\n    fun save(x: String): Int {\n        return 1\n    }\n}\n";

#[test]
fn java_and_kotlin_read_the_declarations_of_each_other_warm_and_cold() {
    let warm = project(&JVM, RULES);
    let both: &[&str] = &["Run.kt", "Use.java"];
    let (run, used): (&[&str], &[&str]) = (&["Run.kt"], &["Use.java"]);
    assert_eq!(found_in(&warm, "base").0, both);
    // What Java reads of the Kotlin class.
    after_each(&warm, vec![
        ("a comment above the Kotlin class", vec![Edit::Prepend(RES_KT, "// a note\n")], both),
        ("a body of the Kotlin class", vec![Edit::Write(RES_KT, OTHER_BODY)], both),
        ("the Kotlin class stops being a resource", vec![Edit::Write(RES_KT, PLAIN)], run),
        ("it is one again", vec![Edit::Write(RES_KT, LENT)], both),
        ("its file is removed", vec![Edit::Remove(RES_KT)], run),
        ("its file is added", vec![Edit::Write(RES_KT, LENT)], both),
        ("the class moves to Java", vec![Edit::Remove(RES_KT), Edit::Write(RES_JAVA, RES_IN_JAVA)], both),
        ("the Java class stops being a resource", vec![Edit::Write(RES_JAVA, PLAIN_IN_JAVA)], run),
        ("the class moves back to Kotlin", vec![Edit::Remove(RES_JAVA), Edit::Write(RES_KT, LENT)], both),
    ]);
    // What Kotlin reads of the Java class.
    after_each(&warm, vec![
        ("a comment above the Java class", vec![Edit::Prepend(REPO_JAVA, "// a note\n")], both),
        ("a body of the Java class", vec![Edit::Write(REPO_JAVA, OTHER_RETURN)], both),
        ("the Java method no longer asks for its result", vec![Edit::Write(REPO_JAVA, UNCHECKED)], used),
        ("it asks again", vec![Edit::Write(REPO_JAVA, CHECKED)], both),
        ("the Java file is removed", vec![Edit::Remove(REPO_JAVA)], used),
        ("the Java file is added", vec![Edit::Write(REPO_JAVA, CHECKED)], both),
        // The rule reads no annotation of a method that Kotlin declares, also in a Kotlin project.
        ("the class moves to Kotlin", vec![Edit::Remove(REPO_JAVA), Edit::Write(REPO_KT, REPO_IN_KOTLIN)], used),
        ("the class moves back to Java", vec![Edit::Remove(REPO_KT), Edit::Write(REPO_JAVA, CHECKED)], both),
    ]);
}

const LIBRARY: &str = "interface Uint8Array { sort(): this }\ninterface Array<T> { sort(): this; length: number; [n: number]: T }\n";
const PACKAGE: &str = "{\n  \"name\": \"shop\",\n  \"type\": \"module\"\n}\n";
const TYPED: &str = "export function bytes(): Uint8Array { return new Uint8Array(1); }\nexport function list(): number[] { return []; }\nexport function other(): Uint8Array { return new Uint8Array(1); }\n";
const TYPED_BODY: &str = "export function bytes(): Uint8Array { return new Uint8Array(2); }\nexport function list(): number[] { return [1]; }\nexport function other(): Uint8Array { return new Uint8Array(3); }\n";
const TYPED_LISTS: &str = "export function bytes(): Uint8Array { return new Uint8Array(1); }\nexport function list(): number[] { return []; }\nexport function other(): number[] { return []; }\n";
/// The declarations of `TYPED` without types, which JavaScript gives no result type.
const UNTYPED: &str = "export function bytes() { return new Uint8Array(1); }\nexport function list() { return []; }\nexport function other() { return new Uint8Array(1); }\n";
const BYTES_EXPORT: &str = "export { bytes as load } from './typed';\n";
const LIST_EXPORT: &str = "export { list as load } from './typed';\n";

#[test]
fn typescript_and_javascript_read_the_declarations_of_each_other_warm_and_cold() {
    let files = [
        ("package.json", PACKAGE),
        ("node_modules/typescript/lib/lib.esnext.full.d.ts", LIBRARY),
        ("src/typed.ts", TYPED),
        ("src/barrel.js", BYTES_EXPORT),
        ("src/use.ts", "import { load } from './barrel.js';\n\nload().sort();\n"),
        ("src/script.js", "import { other } from './typed';\n\nother().sort();\n"),
    ];
    let warm = project(&files, "typescript.require-array-sort-compare\", \"javascript.require-array-sort-compare");
    let none: &[&str] = &[];
    // A call whose type is unknown is reported, so a removed file leaves its readers with findings.
    let (script, used, both): (&[&str], &[&str], &[&str]) = (&["script.js"], &["use.ts"], &["script.js", "use.ts"]);
    assert!(found_in(&warm, "base").0.is_empty());
    // What JavaScript reads of the TypeScript declarations.
    after_each(&warm, vec![
        ("a comment above the TypeScript file", vec![Edit::Prepend("src/typed.ts", "// a note\n")], none),
        ("the bodies of the TypeScript file", vec![Edit::Write("src/typed.ts", TYPED_BODY)], none),
        ("the TypeScript function gives a list", vec![Edit::Write("src/typed.ts", TYPED_LISTS)], script),
        ("it gives bytes again", vec![Edit::Write("src/typed.ts", TYPED)], none),
        ("the TypeScript file is removed", vec![Edit::Remove("src/typed.ts")], both),
        ("the TypeScript file is added", vec![Edit::Write("src/typed.ts", TYPED)], none),
        ("the declarations move to JavaScript", vec![Edit::Remove("src/typed.ts"), Edit::Write("src/typed.js", UNTYPED)], both),
        ("they move back to TypeScript", vec![Edit::Remove("src/typed.js"), Edit::Write("src/typed.ts", TYPED)], none),
    ]);
    // What TypeScript reads of the JavaScript barrel.
    after_each(&warm, vec![
        ("a comment above the barrel", vec![Edit::Prepend("src/barrel.js", "// a note\n")], none),
        ("the JavaScript barrel exports the list", vec![Edit::Write("src/barrel.js", LIST_EXPORT)], used),
        ("it exports the bytes again", vec![Edit::Write("src/barrel.js", BYTES_EXPORT)], none),
        ("the barrel is removed", vec![Edit::Remove("src/barrel.js")], used),
        ("the barrel is added", vec![Edit::Write("src/barrel.js", BYTES_EXPORT)], none),
        ("the export of the list moves to TypeScript", vec![Edit::Remove("src/barrel.js"), Edit::Write("src/barrel.ts", LIST_EXPORT)], used),
        ("the TypeScript barrel exports the bytes", vec![Edit::Write("src/barrel.ts", BYTES_EXPORT)], none),
        ("it moves back to JavaScript", vec![Edit::Remove("src/barrel.ts"), Edit::Write("src/barrel.js", BYTES_EXPORT)], none),
    ]);
}

/// A request value that the file `caller` passes to a function that the file `sink`, of the
/// other language, hands to a process.
struct Injection {
    rules: &'static str,
    files: [(&'static str, &'static str); 2],
    /// The sink with a constant in place of the value.
    constant: &'static str,
    /// The sink with the function under another name.
    renamed: &'static str,
    /// The sink with another statement in its body.
    longer: &'static str,
    /// The caller with a constant in place of the request value.
    quiet: &'static str,
    /// The sink's file and text in the caller's language.
    moved: (&'static str, &'static str),
    /// The files with a finding once the sink is in the caller's language: the Java rules also
    /// report the sink of a Java file for what its Java callers pass.
    moved_found: &'static [&'static str],
}

/// The finding is reported in the caller, goes when the flow does and comes back with it.
fn follows(injection: &Injection, more: &[(&str, &str)]) {
    let [(caller, calls), (sink, sinks)] = injection.files;
    let files = [injection.files.as_slice(), more].concat();
    let warm = project(&files, injection.rules);
    let named = [caller.rsplit('/').next().expect("name")];
    assert_eq!(found_in(&warm, "base").0, named);
    let (moved, moved_text) = injection.moved;
    let (same, gone): (&[&str], &[&str]) = (&named, &[]);
    let steps: [(&str, Vec<Edit>, &[&str]); 12] = [
        ("a comment above the sink", vec![Edit::Prepend(sink, "// a note\n")], same),
        ("a comment above the caller", vec![Edit::Prepend(caller, "// a note\n")], same),
        ("a longer body of the sink", vec![Edit::Write(sink, injection.longer)], same),
        ("the sink runs a constant", vec![Edit::Write(sink, injection.constant)], gone),
        ("it runs the value again", vec![Edit::Write(sink, sinks)], same),
        ("the function is renamed", vec![Edit::Write(sink, injection.renamed)], gone),
        ("the name is back", vec![Edit::Write(sink, sinks)], same),
        ("the sink file is removed", vec![Edit::Remove(sink)], gone),
        ("the sink file is added", vec![Edit::Write(sink, sinks)], same),
        ("the function moves to the language of the caller", vec![Edit::Remove(sink), Edit::Write(moved, moved_text)], injection.moved_found),
        ("it moves back", vec![Edit::Remove(moved), Edit::Write(sink, sinks)], same),
        ("the caller passes a constant", vec![Edit::Write(caller, injection.quiet)], gone),
    ];
    for (name, edits, found) in steps {
        edits.iter().for_each(|edit| warm.apply(edit));
        assert_eq!(found_in(&warm, name).0, found, "{caller}, {name}");
    }
    warm.write(caller, calls);
    assert_eq!(found_in(&warm, "the request value again").0, named);
}

const JVM_RULES: &str = "java.command-injection\", \"kotlin.command-injection";

#[test]
fn a_java_injection_through_a_kotlin_function_is_the_same_warm_and_cold() {
    follows(&Injection {
        rules: JVM_RULES,
        files: [
            ("src/main/java/shop/Web.java", "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Web {\n    public void handle(HttpServletRequest request) throws Exception {\n        Shell.run(request.getParameter(\"cmd\"));\n    }\n}\n"),
            ("src/main/kotlin/shop/Shell.kt", "package shop\n\nobject Shell {\n    @JvmStatic\n    fun run(command: String) {\n        Runtime.getRuntime().exec(command)\n    }\n}\n"),
        ],
        constant: "package shop\n\nobject Shell {\n    @JvmStatic\n    fun run(command: String) {\n        Runtime.getRuntime().exec(\"ls\")\n    }\n}\n",
        renamed: "package shop\n\nobject Shell {\n    @JvmStatic\n    fun start(command: String) {\n        Runtime.getRuntime().exec(command)\n    }\n}\n",
        longer: "package shop\n\nobject Shell {\n    @JvmStatic\n    fun run(command: String) {\n        val line = command\n        Runtime.getRuntime().exec(line)\n    }\n}\n",
        quiet: "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Web {\n    public void handle(HttpServletRequest request) throws Exception {\n        Shell.run(\"ls\");\n    }\n}\n",
        moved: ("src/main/java/shop/Shell.java", "package shop;\n\npublic class Shell {\n    public static void run(String command) throws Exception {\n        Runtime.getRuntime().exec(command);\n    }\n}\n"),
        moved_found: &["Shell.java", "Web.java"],
    }, &[]);
}

#[test]
fn a_kotlin_injection_through_a_java_method_is_the_same_warm_and_cold() {
    follows(&Injection {
        rules: JVM_RULES,
        files: [
            ("src/main/kotlin/shop/Web.kt", "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nclass Web {\n    fun handle(request: HttpServletRequest) {\n        Shell.run(request.getParameter(\"cmd\"))\n    }\n}\n"),
            ("src/main/java/shop/Shell.java", "package shop;\n\npublic class Shell {\n    public static void run(String command) throws Exception {\n        Runtime.getRuntime().exec(command);\n    }\n}\n"),
        ],
        constant: "package shop;\n\npublic class Shell {\n    public static void run(String command) throws Exception {\n        Runtime.getRuntime().exec(\"ls\");\n    }\n}\n",
        renamed: "package shop;\n\npublic class Shell {\n    public static void start(String command) throws Exception {\n        Runtime.getRuntime().exec(command);\n    }\n}\n",
        longer: "package shop;\n\npublic class Shell {\n    public static void run(String command) throws Exception {\n        String line = command;\n        Runtime.getRuntime().exec(line);\n    }\n}\n",
        quiet: "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nclass Web {\n    fun handle(request: HttpServletRequest) {\n        Shell.run(\"ls\")\n    }\n}\n",
        moved: ("src/main/kotlin/shop/Shell.kt", "package shop\n\nobject Shell {\n    fun run(command: String) {\n        Runtime.getRuntime().exec(command)\n    }\n}\n"),
        moved_found: &["Web.kt"],
    }, &[]);
}

const NODE_RULES: &str = "typescript.command-injection\", \"javascript.command-injection";
const SINK_JS: &str = "import { exec } from 'node:child_process';\n\nexport function run(command) {\n  exec(command);\n}\n";
const SINK_TS: &str = "import { exec } from 'node:child_process';\n\nexport function run(command: string) {\n  exec(command);\n}\n";

#[test]
fn a_typescript_injection_through_a_javascript_function_is_the_same_warm_and_cold() {
    follows(&Injection {
        rules: NODE_RULES,
        files: [
            ("src/web.ts", "import express from 'express';\nimport { run } from './shell.js';\n\nconst app = express();\napp.get('/a', (req, res) => {\n  run(req.query.cmd);\n  res.end();\n});\n"),
            ("src/shell.js", SINK_JS),
        ],
        constant: "import { exec } from 'node:child_process';\n\nexport function run(command) {\n  exec('ls');\n}\n",
        renamed: "import { exec } from 'node:child_process';\n\nexport function start(command) {\n  exec(command);\n}\n",
        longer: "import { exec } from 'node:child_process';\n\nexport function run(command) {\n  const line = command;\n  exec(line);\n}\n",
        quiet: "import express from 'express';\nimport { run } from './shell.js';\n\nconst app = express();\napp.get('/a', (req, res) => {\n  run('ls');\n  res.end();\n});\n",
        moved: ("src/shell.ts", SINK_TS),
        moved_found: &["web.ts"],
    }, &[("package.json", PACKAGE)]);
}

#[test]
fn a_javascript_injection_through_a_typescript_function_is_the_same_warm_and_cold() {
    follows(&Injection {
        rules: NODE_RULES,
        files: [
            ("src/web.js", "import express from 'express';\nimport { run } from './shell';\n\nconst app = express();\napp.get('/a', (req, res) => {\n  run(req.query.cmd);\n  res.end();\n});\n"),
            ("src/shell.ts", SINK_TS),
        ],
        constant: "import { exec } from 'node:child_process';\n\nexport function run(command: string) {\n  exec('ls');\n}\n",
        renamed: "import { exec } from 'node:child_process';\n\nexport function start(command: string) {\n  exec(command);\n}\n",
        longer: "import { exec } from 'node:child_process';\n\nexport function run(command: string) {\n  const line = command;\n  exec(line);\n}\n",
        quiet: "import express from 'express';\nimport { run } from './shell';\n\nconst app = express();\napp.get('/a', (req, res) => {\n  run('ls');\n  res.end();\n});\n",
        moved: ("src/shell.js", SINK_JS),
        moved_found: &["web.js"],
    }, &[("package.json", PACKAGE)]);
}

#[test]
fn an_added_file_analyses_only_the_units_that_can_read_its_language() {
    let files = [JVM.as_slice(), &[("tools/one.py", "def one():\n    return 1\n")]].concat();
    let warm = project(&files, &format!("{RULES}\", \"python.path-injection"));
    let (base, _) = found_in(&warm, "base");
    warm.write("tools/two.py", "class Failure(Exception):\n    pass\n");
    assert_eq!(found_in(&warm, "a Python file"), (base.clone(), 2), "the two Python files are analysed: the modules of the project changed");
    warm.write("src/main/java/shop/Extra.java", "package shop;\n\npublic class Extra {\n}\n");
    assert_eq!(found_in(&warm, "a Java file"), (base, JVM.len() + 1), "the Java and Kotlin files read its class, the Python files do not");
}
