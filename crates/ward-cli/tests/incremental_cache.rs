//! #1201: a warm run, which reads the cache, reports what a cold run reports after every edit of a
//! sequence (a body edit that keeps the summaries, a summary change, a signature change, a file
//! added, renamed and removed), in every language whose taint rules follow calls into other files.
//! A body edit of a related file that changes no summary analyses only the edited file. TypeScript
//! and JavaScript units also read the declarations of the files around them, and their trees when
//! a markup rule runs (#1399; `support/typescript_reads.rs`).
//!
//! Each project also has a flow inside one file, so it finds something whatever crosses files. In
//! Kotlin, Rust and Swift the taint rules find no flow through the call into the other file
//! of these projects (nor did they before #1201), so there the summary change changes no finding.
#![forbid(unsafe_code)]

#[path = "support/copy_tree.rs"]
mod copy_tree;
#[path = "support/csharp_flag_summaries.rs"]
mod csharp_flag_summaries;
#[path = "support/edited_project.rs"]
mod edited_project;
#[path = "support/flow_entries.rs"]
mod flow_entries;
#[path = "support/jvm_inputs.rs"]
mod jvm_inputs;
#[path = "support/method_edits.rs"]
mod method_edits;
#[path = "support/mixed_languages.rs"]
mod mixed_languages;
#[path = "support/typescript_inputs.rs"]
mod typescript_inputs;
#[path = "support/typescript_reads.rs"]
mod typescript_reads;
#[path = "support/unnamed_functions.rs"]
mod unnamed_functions;
#[path = "support/ward_run.rs"]
mod ward_run;
use copy_tree::copy_tree;
use edited_project::{Edit, Project};
use std::fs;

/// One step of the sequence: its edits, and the most files a warm run may analyse after them.
struct Step {
    name: &'static str,
    edits: Vec<Edit>,
    analysed: Option<usize>,
}

fn configuration(glob: &str, rules: &str) -> [(String, String); 2] {
    [
        ("ward.toml".to_owned(), format!("version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"{glob}\"]\n")),
        ("ward-rules.toml".to_owned(), format!("version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"{rules}\"]\n")),
    ]
}

/// Runs the steps warm and cold and compares them; the base must find something and, where a flow
/// `crosses` files, the summary change must change it, so the cross-file analysis runs.
fn equivalent(language: &str, crosses: bool, configured: [(String, String); 2], files: &[(&str, &str)], steps: Vec<Step>) {
    let warm = Project::new(files);
    for (path, text) in &configured {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert!(!base.is_empty(), "{language}: the base project finds something");
    for step in steps {
        step.edits.iter().for_each(|edit| warm.apply(edit));
        let (found, analysed) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{language}, {}: warm and cold differ", step.name);
        if let Some(most) = step.analysed {
            assert!(analysed <= most, "{language}, {}: {analysed} files analysed, at most {most} expected", step.name);
        }
        if crosses && step.name == "summary" {
            assert_ne!(found, base, "{language}: the summary change changes the findings");
        }
        unchanged_run_builds_nothing(&warm, &found, &format!("{language}, {}", step.name));
    }
}

/// #1300: a run after no edit reads every outcome through the entry of the whole run, so it parses
/// no file for the graphs of the related files and reports what the run before it reported.
fn unchanged_run_builds_nothing(project: &Project, before: &[String], step: &str) {
    let (again, analysed, log) = project.run();
    assert_eq!(again, before, "{step}: an unchanged run reports the same");
    assert_eq!(analysed, 0, "{step}: an unchanged run analyses nothing");
    assert!(log.contains("event=run-entry outcome=hit"), "{step}: the run entry is read: {log}");
    assert!(!log.contains("event=related-components"), "{step}: no graph of a related file is built: {log}");
    assert!(!log.contains("event=related-tree-parsed") && !log.contains("event=facts_prefetch"), "{step}: no file is parsed and no facts work starts: {log}");
}

/// The sequence over a project whose `helper` file holds the sink, `edits` giving the helper's
/// text for each step: a body edit that keeps the summaries, a summary change, the base again, a
/// comment above it (#1395: it moves every place and analyses what a body edit does), a renamed
/// method, then a file added, the helper renamed and removed.
fn steps(helper: &'static str, renamed: &'static str, texts: [&'static str; 4], added: (&'static str, &'static str), body_analyses: Option<usize>) -> Vec<Step> {
    let [body, summary, base, signature] = texts;
    let comment = if helper.ends_with(".py") { "# a note\n" } else { "// a note\n" };
    vec![
        Step { name: "body", edits: vec![Edit::Write(helper, body)], analysed: body_analyses },
        Step { name: "summary", edits: vec![Edit::Write(helper, summary)], analysed: None },
        Step { name: "base", edits: vec![Edit::Write(helper, base)], analysed: None },
        Step { name: "comment", edits: vec![Edit::Prepend(helper, comment)], analysed: body_analyses },
        Step { name: "signature", edits: vec![Edit::Write(helper, signature)], analysed: None },
        Step { name: "add", edits: vec![Edit::Write(helper, base), Edit::Write(added.0, added.1)], analysed: None },
        Step { name: "rename", edits: vec![Edit::Rename(helper, renamed)], analysed: None },
        Step { name: "remove", edits: vec![Edit::Remove(renamed)], analysed: None },
    ]
}

fn pair(path: &str, text: &str) -> (String, String) {
    (path.to_owned(), text.to_owned())
}

fn with(files: &[(&'static str, &'static str)], extra: &[(String, String)]) -> Vec<(String, String)> {
    files.iter().map(|(path, text)| pair(path, text)).chain(extra.iter().cloned()).collect()
}

fn run(language: &str, glob: &str, rule: &str, files: Vec<(String, String)>, steps: Vec<Step>) {
    let borrowed: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
    let crosses = matches!(language, "python" | "java" | "typescript" | "csharp");
    equivalent(language, crosses, configuration(glob, rule), &borrowed, steps);
}

const PYTHON_WEB: &str = "from flask import request\n\nfrom files import read_file\n\n\ndef read():\n    return read_file(request.args.get(\"file\"))\n";
const PYTHON_BASE: &str = "def read_file(path):\n    with open(path) as handle:\n        return handle.read()\n";

#[test]
fn python_warm_and_cold_runs_agree_after_every_edit() {
    let files = with(&[("web.py", PYTHON_WEB), ("other.py", "def other():\n    return 1\n")], &[]);
    run(
        "python",
        "**/*.py",
        "python.path-injection",
        files.into_iter().chain([pair("files.py", PYTHON_BASE)]).collect(),
        steps(
            "files.py",
            "paths.py",
            [
                "def read_file(path):\n    unused = 3\n    with open(path) as handle:\n        return handle.read()\n",
                "import os\n\n\ndef read_file(path):\n    with open(os.path.basename(path)) as handle:\n        return handle.read()\n",
                PYTHON_BASE,
                "def load_file(path):\n    with open(path) as handle:\n        return handle.read()\n",
            ],
            ("extra.py", "def extra():\n    return 2\n"),
            Some(1),
        ),
    );
}

const PYTHON_KINDS_ENUM: &str = "from enum import Enum\n\n\nclass Kind(str, Enum):\n    small = \"small.webp\"\n";
const PYTHON_KINDS_PLAIN: &str = "class Kind(str):\n    pass\n";
const PYTHON_ROUTES: &str = "from fastapi import FastAPI\nfrom fastapi.responses import FileResponse\n\nfrom kinds import Kind\n\napp = FastAPI()\n\n\n@app.get(\"/raw/{name}\")\nasync def raw(name: str):\n    return FileResponse(name)\n\n\n@app.get(\"/kind/{kind}\")\nasync def typed(kind: Kind):\n    return FileResponse(kind.value)\n";

#[test]
fn python_enum_declared_in_another_file_is_part_of_the_cache_key() {
    let warm = Project::new(&[("kinds.py", PYTHON_KINDS_ENUM), ("routes.py", PYTHON_ROUTES)]);
    for (path, text) in &configuration("**/*.py", "python.path-injection") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert_eq!(base.len(), 1, "only the untyped route is reported: {base:?}");
    for (name, text) in [("plain class", PYTHON_KINDS_PLAIN), ("enum again", PYTHON_KINDS_ENUM)] {
        warm.write("kinds.py", text);
        let (found, _) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found.len(), if text == PYTHON_KINDS_ENUM { 1 } else { 2 }, "{name}: {found:?}");
    }
}

const PYTHON_NEVER_HOME: &str = "from typing import NoReturn\n\n\ndef fail(msg) -> NoReturn:\n    raise SystemExit(msg)\n";
const PYTHON_NEVER_PLAIN: &str = "def fail(msg):\n    raise SystemExit(msg)\n";
const PYTHON_NEVER_USER: &str = "from util import fail\n\n\ndef pick(kind):\n    if kind == \"a\":\n        value = 1\n    else:\n        fail(\"bad kind\")\n    return value\n";

#[test]
fn python_no_return_function_in_another_file_is_part_of_the_cache_key() {
    let warm = Project::new(&[("util.py", PYTHON_NEVER_HOME), ("app.py", PYTHON_NEVER_USER)]);
    for (path, text) in &configuration("**/*.py", "python.possibly-used-before-assignment") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert!(base.is_empty(), "the call ends the branch: {base:?}");
    for (name, text) in [("annotation removed", PYTHON_NEVER_PLAIN), ("annotation again", PYTHON_NEVER_HOME)] {
        warm.write("util.py", text);
        let (found, _) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found.len(), usize::from(text == PYTHON_NEVER_PLAIN), "{name}: {found:?}");
    }
}

