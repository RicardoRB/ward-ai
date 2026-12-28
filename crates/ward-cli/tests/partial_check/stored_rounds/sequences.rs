//! Seeded sequences of edits of a small project of each language: a method changed, added, removed or renamed, a type
//! or a file added, renamed or removed, and comments that move places. Every check after an edit must report what the
//! same check reports without a cache, and at times a full check renews the stored rounds.
use super::{Project, Run, agrees, check, project, rounds};
use std::collections::BTreeSet;
use std::fs;

/// A small deterministic generator (xorshift), so a failing seed repeats.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as usize
    }
}

const NAMES: [&str; 5] = ["fetch", "relay", "store", "apply", "wrap"];
const EDITS: usize = 32;

/// What a method does with its argument.
#[derive(Clone, Copy)]
enum Body {
    Pass,
    Fixed,
    Source,
    Sink,
    /// Returns what the method of a name of a unit returns.
    Call(usize, usize),
    /// Passes what that method returns to a sink.
    Feed(usize, usize),
}

#[derive(Clone)]
struct Unit {
    /// Its number, which names its file and its type.
    id: usize,
    methods: Vec<(usize, Body)>,
    comments: usize,
}

struct Model {
    units: Vec<Unit>,
    next: usize,
}

struct Language {
    name: &'static str,
    glob: &'static str,
    rule: &'static str,
    fixed: &'static [(&'static str, &'static str)],
    render: fn(&Unit) -> (String, String),
}

/// A body; its call mostly names a method that the unit has, so most of them carry data to it.
fn body(random: &mut Seeded, model: &Model) -> Body {
    let unit = model.units.get(random.below(model.units.len().max(1)));
    let held = unit.filter(|unit| random.below(5) > 0 && !unit.methods.is_empty());
    let name = match held {
        Some(unit) => unit.methods[random.below(unit.methods.len())].0,
        None => random.below(NAMES.len()),
    };
    let unit = unit.map_or(0, |unit| unit.id);
    match random.below(10) {
        0 => Body::Pass,
        1 => Body::Fixed,
        2 | 3 => Body::Source,
        4 => Body::Sink,
        5..=7 => Body::Feed(unit, name),
        _ => Body::Call(unit, name),
    }
}

fn unit(random: &mut Seeded, model: &mut Model) {
    let id = model.next;
    model.next += 1;
    let first = random.below(NAMES.len());
    let methods = (0..3).map(|at| ((first + at) % NAMES.len(), body(random, model))).collect();
    model.units.push(Unit { id, methods, comments: 0 });
}

/// One random edit of the model.
fn edit(random: &mut Seeded, model: &mut Model) -> &'static str {
    let at = random.below(model.units.len());
    let method = random.below(model.units[at].methods.len().max(1));
    let new = body(random, model);
    let name = random.below(NAMES.len());
    let kind = random.below(10);
    let files = model.units.len();
    let held = &mut model.units[at];
    match kind {
        0..=2 if method < held.methods.len() => {
            held.methods[method].1 = new;
            "changed a method"
        }
        3 if held.methods.iter().all(|(found, _)| *found != name) => {
            held.methods.push((name, new));
            "added a method"
        }
        4 if held.methods.len() > 1 => {
            held.methods.remove(method);
            "removed a method"
        }
        5 if method < held.methods.len() && held.methods.iter().all(|(found, _)| *found != name) => {
            held.methods[method].0 = name;
            "renamed a method"
        }
        6 if files < 6 => {
            unit(random, model);
            "added a file and its type"
        }
        7 if files > 2 => {
            model.units.remove(at);
            "removed a file"
        }
        8 => {
            held.id = model.next;
            model.next += 1;
            "renamed a file and its type"
        }
        _ => {
            held.comments += 1;
            "moved places with a comment"
        }
    }
}

