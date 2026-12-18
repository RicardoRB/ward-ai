//! Runs every Android rule over the fixtures in `testdata/rules/android`: a
//! violating file reports the `line:column` of `expected*.txt`, a passing file reports nothing.
//! `unused-resources` reads the whole project: the file under test stands at the path of
//! `filename.txt`, next to the files of `project/`, whose Java and Kotlin are read as tokens.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, Span, SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{ProjectCheck, RuleCheck};
use ward_lang_android::domain::rule::{
    AllowBackupCheck, ApplicationFlagCheck, CleartextUrlCheck, HardcodedValueCheck, ContentDescriptionCheck, ExportedComponentCheck, HardcodedTextCheck,
    NetworkConfigCleartextCheck, UnusedResourcesCheck,
};
use ward_lang_android::domain::xml::parse;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/rules/android")
}

fn check_of(rule: &str) -> Box<dyn RuleCheck> {
    match rule {
        "exported-service" => Box::new(ExportedComponentCheck::new("service".to_owned())),
        "exported-receiver" => Box::new(ExportedComponentCheck::new("receiver".to_owned())),
        "exported-content-provider" => Box::new(ExportedComponentCheck::new("provider".to_owned())),
        "debuggable-application" => Box::new(ApplicationFlagCheck::new("debuggable".to_owned(), "m".to_owned())),
        "cleartext-transport" => Box::new(NetworkConfigCleartextCheck),
        "allow-backup" => Box::new(AllowBackupCheck),
        "hardcoded-text" => Box::new(HardcodedTextCheck),
        "missing-content-description" => Box::new(ContentDescriptionCheck),
        "cleartext-url" => Box::new(CleartextUrlCheck),
        "hard-coded-password" => Box::new(HardcodedValueCheck::new("(^|[_.])(password|passwd|pwd)([_.]|$)", "m".to_owned()).expect("pattern")),
        "hard-coded-secret" => Box::new(HardcodedValueCheck::new("(^|[_.])(secret|api_?key|private_?key|client_?secret|(access|auth|api|bearer)_?token)([_.]|$)", "m".to_owned()).expect("pattern")),
        "hard-coded-credential" => Box::new(HardcodedValueCheck::new("(^|[_.])(credentials?|basic_?auth|auth_?header)([_.]|$)", "m".to_owned()).expect("pattern")),
        other => panic!("no check for {other}"),
    }
}

fn expected(path: &Path) -> Vec<String> {
    let mut lines: Vec<String> = fs::read_to_string(path).unwrap_or_default().lines().map(str::to_owned).collect();
    lines.sort();
    lines
}

fn position(span: Option<Span>) -> String {
    span.map_or_else(String::new, |found| format!("{}:{}", found.start_line(), found.start_column()))
}

/// The text without its comments, as the Java and Kotlin trees leave them out.
fn without_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("/") {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        if tail.starts_with("//") {
            rest = tail.find('\n').map_or("", |end| &tail[end..]);
        } else if tail.starts_with("/*") {
            rest = tail.find("*/").map_or("", |end| &tail[end + 2..]);
        } else {
            out.push('/');
            rest = &tail[1..];
        }
    }
    out + rest
}

fn tokens(text: &str) -> SyntaxNode {
    let text = without_comments(text);
    let mut root = SyntaxNode::leaf("file", Span::NOWHERE);
    let mut word = String::new();
    for character in text.chars().chain(std::iter::once(' ')) {
        if character.is_alphanumeric() || character == '_' {
            word.push(character);
            continue;
        }
        if !word.is_empty() {
            root.children.push(token(std::mem::take(&mut word)));
        }
        if !character.is_whitespace() {
            root.children.push(token(character.to_string()));
        }
    }
    root
}

fn token(text: String) -> SyntaxNode {
    let mut leaf = SyntaxNode::leaf("token", Span::NOWHERE);
    leaf.fields.insert("text".to_owned(), text);
    leaf
}

fn project_trees(directory: &Path, file: &Path) -> BTreeMap<String, SyntaxNode> {
    let mut trees = BTreeMap::new();
    let name = fs::read_to_string(directory.join("filename.txt")).unwrap_or_default().trim().to_owned();
    trees.insert(name, parse(&fs::read_to_string(file).unwrap_or_default()).tree);
    collect(&directory.join("project"), "", &mut trees);
    trees
}

fn collect(directory: &Path, prefix: &str, trees: &mut BTreeMap<String, SyntaxNode>) {
    for entry in fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        let text = fs::read_to_string(&path).unwrap_or_default();
        if path.is_dir() {
            collect(&path, &format!("{name}/"), trees);
        } else if name.ends_with(".xml") {
            trees.insert(name, parse(&text).tree);
        } else {
            trees.insert(name, tokens(&text));
        }
    }
}

/// The path of the unit under test: the first line of `path<suffix>.txt` next to the fixture, else a manifest.
fn unit_path(directory: &Path, file: &Path) -> String {
    let name = file.file_name().expect("name").to_string_lossy().into_owned();
    let suffix = name.trim_start_matches("violating").trim_start_matches("passing").trim_end_matches(".xml");
    fs::read_to_string(directory.join(format!("path{suffix}.txt"))).map_or_else(|_| "AndroidManifest.xml".to_owned(), |text| text.trim().to_owned())
}

fn found(rule: &str, directory: &Path, file: &Path) -> Vec<String> {
    let mut lines: Vec<String> = if rule == "unused-resources" {
        let name = fs::read_to_string(directory.join("filename.txt")).unwrap_or_default().trim().to_owned();
        let all = UnusedResourcesCheck.project(&project_trees(directory, file));
        all.into_iter().filter(|item| item.path == name).map(|item| position(item.span)).collect()
    } else {
        let unit = SourceUnit::new(unit_path(directory, file), AnalysisLanguage::Android, "").expect("unit");
        let result = parse(&fs::read_to_string(file).unwrap_or_default());
        assert!(result.diagnostics.is_empty(), "{rule}: {:?}", result.diagnostics);
        check_of(rule).matches(&result.tree, &unit).into_iter().map(|item| position(item.span)).collect()
    };
    lines.sort();
    lines
}

#[test]
fn every_android_fixture_reports_its_expected_positions() {
    let mut failures = Vec::new();
    let mut cases = 0;
    for entry in fs::read_dir(fixtures()).expect("fixtures").flatten() {
        let directory = entry.path();
        let rule = entry.file_name().to_string_lossy().into_owned();
        for file in fs::read_dir(&directory).expect("rule").flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".xml") {
                continue;
            }
            cases += 1;
            let suffix = name.trim_start_matches("violating").trim_start_matches("passing").trim_end_matches(".xml");
            let want = if name.starts_with("violating") { expected(&directory.join(format!("expected{suffix}.txt"))) } else { Vec::new() };
            let got = found(&rule, &directory, &file.path());
            if got != want {
                failures.push(format!("{rule}/{name}: {got:?}, expected {want:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    assert!(cases >= 20, "{cases}");
}

#[test]
fn a_syntax_problem_is_a_diagnostic_next_to_an_empty_document() {
    let result = parse("<a>\n<b></a>");
    assert_eq!(result.tree.kind, "document");
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].line, 2);
    for text in ["<!DOCTYPE a><a/>", "<a x='1' x='2'/>", "<a>&nope;</a>", "<a>&#xZZ;</a>", "<a", "text"] {
        assert_eq!(parse(text).diagnostics.len(), 1, "{text}");
    }
    assert!(parse("\u{feff}<?xml version='1.0'?><!-- c --><a x='&lt;'><![CDATA[v]]>t</a>").diagnostics.is_empty());
}