const JAVA_LENDER: &str = "package shop;\n\npublic class Lender {\n    private java.io.Writer writer;\n\n    public java.io.Writer writer() {\n        return writer;\n    }\n\n    public static java.io.Reader over(String text) {\n        return new java.io.StringReader(text);\n    }\n}\n";
const JAVA_BORROWER: &str = "package shop;\n\npublic class Borrower {\n    void use(Lender lender, String text) throws Exception {\n        java.io.Writer out = lender.writer();\n        out.write(1);\n        java.io.Reader in = Lender.over(text);\n        in.read();\n    }\n}\n";

/// #1373: `close-resource` reads what the methods of another file give, so an edit that changes
/// it changes the findings of the file that calls them, and one that keeps it leaves that file
/// cached.
#[test]
fn java_what_another_files_method_gives_is_part_of_the_cache_key() {
    let (lender, borrower) = ("src/main/java/shop/Lender.java", "src/main/java/shop/Borrower.java");
    let warm = Project::new(&[(lender, JAVA_LENDER), (borrower, JAVA_BORROWER)]);
    for (path, text) in &configuration("**/*.java", "java.close-resource") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert!(base.is_empty(), "both values are lent or in memory: {base:?}");
    let kept = JAVA_LENDER.replace("return writer;", "System.gc();\n        return writer;");
    let fresh = JAVA_LENDER.replace("return writer;", "return new java.io.FileWriter(\"log\");");
    let fresh = fresh.replace("writer() {", "writer() throws Exception {");
    let opened = JAVA_LENDER.replace("new java.io.StringReader(text)", "new java.io.FileReader(text)");
    let opened = opened.replace("over(String text) {", "over(String text) throws Exception {");
    let edits = [("body", &kept, 0), ("fresh getter", &fresh, 1), ("base", &JAVA_LENDER.to_owned(), 0), ("opening factory", &opened, 1)];
    for (name, text, expected) in edits {
        warm.write(lender, text);
        let (found, analysed) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found.len(), expected, "{name}: {found:?}");
        if name == "body" {
            assert!(analysed <= 1, "{name}: only the edited file is analysed, not {analysed}");
        }
    }
}

const JAVA_WEB: &str = "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Web {\n    public void handle(HttpServletRequest request) throws Exception {\n        Shell.run(request.getParameter(\"cmd\"));\n    }\n}\n";
const JAVA_BASE: &str = "package shop;\n\npublic class Shell {\n    public static void run(String command) throws Exception {\n        String line = command;\n        Runtime.getRuntime().exec(line);\n    }\n}\n";

#[test]
fn java_warm_and_cold_runs_agree_after_every_edit() {
    let dir = "src/main/java/shop";
    let files = vec![
        pair(&format!("{dir}/Web.java"), JAVA_WEB),
        pair(&format!("{dir}/Other.java"), "package shop;\n\npublic class Other {\n    int size() {\n        return 1;\n    }\n}\n"),
        pair(&format!("{dir}/Shell.java"), JAVA_BASE),
    ];
    run(
        "java",
        "**/*.java",
        "java.command-injection",
        files,
        steps(
            "src/main/java/shop/Shell.java",
            "src/main/java/shop/Shell2.java",
            [
                "package shop;\n\npublic class Shell {\n    public static void run(String command) throws Exception {\n        int unused = 3;\n        String line = command;\n        Runtime.getRuntime().exec(line);\n    }\n}\n",
                "package shop;\n\npublic class Shell {\n    public static void run(String command) throws Exception {\n        String line = \"ls\";\n        Runtime.getRuntime().exec(line);\n    }\n}\n",
                JAVA_BASE,
                "package shop;\n\npublic class Shell {\n    public static void start(String command) throws Exception {\n        String line = command;\n        Runtime.getRuntime().exec(line);\n    }\n}\n",
            ],
            ("src/main/java/shop/Extra.java", "package shop;\n\npublic class Extra {\n}\n"),
            Some(1),
        ),
    );
}

/// #639: the file that holds the sink reports it for what its callers pass, so an edit of a caller
/// that changes the value changes the finding of the sink file, and one that only moves lines
/// leaves the sink file cached.
#[test]
fn java_sink_file_findings_follow_the_edits_of_its_callers() {
    let dir = "src/main/java/shop";
    let (web, shell) = (format!("{dir}/Web.java"), format!("{dir}/Shell.java"));
    let project = Project::new(&[(web.as_str(), JAVA_WEB), (shell.as_str(), JAVA_BASE)]);
    for (path, text) in &configuration("**/*.java", "java.command-injection") {
        project.write(path, text);
    }
    let (base, _) = project.check();
    assert_eq!(base.len(), 2, "the call and the sink are reported: {base:?}");
    let moved = JAVA_WEB.replace("public class Web {\n", "public class Web {\n    // a comment that moves the call\n");
    let constant = JAVA_WEB.replace("request.getParameter(\"cmd\")", "\"ls\"");
    let other_source = JAVA_WEB.replace("getParameter", "getHeader");
    let steps = [("moved", moved, Some(1), 2), ("constant", constant, None, 0), ("restored", JAVA_WEB.to_owned(), None, 2), ("other source", other_source, None, 2)];
    for (name, text, analysed_at_most, count) in steps {
        project.write(&web, &text);
        let (found, analysed) = project.check();
        let (cold, _) = project.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found.len(), count, "{name}: {found:?}");
        if let Some(most) = analysed_at_most {
            assert!(analysed <= most, "{name}: {analysed} files analysed, at most {most} expected");
        }
    }
}