/// Writes the files of the model and removes those it no longer has; gives their paths.
fn write(language: &Language, model: &Model, project: &Project, written: &mut BTreeSet<String>) -> BTreeSet<String> {
    let files: Vec<(String, String)> = model.units.iter().map(|unit| (language.render)(unit)).collect();
    let paths: BTreeSet<String> = files.iter().map(|(path, _)| path.clone()).collect();
    for gone in written.difference(&paths) {
        fs::remove_file(project.0.join(gone)).expect("remove");
    }
    for (path, text) in &files {
        project.write(path, text);
    }
    written.clone_from(&paths);
    paths
}

fn sequence(language: &Language, seed: u64) {
    let mut random = Seeded(seed);
    let mut model = Model { units: Vec::new(), next: 0 };
    (0..4).for_each(|_| unit(&mut random, &mut model));
    // the first unit's `fetch` is its only one, and a source
    model.units[0].methods.retain(|(name, _)| *name != 0);
    model.units[0].methods.insert(0, (0, Body::Source));
    let (source, held) = (model.units[0].id, model.units[0].methods[0].0);
    model.units[1].methods[0].1 = Body::Feed(source, held);
    let select = format!("preset = \"none\"\ninclude = [\"{}\"]", language.rule);
    let warm = project(language.glob, &select, "", language.fixed);
    let mut written = BTreeSet::new();
    write(language, &model, &warm, &mut written);
    let first = check(&warm, &[]);
    assert!(!first.findings.is_empty(), "{}: the first project has a flow: {first:?}", language.name);
    starts_between_files(language, &model, &select, &first);
    let (mut found, mut touched) = (0, 0);
    let (mut before, mut appeared, mut gone) = (first.findings.len(), false, false);
    for step in 0..EDITS {
        let what = edit(&mut random, &mut model);
        let paths = write(language, &model, &warm, &mut written);
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        let what = format!("{}, seed {seed}, edit {step}: {what}", language.name);
        let partial = agrees(&warm, &paths, &what);
        found += partial.findings.len();
        appeared |= partial.findings.len() > before;
        gone |= partial.findings.len() < before;
        before = partial.findings.len();
        touched += rounds(&partial).iter().filter(|(outcome, _)| *outcome == "reused").map(|(_, touched)| touched).sum::<usize>();
        if step % 11 == 10 {
            check(&warm, &[]);
        }
    }
    assert!(found > 0 && touched > 0, "{}: the sequence has flows and takes stored rounds: {found} findings, {touched} touched", language.name);
    assert!(appeared && gone, "{}: findings appear and go away in the sequence", language.name);
}

/// The findings of the file of the second unit, which passes what the first unit's source returns to a sink, must
/// need that source: the sequence starts with a flow between two files.
fn starts_between_files(language: &Language, model: &Model, select: &str, first: &Run) {
    let sink = (language.render)(&model.units[1]).0;
    let in_sink = |run: &Run| run.findings.iter().filter(|finding| finding.to_string().contains(&sink)).count();
    let without = project(language.glob, select, "", language.fixed);
    let mut units = model.units.clone();
    units[0].methods[0].1 = Body::Fixed;
    write(language, &Model { units, next: model.next }, &without, &mut BTreeSet::new());
    assert!(in_sink(&check(&without, &[])) < in_sink(first), "{}: the source of one file reaches the sink of another: {first:?}", language.name);
}

/// The lines of the body of a method, given how the language writes a call, a source, a sink and a return.
fn statements(body: Body, call: impl Fn(usize, usize) -> String, source: &str, sink: impl Fn(&str) -> String, returns: impl Fn(&str) -> String) -> Vec<String> {
    match body {
        Body::Pass => vec![returns("input")],
        Body::Fixed => vec![returns("\"fixed\"")],
        Body::Source => vec![returns(source)],
        Body::Sink => vec![sink("input"), returns("input")],
        Body::Call(unit, name) => vec![returns(&call(unit, name))],
        Body::Feed(unit, name) => vec![sink(&call(unit, name)), returns("input")],
    }
}

fn comments(unit: &Unit, mark: &str) -> String {
    format!("{mark} moved\n").repeat(unit.comments)
}