const JAVA_RUNNER: &str = "package shop;\n\npublic interface Runner {\n    void run(String command) throws Exception;\n}\n";
const JAVA_PAGE: &str = "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Page {\n    Runner runner;\n\n    public void handle(HttpServletRequest request) throws Exception {\n        runner.run(request.getParameter(\"cmd\"));\n    }\n}\n";
const JAVA_EXECUTOR: &str = "package shop;\n\npublic class Executor implements Runner {\n    public void run(String command) throws Exception {\n        Runtime.getRuntime().exec(command);\n    }\n}\n";

/// A call through an interface reaches the files that implement it, which the closure finds by the
/// names of their `implements` clauses, stored with each file's entry.
#[test]
fn java_supertype_of_another_file_is_part_of_the_cache_key() {
    let (runner, page, executor) = ("src/main/java/shop/Runner.java", "src/main/java/shop/Page.java", "src/main/java/shop/Executor.java");
    let warm = Project::new(&[(runner, JAVA_RUNNER), (page, JAVA_PAGE), (executor, JAVA_EXECUTOR)]);
    for (path, text) in &configuration("**/*.java", "java.command-injection") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert!(!base.is_empty(), "the sink of the implementor is reached");
    let alone = JAVA_EXECUTOR.replace(" implements Runner", "");
    for (name, text) in [("supertype removed", alone.as_str()), ("supertype again", JAVA_EXECUTOR)] {
        warm.write(executor, text);
        let (found, _) = warm.check();
        assert_eq!(found, warm.cold().check().0, "{name}: warm and cold differ");
        assert_eq!(found == base, text == JAVA_EXECUTOR, "{name}: {found:?}");
    }
}

const KOTLIN_WEB: &str = "package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nclass Web {\n    fun handle(request: HttpServletRequest) {\n        Shell.run(request.getParameter(\"cmd\"))\n    }\n\n    fun direct(request: HttpServletRequest) {\n        Runtime.getRuntime().exec(request.getParameter(\"x\"))\n    }\n}\n";
const KOTLIN_BASE: &str = "package shop\n\nobject Shell {\n    fun run(command: String) {\n        val line = command\n        Runtime.getRuntime().exec(line)\n    }\n}\n";

#[test]
fn kotlin_warm_and_cold_runs_agree_after_every_edit() {
    let dir = "src/main/kotlin/shop";
    let files = vec![
        pair(&format!("{dir}/Web.kt"), KOTLIN_WEB),
        pair(&format!("{dir}/Other.kt"), "package shop\n\nclass Other {\n    fun size() = 1\n}\n"),
        pair(&format!("{dir}/Shell.kt"), KOTLIN_BASE),
    ];
    run(
        "kotlin",
        "**/*.kt",
        "kotlin.command-injection",
        files,
        steps(
            "src/main/kotlin/shop/Shell.kt",
            "src/main/kotlin/shop/Shell2.kt",
            [
                "package shop\n\nobject Shell {\n    fun run(command: String) {\n        val unused = 3\n        val line = command\n        Runtime.getRuntime().exec(line)\n    }\n}\n",
                "package shop\n\nobject Shell {\n    fun run(command: String) {\n        val line = \"ls\"\n        Runtime.getRuntime().exec(line)\n    }\n}\n",
                KOTLIN_BASE,
                "package shop\n\nobject Shell {\n    fun start(command: String) {\n        val line = command\n        Runtime.getRuntime().exec(line)\n    }\n}\n",
            ],
            ("src/main/kotlin/shop/Extra.kt", "package shop\n\nclass Extra\n"),
            Some(1),
        ),
    );
}

const CSHARP_WEB: &str = "using Microsoft.AspNetCore.Mvc;\n\nnamespace Shop;\n\npublic class ToolController : ControllerBase\n{\n    public void Archive()\n    {\n        var folder = Request.Query[\"folder\"];\n        Shell.Run(folder);\n    }\n\n    public void Direct()\n    {\n        var folder = Request.Query[\"folder\"];\n        System.Diagnostics.Process.Start(\"tar\", \"-cf backup.tar \" + folder);\n    }\n}\n";
const CSHARP_BASE: &str = "using System.Diagnostics;\n\nnamespace Shop;\n\npublic static class Shell\n{\n    public static void Run(string folder)\n    {\n        var line = folder;\n        Process.Start(\"tar\", \"-cf backup.tar \" + line);\n    }\n}\n";

#[test]
fn csharp_warm_and_cold_runs_agree_after_every_edit() {
    let files = vec![
        pair("Shop.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n"),
        pair("ToolController.cs", CSHARP_WEB),
        pair("Other.cs", "namespace Shop;\n\npublic class Other\n{\n    public int Size() => 1;\n}\n"),
        // Partial parts and a using that the type facts read across files.
        pair("Order.cs", "namespace Shop.Models;\n\npublic partial class Order\n{\n    public int Id;\n}\n"),
        pair("Order2.cs", "using Shop.Models;\n\nnamespace Shop;\n\npublic partial class Order\n{\n    private Other other;\n}\n\npublic class Basket\n{\n    private Order order;\n}\n"),
        pair("Shell.cs", CSHARP_BASE),
    ];
    run(
        "csharp",
        "**/*.cs",
        "csharp.command-injection",
        files,
        steps(
            "Shell.cs",
            "Shell2.cs",
            [
                "using System.Diagnostics;\n\nnamespace Shop;\n\npublic static class Shell\n{\n    public static void Run(string folder)\n    {\n        var unused = 3;\n        var line = folder;\n        Process.Start(\"tar\", \"-cf backup.tar \" + line);\n    }\n}\n",
                "using System.Diagnostics;\n\nnamespace Shop;\n\npublic static class Shell\n{\n    public static void Run(string folder)\n    {\n        var line = \"all\";\n        Process.Start(\"tar\", \"-cf backup.tar \" + line);\n    }\n}\n",
                CSHARP_BASE,
                "using System.Diagnostics;\n\nnamespace Shop;\n\npublic static class Shell\n{\n    public static void Start(string folder)\n    {\n        var line = folder;\n        Process.Start(\"tar\", \"-cf backup.tar \" + line);\n    }\n}\n",
            ],
            ("Extra.cs", "namespace Shop;\n\npublic class Extra\n{\n}\n"),
            Some(1),
        ),
    );
}

const CSHARP_KEYS: &str = "namespace Shop;\n\npublic static class Keys\n{\n    public const string Prefix = \"a:\";\n\n    public static int Size() => 1;\n}\n";

/// A `const` another file reads is a declaration of the project: editing its value re-keys the
/// files that may read it, and editing only a body does not.
#[test]
fn csharp_constant_declared_in_another_file_is_part_of_the_cache_key() {
    let warm = Project::new(&[
        ("Shop.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n"),
        ("Keys.cs", CSHARP_KEYS),
        ("Use.cs", "namespace Shop;\n\npublic class Use\n{\n    private string key = Keys.Prefix + \"x\";\n}\n"),
        ("Shell.cs", CSHARP_BASE),
    ]);
    // A rule that reads type facts is selected, so the project digest is part of the key.
    for (path, text) in &configuration("**/*.cs", "csharp.command-injection\", \"csharp.member-could-be-static") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    let body = CSHARP_KEYS.replace("=> 1", "=> 2");
    let value = CSHARP_KEYS.replace("a:", "b:");
    for (name, text, analysed) in [("body", body.as_str(), Some(1)), ("value", value.as_str(), Some(3)), ("restored", CSHARP_KEYS, None)] {
        warm.write("Keys.cs", text);
        let (found, count) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found, base, "{name}: the findings do not depend on the constant");
        assert!(analysed.is_none_or(|expected| expected == count), "{name}: {count} files analysed");
    }
}

/// What the project does with an internal class, read from the bodies and the base lists of other
/// files, is part of the cache key: a derived class or a `new` in another file silences a finding of
/// this file, and removing it brings the finding back.
#[test]
fn csharp_use_of_a_class_in_another_file_is_part_of_the_cache_key() {
    let warm = Project::new(&[
        ("Shop.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n"),
        ("Lonely.cs", "namespace Shop;\n\ninternal class Lonely\n{\n}\n"),
        ("Other.cs", "namespace Shop;\n\ninternal sealed class Other\n{\n}\n"),
    ]);
    for (path, text) in &configuration("**/*.cs", "csharp.internal-type-not-sealed\", \"csharp.uninstantiated-internal-class") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert!(base.len() >= 2, "the lone class is reported by both rules: {base:?}");
    let derived = "namespace Shop;\n\ninternal sealed class Other : Lonely\n{\n}\n";
    let created = "namespace Shop;\n\ninternal sealed class Other\n{\n    public object Make() => new Lonely();\n}\n";
    let friend = "using System.Runtime.CompilerServices;\n\n[assembly: InternalsVisibleTo(\"Shop.Tests\")]\n\nnamespace Shop;\n\ninternal sealed class Other\n{\n}\n";
    for (name, text, quieter) in [("derived", derived, true), ("created", created, true), ("friend", friend, true), ("restored", "namespace Shop;\n\ninternal sealed class Other\n{\n}\n", false)] {
        warm.write("Other.cs", text);
        let (found, _) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found.len() < base.len(), quieter, "{name}: {found:?}");
    }
}

const CSHARP_PROJECT: &str = "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n";

/// Warm and cold runs agree after the file `changed` is edited to each of `edits`, and the number of
/// findings of `rule` is `fewer` than before for the edit that says so.
fn csharp_cross_file_edit(rule: &str, files: &[(&str, &str)], changed: &str, edits: &[(&str, &str, bool)]) {
    let warm = Project::new(files);
    for (path, text) in &configuration("**/*.cs", rule) {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert!(!base.is_empty(), "the rule reports before any edit: {base:?}");
    for (name, text, quieter) in edits {
        warm.write(changed, text);
        let (found, _) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found.len() < base.len(), *quieter, "{name}: {found:?}");
    }
}

/// A fact about the whole assembly, written in another file, decides the finding of the first file.
#[test]
fn csharp_flag_passed_in_another_file_is_part_of_the_cache_key() {
    let files = [
        ("Printer.cs", "namespace App;\n\npublic class Printer\n{\n    public void Print(bool loud)\n    {\n        if (loud) { }\n    }\n}\n"),
        ("Caller.cs", "namespace App;\n\npublic class Caller\n{\n    public void Run(Printer printer, bool given)\n    {\n        printer.Print(given);\n    }\n}\n"),
    ];
    flag_passed_by_the_caller("**/*.cs", "csharp.flag-parameter-only-selects-branch", &files, ("Print(given)", "Print(true)"));
}

/// The flag parameter of the first file is reported once the second file, the only one edited, passes
/// a literal for it, and no longer once it stops; warm and cold runs agree.
fn flag_passed_by_the_caller(glob: &str, rule: &str, files: &[(&str, &str); 2], (given, literal): (&str, &str)) {
    let project = Project::new(files);
    for (path, text) in &configuration(glob, rule) {
        project.write(path, text);
    }
    assert!(project.check().0.is_empty(), "no literal is passed yet");
    let (caller, base) = files[1];
    let flagged = base.replace(given, literal);
    for (text, reported) in [(flagged.as_str(), true), (base, false)] {
        project.write(caller, text);
        let (warm, _) = project.check();
        assert_eq!(warm, project.cold().check().0, "warm and cold differ");
        assert_eq!(!warm.is_empty(), reported, "{warm:?}");
    }
}

#[test]
fn csharp_assembly_attribute_in_another_file_is_part_of_the_cache_key() {
    let plain = "namespace Shop;\n\npublic class Later\n{\n}\n";
    let written = "[assembly: System.CLSCompliant(true)]\n[assembly: System.Runtime.InteropServices.ComVisible(false)]\n\nnamespace Shop;\n\npublic class Later\n{\n}\n";
    let files = [("Shop.csproj", CSHARP_PROJECT), ("A.cs", "namespace Shop;\n\npublic class First\n{\n}\n"), ("B.cs", plain)];
    csharp_cross_file_edit("csharp.assembly-attribute-missing", &files, "B.cs", &[("written", written, true), ("restored", plain, false)]);
}

/// Whether the type of a field is serializable is read in the file that declares the type.
#[test]
fn csharp_serializable_mark_in_another_file_is_part_of_the_cache_key() {
    let order = "using System;\n\nnamespace Shop;\n\n[Serializable]\npublic class Order\n{\n    private Item first;\n}\n";
    let plain = "namespace Shop;\n\npublic class Item\n{\n}\n";
    let marked = "namespace Shop;\n\n[System.Serializable]\npublic class Item\n{\n}\n";
    let files = [("Shop.csproj", CSHARP_PROJECT), ("Order.cs", order), ("Item.cs", plain)];
    csharp_cross_file_edit("csharp.non-serializable-field", &files, "Item.cs", &[("marked", marked, true), ("restored", plain, false)]);
}

/// The conversion operators of a type decide whether a cast of it hides a second cast.
#[test]
fn csharp_conversion_operator_in_another_file_is_part_of_the_cache_key() {
    let types = "namespace Shop;\n\npublic class Base\n{\n}\n\npublic class Derived : Base\n{\n}\n\npublic class Castable\n{\n    public static explicit operator Base(Castable value) => new Base();\n}\n";
    let removed = types.replace("    public static explicit operator Base(Castable value) => new Base();\n", "");
    let user = "namespace Shop;\n\npublic class Use\n{\n    public Derived Run(Castable item) => (Derived)item;\n}\n";
    let files = [("Shop.csproj", CSHARP_PROJECT), ("Use.cs", user), ("Types.cs", types)];
    csharp_cross_file_edit("csharp.hidden-explicit-cast-in-source", &files, "Types.cs", &[("removed", removed.as_str(), true), ("restored", types, false)]);
}

const RUST_MAIN: &str = "mod shell;\nmod other;\n\nfn main() {\n    shell::run(std::env::args().nth(1).unwrap());\n}\n\nfn direct() {\n    let program = std::env::args().nth(2).unwrap();\n    std::process::Command::new(program).status().unwrap();\n}\n";
const RUST_BASE: &str = "use std::process::Command;\n\npub fn run(text: String) {\n    let line = text;\n    Command::new(line).status().unwrap();\n}\n";