fn called(body: Body) -> Option<usize> {
    match body {
        Body::Call(unit, _) | Body::Feed(unit, _) => Some(unit),
        _ => None,
    }
}

fn python(unit: &Unit) -> (String, String) {
    let mut text = comments(unit, "#") + "from flask import request\n";
    for other in unit.methods.iter().filter_map(|(_, body)| called(*body)).collect::<BTreeSet<_>>() {
        if other != unit.id {
            text += &format!("import m{other}\n");
        }
    }
    for (name, body) in &unit.methods {
        let call = |other: usize, name: usize| if other == unit.id { format!("{}(input)", NAMES[name]) } else { format!("m{other}.{}(input)", NAMES[name]) };
        let lines = statements(*body, call, "request.args.get(\"file\")", |value| format!("open({value})"), |value| format!("return {value}"));
        text += &format!("\n\ndef {}(input):\n    {}\n", NAMES[*name], lines.join("\n    "));
    }
    (format!("m{}.py", unit.id), text)
}

fn typescript(unit: &Unit) -> (String, String) {
    let mut text = comments(unit, "//") + "import { exec } from 'child_process';\n";
    for other in unit.methods.iter().filter_map(|(_, body)| called(*body)).collect::<BTreeSet<_>>() {
        if other != unit.id {
            text += &format!("import * as m{other} from './m{other}';\n");
        }
    }
    for (name, body) in &unit.methods {
        let call = |other: usize, name: usize| if other == unit.id { format!("{}(req, input)", NAMES[name]) } else { format!("m{other}.{}(req, input)", NAMES[name]) };
        let lines = statements(*body, call, "req.query.cmd", |value| format!("exec({value});"), |value| format!("return {value};"));
        text += &format!("\nexport function {}(req: any, input: any): any {{\n  {}\n}}\n", NAMES[*name], lines.join("\n  "));
    }
    (format!("src/m{}.ts", unit.id), text)
}

fn java(unit: &Unit) -> (String, String) {
    let mut text = comments(unit, "//") + &format!("package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class M{} {{\n", unit.id);
    for (name, body) in &unit.methods {
        let call = |other: usize, name: usize| format!("M{other}.{}(request, input)", NAMES[name]);
        let lines = statements(*body, call, "request.getParameter(\"cmd\")", |value| format!("Runtime.getRuntime().exec({value});"), |value| format!("return {value};"));
        text += &format!("    public static String {}(HttpServletRequest request, String input) throws Exception {{\n        {}\n    }}\n", NAMES[*name], lines.join("\n        "));
    }
    (format!("src/main/java/shop/M{}.java", unit.id), text + "}\n")
}

fn swift(unit: &Unit) -> (String, String) {
    let mut text = comments(unit, "//") + &format!("import Foundation\n\nstruct M{} {{\n", unit.id);
    for (name, body) in &unit.methods {
        let call = |other: usize, name: usize| format!("M{other}.{}(url, input)", NAMES[name]);
        let lines = statements(*body, call, "url.query ?? \"\"", |value| format!("system({value})"), |value| format!("return {value}"));
        text += &format!("    static func {}(_ url: URL, _ input: String) -> String {{\n        {}\n    }}\n", NAMES[*name], lines.join("\n        "));
    }
    (format!("Sources/Core/M{}.swift", unit.id), text + "}\n")
}

fn rust(unit: &Unit) -> (String, String) {
    let mut text = comments(unit, "//") + "use std::process::Command;\n";
    for other in unit.methods.iter().filter_map(|(_, body)| called(*body)).collect::<BTreeSet<_>>() {
        if other != unit.id {
            text += &format!("use crate::m{other}::M{other};\n");
        }
    }
    text += &format!("\npub struct M{};\n\nimpl M{} {{\n", unit.id, unit.id);
    for (name, body) in &unit.methods {
        let call = |other: usize, name: usize| format!("M{other}::{}(input.clone())", NAMES[name]);
        let lines = statements(*body, call, "std::env::var(\"CMD\").unwrap()", |value| format!("Command::new({value}).status().unwrap();"), |value| format!("return {value}.to_owned();"));
        text += &format!("    pub fn {}(input: String) -> String {{\n        {}\n    }}\n", NAMES[*name], lines.join("\n        "));
    }
    (format!("src/m{}.rs", unit.id), text + "}\n")
}