#[test]
fn rust_warm_and_cold_runs_agree_after_every_edit() {
    let files = vec![
        pair("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        pair("src/main.rs", RUST_MAIN),
        pair("src/other.rs", "pub fn size() -> usize {\n    1\n}\n"),
        pair("src/shell.rs", RUST_BASE),
    ];
    run(
        "rust",
        "**/*.rs",
        "rust.command-injection",
        files,
        steps(
            "src/shell.rs",
            "src/shell2.rs",
            [
                "use std::process::Command;\n\npub fn run(text: String) {\n    let unused = 3;\n    let line = text;\n    Command::new(line).status().unwrap();\n}\n",
                "use std::process::Command;\n\npub fn run(text: String) {\n    let line = String::from(\"ls\");\n    Command::new(line).status().unwrap();\n}\n",
                RUST_BASE,
                "use std::process::Command;\n\npub fn start(text: String) {\n    let line = text;\n    Command::new(line).status().unwrap();\n}\n",
            ],
            ("src/extra.rs", "pub fn extra() {}\n"),
            Some(1),
        ),
    );
}

const RUST_CALLER: &str = "mod util;\n\nfn main() {\n    let mut n = 1;\n    util::read(&mut n);\n}\n";
const RUST_SHARED_PARAMETER: &str = "pub fn read(value: &u32) -> u32 {\n    *value\n}\n";
const RUST_MUTABLE_PARAMETER: &str = "pub fn read(value: &mut u32) -> u32 {\n    *value\n}\n";

#[test]
fn rust_signature_declared_in_another_file_is_part_of_the_cache_key() {
    let warm = Project::new(&[
        ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/main.rs", RUST_CALLER),
        ("src/util.rs", RUST_SHARED_PARAMETER),
    ]);
    for (path, text) in &configuration("**/*.rs", "rust.unnecessary-mut-passed") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert_eq!(base.len(), 1, "the callee takes a shared reference: {base:?}");
    for (name, text, count) in [("mutable parameter", RUST_MUTABLE_PARAMETER, 0), ("shared again", RUST_SHARED_PARAMETER, 1)] {
        warm.write("src/util.rs", text);
        let (found, _) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found.len(), count, "{name}: {found:?}");
    }
}

const RUST_POINTER_UTIL: &str = "pub(crate) struct Meter;\n\nimpl Meter {\n    pub(crate) fn size(names: Vec<String>) -> usize {\n        names.len()\n    }\n}\n\npub(crate) fn count(names: Vec<String>) -> usize {\n    names.len()\n}\n";
const RUST_POINTER_CALLS: &str = "mod util;\n\nfn main() {\n    util::count(vec![]);\n    util::Meter::size(vec![]);\n}\n";

/// A function pointer taken to a function of another file fixes its signature, so the parameter
/// is no finding any more: taking it, and dropping it again, changes the key of the file that
/// declares the function, for a function and for a method alike.
#[test]
fn rust_function_pointer_in_another_file_is_part_of_the_cache_key() {
    let warm = Project::new(&[
        ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/main.rs", RUST_POINTER_CALLS),
        ("src/util.rs", RUST_POINTER_UTIL),
    ]);
    for (path, text) in &configuration("**/*.rs", "rust.needless-pass-by-value") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert_eq!(base.len(), 2, "both parameters are only read: {base:?}");
    let function = RUST_POINTER_CALLS.replace("util::count(vec![]);", "let _: fn(Vec<String>) -> usize = util::count;");
    let method = RUST_POINTER_CALLS.replace("util::Meter::size(vec![]);", "let _ = util::Meter::size as fn(Vec<String>) -> usize;");
    let both = function.replace("util::Meter::size(vec![]);", "let _ = util::Meter::size as fn(Vec<String>) -> usize;");
    for (name, text, count) in [("function pointer", function.as_str(), 1), ("method pointer", method.as_str(), 1), ("both", both.as_str(), 0), ("calls again", RUST_POINTER_CALLS, 2)] {
        warm.write("src/main.rs", text);
        let (found, _) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found.len(), count, "{name}: {found:?}");
    }
}

const RUST_NAMES_MAIN: &str = "use std::rc::Rc;\n\nmod user;\nmod util;\n\nfn main() {\n    user::go();\n}\n\nfn forgotten() {}\n";
const RUST_NAMES_UTIL: &str = "pub(crate) fn helper() -> u8 {\n    1\n}\n";
const RUST_NAMES_USER: &str = "pub(crate) fn go() -> usize {\n    let shared = super::Rc::new(crate::util::helper());\n    usize::from(*shared)\n}\n";

/// The compiler's facts of a file read the names that other files spell: an item or import of one
/// file that another file stops using, or starts using, is a finding of the first, so it changes
/// the first file's key and only a body edit that spells no such name leaves every key as it was.
#[test]
fn rust_name_used_in_another_file_is_part_of_the_cache_key() {
    let warm = Project::new(&[
        ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/main.rs", RUST_NAMES_MAIN),
        ("src/util.rs", RUST_NAMES_UTIL),
        ("src/user.rs", RUST_NAMES_USER),
    ]);
    for (path, text) in &configuration("**/*.rs", "rust.unused-imports\", \"rust.dead-code") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert_eq!(base.len(), 1, "only the item nothing calls is reported: {base:?}");
    let body = RUST_NAMES_USER.replace("usize::from(*shared)", "usize::from(*shared) + 0");
    let without_helper = "pub(crate) fn go() -> usize {\n    let shared = super::Rc::new(1u8);\n    usize::from(*shared)\n}\n";
    let without_rc = "pub(crate) fn go() -> usize {\n    let shared = Box::new(crate::util::helper());\n    usize::from(*shared)\n}\n";
    let signature = RUST_NAMES_UTIL.replace("-> u8", "-> u16");
    let sequence: [(&str, &str, &str, Option<usize>, usize); 5] = [
        ("body", "src/user.rs", body.as_str(), Some(1), 1),
        ("without the helper", "src/user.rs", without_helper, Some(3), 2),
        ("with the helper again", "src/user.rs", RUST_NAMES_USER, Some(3), 1),
        ("without the import", "src/user.rs", without_rc, Some(3), 2),
        ("signature", "src/util.rs", signature.as_str(), None, 2),
    ];
    for (name, path, text, most, count) in sequence {
        warm.write(path, text);
        let (found, analysed) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found.len(), count, "{name}: {found:?}");
        assert!(most.is_none_or(|most| analysed <= most), "{name}: {analysed} files analysed, at most {most:?} expected");
    }
}

const RUST_MANIFEST: &str = "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

/// Runs `edits` over a project warm and cold and returns the number of findings after each.
fn rust_edits(files: &[(&str, &str)], edits: &[(&str, &str, &str)]) -> Vec<usize> {
    let warm = Project::new(files);
    for (path, text) in &configuration("**/*.rs", "rust.unused-imports\", \"rust.dead-code") {
        warm.write(path, text);
    }
    warm.check();
    edits
        .iter()
        .map(|(name, path, text)| {
            warm.write(path, text);
            let (found, _) = warm.check();
            let (cold, _) = warm.cold().check();
            assert_eq!(found, cold, "{name}: warm and cold differ");
            found.len()
        })
        .collect()
}

/// The minimum Rust version of a package decides whether a lint may suggest `as_chunks` (1.88), so the
/// `rust-version` of the manifest is part of the key of every file of the package.
#[test]
fn rust_minimum_version_in_the_manifest_is_part_of_the_cache_key() {
    let manifest = |version: &str| format!("[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{version}");
    let lib = "pub fn words(bytes: &[u8]) -> usize {\n    bytes.chunks_exact(4).count()\n}\n";
    let old = manifest("rust-version = \"1.80\"\n");
    let warm = Project::new(&[("Cargo.toml", old.as_str()), ("src/lib.rs", lib)]);
    for (path, text) in &configuration("**/*.rs", "rust.chunks-exact-to-as-chunks") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert!(base.is_empty(), "as_chunks is newer than the package supports: {base:?}");
    for (name, version, count) in [("new enough", "rust-version = \"1.88\"\n", 1), ("old again", "rust-version = \"1.80\"\n", 0), ("no version", "", 1)] {
        warm.write("Cargo.toml", &manifest(version));
        let (found, _) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found.len(), count, "{name}: {found:?}");
    }
}

/// #1286: the compiler's facts of a file are kept apart from the rule results. A change of the
/// rules reads them and does not load the analyzer; an edit of a file, of a declaration it reads
/// or of the manifest computes the facts of the files it changes again.
#[test]
fn rust_rule_change_reuses_the_facts_and_a_fact_input_change_computes_them_again() {
    let files = [("Cargo.toml", RUST_MANIFEST), ("src/main.rs", RUST_NAMES_MAIN), ("src/util.rs", RUST_NAMES_UTIL), ("src/user.rs", RUST_NAMES_USER)];
    let warm = Project::new(&files);
    let select = |rules: &str| configuration("**/*.rs", rules).iter().for_each(|(path, text)| warm.write(path, text));
    select("rust.unused-imports\", \"rust.unnecessary-mut-passed");
    let (_, _, first) = warm.run();
    if first.contains("event=rust_facts_unavailable") {
        return;
    }
    assert!(first.contains("event=rust_facts_loaded"), "a first run loads the analyzer: {first}");
    select("rust.unused-imports\", \"rust.unnecessary-mut-passed\", \"rust.dead-code");
    let (found, analysed, log) = warm.run();
    assert!(analysed > 0, "the rules changed, so the results are computed again");
    assert!(log.contains("event=rust_facts_cache outcome=hit"), "{log}");
    for event in ["event=rust_facts_cache outcome=miss", "event=rust_facts_loaded", "event=rust_facts_prefetch_started"] {
        assert!(!log.contains(event), "a rule change must not compute the facts again ({event}): {log}");
    }
    assert_eq!(found, warm.cold().check().0, "the rules on cached facts give the findings of a cold run");
    let signature = RUST_NAMES_UTIL.replace("-> u8", "-> u16");
    let edits = [("src/user.rs", RUST_NAMES_USER.replace("usize::from(*shared)", "usize::from(*shared) + 0")), ("src/util.rs", signature)];
    for (path, text) in edits {
        warm.write(path, &text);
        let (found, _, log) = warm.run();
        assert!(log.contains("event=rust_facts_cache outcome=miss") && log.contains("event=rust_facts_loaded"), "{path}: the facts of a changed file are computed again: {log}");
        assert_eq!(found, warm.cold().check().0, "{path}: cached and fresh facts give the same findings");
    }
    warm.write("Cargo.toml", &format!("{RUST_MANIFEST}rust-version = \"1.70\"\n"));
    let (found, _, log) = warm.run();
    assert!(log.contains("event=rust_facts_cache outcome=miss"), "a manifest edit computes the facts again: {log}");
    assert_eq!(found, warm.cold().check().0);
}

/// A file that another file includes with `include!` is part of the including file: what the
/// included file spells changes the including file's findings, so it changes its key.
#[test]
fn rust_file_included_by_another_is_part_of_the_cache_key() {
    let main = "use std::rc::Rc;\n\ninclude!(\"made.rs\");\n\nfn main() {\n    let _ = made();\n}\n";
    let uses_rc = "fn made() -> Rc<u8> {\n    Rc::new(1)\n}\n";
    let no_rc = "fn made() -> u8 {\n    1\n}\n";
    let counts = rust_edits(
        &[("Cargo.toml", RUST_MANIFEST), ("src/main.rs", main), ("src/made.rs", uses_rc)],
        &[("without the name", "src/made.rs", no_rc), ("with the name again", "src/made.rs", uses_rc), ("without it, once more", "src/made.rs", no_rc)],
    );
    assert_eq!(counts, [1, 0, 1], "the import is used only while the included file spells its name");
}

/// A `#[macro_export]` macro written inside a function body is visible to the other files, so its
/// text is part of every key, whether or not the analyzer expands it (`surface.rs` has the key
/// tests). The names its body spells count as used (#1328), so the edit changes the findings too.
#[test]
fn rust_macro_exported_from_a_function_body_is_part_of_the_cache_key() {
    let main = "use std::rc::Rc;\n\nmod user;\nmod setup;\n\nfn main() {\n    user::go();\n}\n";
    let setup = |body: &str| format!("pub(crate) fn install() {{\n    #[macro_export]\n    macro_rules! shared {{\n        () => {{ {body} }};\n    }}\n}}\n");
    let user = "pub(crate) fn go() -> u8 {\n    crate::shared!()\n}\n";
    let uses_rc = setup("*Rc::new(1u8)");
    let no_rc = setup("1u8");
    let counts = rust_edits(
        &[("Cargo.toml", RUST_MANIFEST), ("src/main.rs", main), ("src/setup.rs", uses_rc.as_str()), ("src/user.rs", user)],
        &[("macro without the name", "src/setup.rs", no_rc.as_str()), ("macro with the name again", "src/setup.rs", uses_rc.as_str())],
    );
    assert_eq!(counts, [2, 1], "a name a macro body spells counts as used, so the import is unused only while the body does not name it");
}

const SWIFT_APP: &str = "import Foundation\nimport Core\n\nfunc open(_ url: URL) {\n    runCommand(url.query ?? \"\")\n}\n\nfunc direct(_ url: URL) {\n    let command = url.query ?? \"\"\n    system(command)\n}\n";
const SWIFT_BASE: &str = "import Foundation\n\npublic func runCommand(_ command: String) {\n    let line = command\n    system(line)\n}\n";

#[test]
fn swift_warm_and_cold_runs_agree_after_every_edit() {
    let files = vec![
        pair("Package.swift", "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Shop\",\n    targets: [\n        .target(name: \"Core\"),\n        .executableTarget(name: \"App\", dependencies: [\"Core\"]),\n    ]\n)\n"),
        pair("Sources/App/main.swift", SWIFT_APP),
        pair("Sources/Core/Other.swift", "public func size() -> Int {\n    return 1\n}\n"),
        pair("Sources/Core/Shell.swift", SWIFT_BASE),
    ];
    run(
        "swift",
        "**/*.swift",
        "swift.command-injection",
        files,
        steps(
            "Sources/Core/Shell.swift",
            "Sources/Core/Shell2.swift",
            [
                "import Foundation\n\npublic func runCommand(_ command: String) {\n    let unused = 3\n    let line = command\n    system(line)\n}\n",
                "import Foundation\n\npublic func runCommand(_ command: String) {\n    let line = \"ls\"\n    system(line)\n}\n",
                SWIFT_BASE,
                "import Foundation\n\npublic func startCommand(_ command: String) {\n    let line = command\n    system(line)\n}\n",
            ],
            ("Sources/Core/Extra.swift", "public struct Extra {}\n"),
            Some(1),
        ),
    );
}

const TYPESCRIPT_WEB: &str = "import { run } from './shell';\n\nexport function handle(req) {\n  run(req.query.cmd);\n}\n";
const TYPESCRIPT_BASE: &str = "import { exec } from 'child_process';\n\nexport function run(command: string) {\n  const line = command;\n  exec(line);\n}\n";

const SWIFT_READER: &str = "import Foundation\n\nstruct Bag: Sequence, IteratorProtocol {\n    func next() -> Int? { nil }\n}\n\nlet numbers = [1, 2].map { $0 }\nlet kept = Bag().map { $0 }\n\nfunc list(tool: String) {\n    let process = Process()\n    process.launchPath = \"/bin/sh\"\n    process.arguments = [\"-c\", tool]\n    process.launch()\n}\n";
const SWIFT_OTHER: &str = "struct Shelf {\n    func size() -> Int {\n        return 1\n    }\n}\n";