fn kotlin(unit: &Unit) -> (String, String) {
    let mut text = comments(unit, "//") + &format!("package shop\n\nimport javax.servlet.http.HttpServletRequest\n\nobject M{} {{\n", unit.id);
    for (name, body) in &unit.methods {
        let call = |other: usize, name: usize| format!("M{other}.{}(request, input)", NAMES[name]);
        let lines = statements(*body, call, "request.getParameter(\"cmd\")", |value| format!("Runtime.getRuntime().exec({value})"), |value| format!("return {value}"));
        text += &format!("    fun {}(request: HttpServletRequest, input: String?): String? {{\n        {}\n    }}\n", NAMES[*name], lines.join("\n        "));
    }
    (format!("src/main/kotlin/shop/M{}.kt", unit.id), text + "}\n")
}

fn csharp(unit: &Unit) -> (String, String) {
    let mut text = comments(unit, "//") + &format!("using System.Diagnostics;\nusing Microsoft.AspNetCore.Http;\n\nnamespace Shop;\n\npublic static class M{}\n{{\n", unit.id);
    for (name, body) in &unit.methods {
        let call = |other: usize, name: usize| format!("M{other}.{}(request, input)", NAMES[name]);
        let lines = statements(*body, call, "request.Query[\"cmd\"]", |value| format!("Process.Start(\"tar\", {value});"), |value| format!("return {value};"));
        text += &format!("    public static string {}(HttpRequest request, string input)\n    {{\n        {}\n    }}\n", NAMES[*name], lines.join("\n        "));
    }
    (format!("M{}.cs", unit.id), text + "}\n")
}

const LANGUAGES: [Language; 7] = [
    Language { name: "python", glob: "**/*.py", rule: "python.path-injection", fixed: &[], render: python },
    Language { name: "typescript", glob: "**/*.ts", rule: "typescript.command-injection", fixed: &[], render: typescript },
    Language { name: "java", glob: "**/*.java", rule: "java.command-injection", fixed: &[], render: java },
    Language { name: "swift", glob: "**/*.swift", rule: "swift.command-injection", fixed: &[("Package.swift", "let package = Package(name: \"Shop\", targets: [.target(name: \"Core\")])\n")], render: swift },
    Language { name: "rust", glob: "**/*.rs", rule: "rust.command-injection", fixed: &[("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"), ("src/main.rs", "fn main() {}\n")], render: rust },
    Language { name: "kotlin", glob: "**/*.kt", rule: "kotlin.command-injection", fixed: &[], render: kotlin },
    Language { name: "csharp", glob: "**/*.cs", rule: "csharp.command-injection", fixed: &[("Shop.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n")], render: csharp },
];

#[test]
fn python_edit_sequences_agree_with_checks_without_stored_rounds() {
    sequence(&LANGUAGES[0], 11);
}

#[test]
fn typescript_edit_sequences_agree_with_checks_without_stored_rounds() {
    sequence(&LANGUAGES[1], 23);
}

#[test]
fn java_edit_sequences_agree_with_checks_without_stored_rounds() {
    sequence(&LANGUAGES[2], 37);
}

#[test]
fn swift_edit_sequences_agree_with_checks_without_stored_rounds() {
    sequence(&LANGUAGES[3], 41);
}

#[test]
fn rust_edit_sequences_agree_with_checks_without_stored_rounds() {
    sequence(&LANGUAGES[4], 53);
}

#[test]
fn kotlin_edit_sequences_agree_with_checks_without_stored_rounds() {
    sequence(&LANGUAGES[5], 83);
}

#[test]
fn csharp_edit_sequences_agree_with_checks_without_stored_rounds() {
    sequence(&LANGUAGES[6], 79);
}