/// #1361: what the type facts of a Swift file read of the others is part of the key of that file
/// alone, so an edit analyses the edited file and the files that name a type it declares
/// differently, and no other. The log names them.
#[test]
fn swift_edits_analyse_the_edited_file_and_the_readers_of_its_declarations() {
    let project = Project::new(&[
        ("Sources/App/Reader.swift", SWIFT_READER),
        ("Sources/App/Other.swift", SWIFT_OTHER),
        ("Sources/App/Plain.swift", "func plain() -> Int {\n    return 2\n}\n"),
    ]);
    for (path, text) in &configuration("**/*.swift", "swift.typesafe-array-init\", \"swift.command-injection\", \"swift.flag-parameter-only-selects-branch") {
        project.write(path, text);
    }
    let (base, analysed, log) = project.run();
    assert!(!base.is_empty() && analysed == 3, "{base:?}, {analysed} files analysed");
    assert!(log.contains("event=swift-types files=3 parsed=3 cached=0"), "{log}");
    assert!(!log.contains("event=files-analysed-again"), "a cold run analyses every file: {log}");
    let (other, reader) = ("Sources/App/Other.swift", "Sources/App/Reader.swift");
    let edited = |text: &str| SWIFT_OTHER.replace("struct Shelf", text);
    for (step, text, analysed_again) in [
        ("comment", SWIFT_OTHER.to_owned() + "// a comment\n", vec![other]),
        ("body", SWIFT_OTHER.replace("return 1", "let count = 2\n        return count"), vec![other]),
        ("a declaration no other file names", edited("class Crate {}\n\nstruct Shelf"), vec![other]),
        ("a declaration another file names", edited("struct Bag {}\n\nstruct Shelf"), vec![other, reader]),
        ("a comment by that declaration", edited("// a comment\nstruct Bag {}\n\nstruct Shelf"), vec![other]),
        // The reader reads what it read at first, so its first outcome is still in the cache.
        ("that declaration removed", SWIFT_OTHER.to_owned() + "// the end\n", vec![other]),
    ] {
        project.write(other, &text);
        let (found, analysed, log) = project.run();
        let (cold, _) = project.cold().check();
        assert_eq!(found, cold, "{step}: warm and cold differ");
        assert_eq!(found != base, step.contains("another file names") || step.contains("by that"), "{step}: {found:?}");
        assert_eq!(analysed, analysed_again.len(), "{step}: {log}");
        assert!(log.contains(&format!("event=files-analysed-again files={analysed} unnamed=0 paths={analysed_again:?}")), "{step}: {log}");
        assert!(log.contains("event=swift-types files=3 parsed=1 cached=2"), "{step}: only the edited file is parsed for the types: {log}");
    }
}

#[test]
fn swift_flag_passed_in_another_file_is_part_of_the_cache_key() {
    let files = [
        ("Printer.swift", "final class Printer {\n    func show(loud: Bool) {\n        if loud {}\n    }\n}\n"),
        ("Caller.swift", "final class Caller {\n    func run(printer: Printer, given: Bool) {\n        printer.show(loud: given)\n    }\n}\n"),
    ];
    flag_passed_by_the_caller("**/*.swift", "swift.flag-parameter-only-selects-branch", &files, ("loud: given", "loud: true"));
}

#[test]
fn swift_flag_passed_through_a_singleton_is_part_of_the_cache_key() {
    let files = [
        ("Printer.swift", "final class Printer {\n    static let shared = Printer()\n\n    func show(loud: Bool) {\n        if loud {}\n    }\n}\n"),
        ("Caller.swift", "final class Caller {\n    func run(given: Bool) {\n        Printer.shared.show(loud: given)\n    }\n}\n"),
    ];
    flag_passed_by_the_caller("**/*.swift", "swift.flag-parameter-only-selects-branch", &files, ("loud: given", "loud: true"));
}

/// #1406: methods added, changed, renamed and removed and a call cycle closed and opened in a
/// file that the sink file calls: the rules share one project pass, and a warm run reports what a
/// cold one does.
#[test]
fn warm_and_cold_runs_agree_after_methods_of_a_called_file_change() {
    for language in &method_edits::METHOD_EDITS {
        let name = language.name;
        let files = [language.fixed, &[language.caller, (language.steps, language.base)]].concat();
        let warm = Project::new(&files);
        for (path, text) in &configuration(language.glob, language.rule) {
            warm.write(path, text);
        }
        let (base, _) = warm.check();
        assert!(!base.is_empty(), "{name}: the base project finds the flow");
        for (step, text) in language.edits {
            warm.write(language.steps, text);
            let (found, _) = warm.check();
            assert_eq!(found, warm.cold().check().0, "{name}, {step}: warm and cold differ");
            if step == method_edits::CLEAN {
                assert!(found.is_empty(), "{name}, {step}: no flow is left: {found:?}");
            }
        }
    }
}

#[test]
fn typescript_warm_and_cold_runs_agree_after_every_edit() {
    let files = vec![
        pair("package.json", "{\n  \"name\": \"shop\",\n  \"type\": \"module\"\n}\n"),
        pair("src/web.ts", TYPESCRIPT_WEB),
        pair("src/other.ts", "export function size() {\n  return 1;\n}\n"),
        pair("src/shell.ts", TYPESCRIPT_BASE),
    ];
    run(
        "typescript",
        "**/*.ts",
        "typescript.command-injection",
        files,
        steps(
            "src/shell.ts",
            "src/shell2.ts",
            [
                "import { exec } from 'child_process';\n\nexport function run(command: string) {\n  const unused = 3;\n  const line = command;\n  exec(line);\n}\n",
                "import { exec } from 'child_process';\n\nexport function run(command: string) {\n  const line = 'ls';\n  exec(line);\n}\n",
                TYPESCRIPT_BASE,
                "import { exec } from 'child_process';\n\nexport function start(command: string) {\n  const line = command;\n  exec(line);\n}\n",
            ],
            ("src/extra.ts", "export const extra = 2;\n"),
            None,
        ),
    );
}

/// #1384: a helper of another file that escapes markup cleans the value for a page, also through a
/// second file, and not for `eval`; an edit that leaves a character raw is read by a warm run.
#[test]
fn typescript_markup_escape_of_another_file_is_part_of_the_cache_key() {
    let escape = "export function escapeText(value: string) {\n  return value.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('\"', '&quot;');\n}\n";
    let partial = escape.replace(".replaceAll('>', '&gt;')", "");
    assert_ne!(partial, escape);
    let card = "import { escapeText } from './escape';\n\nexport function card(value: string) {\n  return `<pre>${value ? escapeText(value) : ''}</pre>`;\n}\n";
    let page = "import { card } from './card';\nimport { escapeText } from './escape';\n\nexport function show(req, res) {\n  res.send(card(req.query.name));\n  res.send(escapeText(req.query.name));\n}\n\nexport function run(req) {\n  eval(escapeText(req.query.code));\n}\n";
    let files = [("page.ts", page), ("card.ts", card), ("escape.ts", escape)];
    let warm = Project::new(&files);
    for (path, text) in &configuration("**/*.ts", "typescript.xss") {
        warm.write(path, text);
    }
    let (escaped, _) = warm.check();
    assert_eq!(escaped.len(), 1, "only the value that eval runs: {escaped:?}");
    for (text, count) in [(partial.as_str(), 3), (escape, 1)] {
        warm.write("escape.ts", text);
        let (found, _) = warm.check();
        assert_eq!(found, warm.cold().check().0, "warm and cold differ");
        assert_eq!(found.len(), count, "{found:?}");
    }
}

const CSHARP_SEARCH: &str = "using Microsoft.AspNetCore.Mvc;\nusing Microsoft.Data.SqlClient;\nusing Shop.Data;\n\nnamespace Shop.Web;\n\npublic class SearchController : ControllerBase\n{\n    public void Search(SqlConnection db)\n    {\n        ProductStore store = new ProductStore();\n        store.Find(Request.Query[\"term\"], db);\n    }\n}\n";
const CSHARP_STORE: &str = "using Microsoft.Data.SqlClient;\n\nnamespace Shop.Data;\n\npublic class ProductStore\n{\n    public void Find(string text, SqlConnection db)\n    {\n        var command = new SqlCommand(\"SELECT * FROM p WHERE n = '\" + text + \"'\", db);\n        command.ExecuteReader();\n    }\n}\n";

/// #1336: an edit of only the method another file calls, and a sanitizer added there, are read by
/// the warm run of the caller.
#[test]
fn csharp_method_called_from_another_file_is_part_of_the_cache_key() {
    let sanitized = CSHARP_STORE.replace("' + text", "' + int.Parse(text)").replace("'\" + text", "'\" + int.Parse(text)");
    assert_ne!(sanitized, CSHARP_STORE);
    let body = CSHARP_STORE.replace("command.ExecuteReader();", "command.ExecuteReader();\n        var unused = 3;");
    let files = [("Shop.csproj", CSHARP_PROJECT), ("Search.cs", CSHARP_SEARCH), ("Store.cs", CSHARP_STORE)];
    let edits = [("body", body.as_str(), false), ("sanitized", sanitized.as_str(), true), ("restored", CSHARP_STORE, false)];
    csharp_cross_file_edit("csharp.sql-injection", &files, "Store.cs", &edits);
}

/// #1336: a call through an interface follows its only implementor, so a second one written in
/// another file takes the finding away, and removing it brings it back.
#[test]
fn csharp_second_implementor_of_an_interface_is_part_of_the_cache_key() {
    let search = CSHARP_SEARCH.replace("ProductStore store = new ProductStore();", "IStore store = Services.Get();");
    let store = CSHARP_STORE.replace("public class ProductStore", "public interface IStore\n{\n    void Find(string text, SqlConnection db);\n}\n\npublic class ProductStore : IStore");
    let second = "using Microsoft.Data.SqlClient;\n\nnamespace Shop.Data;\n\npublic class CachedStore : IStore\n{\n    public void Find(string text, SqlConnection db)\n    {\n    }\n}\n";
    let alone = "namespace Shop.Data;\n\npublic class CachedStore\n{\n}\n";
    let files = [("Shop.csproj", CSHARP_PROJECT), ("Search.cs", search.as_str()), ("Store.cs", store.as_str()), ("Cached.cs", alone)];
    csharp_cross_file_edit("csharp.sql-injection", &files, "Cached.cs", &[("second", second, true), ("restored", alone, false)]);
}

/// One edit of each shape of `tests/fixtures/csharp-project-flows`: a file, and a text of it with
/// its replacement. Each changes what a call of another file reaches, mostly by a declaration
/// alone, so the key of that file must hold it.
const CSHARP_SHAPES: &[(&str, &str, &str, &str)] = &[
    ("inherited-members", "QueryBase.cs", " Run(", " Go("),
    ("inherited-members", "ProductStore.cs", ": Middle", ": object"),
    ("static-usings", "Shell.cs", " Run(", " Go("),
    ("static-usings", "Usings.cs", "global using static App.Data.Global;", "global using App.Data;"),
    ("type-aliases", "Usings.cs", "App.Data.ProductStore", "App.Data.AuditLog"),
    ("other-part-fields", "SearchController.Fields.cs", "ProductStore _store", "AuditLog _store"),
    ("other-part-fields", "SearchBase.cs", "ProductStore inherited", "AuditLog inherited"),
    ("factory-receivers", "Stores.cs", "static ProductStore Create() => new ProductStore()", "static AuditLog Create() => new AuditLog()"),
    ("factory-receivers", "Stores.cs", "Task<ProductStore>", "Task<AuditLog>"),
    ("extension-methods", "Queries.cs", "this ProductStore store", "this AuditLog store"),
    ("extension-methods", "ProductStore.cs", ": StoreBase", ": object"),
];

#[test]
fn csharp_declarations_that_a_call_of_another_file_reads_are_part_of_the_cache_key() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/csharp-project-flows");
    for (case, file, from, to) in CSHARP_SHAPES {
        let warm = Project::new(&[]);
        copy_tree(&fixtures.join(case).join("src"), &warm.0.join("src"));
        for (path, text) in &configuration("**/*.cs", "csharp.sql-injection") {
            warm.write(path, text);
        }
        let (base, _) = warm.check();
        let path = format!("src/{file}");
        let text = fs::read_to_string(warm.0.join(&path)).expect("source");
        assert!(text.contains(from), "{case}: {file} holds {from}");
        warm.write(&path, &text.replace(from, to));
        let (found, _) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{case} {to}: warm and cold differ");
        assert_ne!(found, base, "{case} {to}: the edit changes what is found");
    }
}

/// #1343: a flag parameter is reported for a call in another file, so an edit of the caller is part
/// of the cache key.
#[test]
fn typescript_calls_of_a_flag_in_another_file_are_part_of_the_cache_key() {
    let library = "export function paint(dense: boolean): void {\n  if (dense) {\n    console.log('dense');\n  }\n}\n";
    let literal = "import { paint } from './library.js';\n\npaint(true);\n";
    let files = [("package.json", "{\n  \"name\": \"shop\",\n  \"type\": \"module\"\n}\n"), ("src/library.ts", library), ("src/main.ts", literal)];
    let warm = Project::new(&files);
    for (path, text) in &configuration("src/**/*.ts", "typescript.boolean-flag-parameter") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert_eq!(base.len(), 1, "{base:?}");
    for text in [literal.replace("paint(true)", "paint(Math.random() > 0.5)"), literal.to_owned()] {
        warm.write("src/main.ts", &text);
        let (found, _) = warm.check();
        assert_eq!(found, warm.cold().check().0, "warm and cold differ");
        assert_eq!(found == base, text == literal, "{found:?}");
    }
}

#[test]
fn typescript_module_system_and_library_follow_the_configs() {
    let configured = configuration("**/*.ts", "typescript.use-import-extensions\", \"typescript.no-global-dirname-filename\", \"typescript.use-at-index");
    let project = Project::new(&[
        ("package.json", "{\"type\": \"commonjs\"}"),
        ("tsconfig.json", "{\"compilerOptions\": {\"module\": \"commonjs\", \"target\": \"es2016\"}}"),
        ("src/main.ts", "import {base} from \"./helper\";\nexport const dir = __dirname + base[base.length - 1];\n"),
        ("src/helper.ts", "export const base = \"x\";\n"),
    ]);
    for (path, text) in &configured {
        project.write(path, text);
    }
    assert_eq!(project.check().0, Vec::<String>::new());
    project.write("tsconfig.json", "{\"compilerOptions\": {\"module\": \"esnext\", \"target\": \"es2022\"}}");
    project.write("package.json", "{\"type\": \"module\"}");
    assert_eq!(project.check().0.len(), 3);
}
