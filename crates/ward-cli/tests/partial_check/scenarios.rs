//! The edit sequences every language goes through.
use crate::edited_project::{Edit, Project};
use crate::flows::{FLOWS, Flow};
use crate::languages::{CSHARP, JAVA, JAVASCRIPT, KOTLIN, Language, PYTHON, RUST, SWIFT, TYPESCRIPT};
use crate::project::{check, project, step};

/// The `strict` rules of one language: a debug build of `ward` compiles the rules of every
/// selected language on each run, so all languages at once make each run several times slower.
fn strict(language: &str) -> String {
    format!("preset = \"strict\"\nlanguages = [\"{language}\"]")
}

fn started(language: &Language, full: &str) -> Project {
    let files = [language.fixed, &[language.sink, language.caller, language.other]].concat();
    let select = format!("{}\ninclude = [\"{}.{}\"]", strict(language.name), language.name, language.injection);
    project(language.glob, &select, full, &files)
}

/// A sequence of edits of the sink file and of added and removed files, a check after each edit
/// and then a full one, both against a full check without a cache.
fn every_edit(language: &Language) {
    let name = language.name;
    let warm = started(language, "");
    let (path, text) = language.sink;
    let (cold_partial, full) = step(&warm, &[], &[path], &format!("{name}, first"));
    let rules = full.rules();
    assert!(!cold_partial.findings.is_empty(), "{name}: the sink file has findings");
    assert!(cold_partial.waiting > 0 && cold_partial.summary.contains("project rule(s) wait for the full check"), "{name}: {cold_partial:?}");
    assert!(rules.len() > 3, "{name}: several kinds of findings: {rules:?}");
    let body = text.replace(language.body.0, language.body.1);
    let signature = body.replace(language.signature.0, language.signature.1);
    assert!(body != text && signature != body, "{name}: the edits change the file");
    let edits = [("comment", Edit::Prepend(path, language.comment), None), ("body", Edit::Prepend(path, ""), Some(&body)), ("signature", Edit::Prepend(path, ""), Some(&signature))];
    for (what, edit, rewritten) in edits {
        if let Some(rewritten) = rewritten {
            warm.write(path, rewritten);
        }
        let (partial, full) = step(&warm, &[edit], &[path], &format!("{name}, {what}"));
        assert_eq!(partial.analysed, 1, "{name}, {what}: only the edited file is analysed");
        if what != "signature" {
            assert_eq!(full.analysed, 0, "{name}, {what}: the full check takes the edited file from the cache");
        }
    }
    added_and_removed(language, &warm);
}

/// A file added that a name of the sink file finds, one added that takes a name over, both removed
/// again: a check after each edit of the added path and of the sink path, then a full one.
fn added_and_removed(language: &Language, warm: &Project) {
    let name = language.name;
    let sink = language.sink.0;
    let (added, shadow) = (language.added, language.shadow);
    let steps = [
        ("added", Edit::Write(added.0, added.1), added.0),
        ("shadowed", Edit::Write(shadow.0, shadow.1), shadow.0),
        ("shadow removed", Edit::Remove(shadow.0), shadow.0),
        ("added removed", Edit::Remove(added.0), added.0),
    ];
    for (what, edit, changed) in steps {
        step(warm, &[edit], &[changed, sink], &format!("{name}, {what}"));
    }
}

#[test]
fn python_checks_after_an_edit_agree_with_full_checks() {
    every_edit(&PYTHON);
}

#[test]
fn java_checks_after_an_edit_agree_with_full_checks() {
    every_edit(&JAVA);
}

#[test]
fn kotlin_checks_after_an_edit_agree_with_full_checks() {
    every_edit(&KOTLIN);
}

#[test]
fn csharp_checks_after_an_edit_agree_with_full_checks() {
    every_edit(&CSHARP);
}

#[test]
fn typescript_checks_after_an_edit_agree_with_full_checks() {
    every_edit(&TYPESCRIPT);
}

#[test]
fn javascript_checks_after_an_edit_agree_with_full_checks() {
    every_edit(&JAVASCRIPT);
}

#[test]
fn swift_checks_after_an_edit_agree_with_full_checks() {
    every_edit(&SWIFT);
}

#[test]
fn rust_checks_after_an_edit_agree_with_full_checks() {
    every_edit(&RUST);
}

/// The check after an edit of one file alone, on a cold cache, reports the injection that needs the
/// other file as a full check does, and no longer does once a constant takes its place there.
fn reports_data_from_another_file(flow: &Flow) {
    let name = flow.name;
    let files = [flow.fixed, &[flow.source, flow.sink]].concat();
    let rule = format!("{name}.{}", flow.injection);
    let warm = project(flow.glob, &format!("preset = \"none\"\ninclude = [\"{rule}\"]"), "", &files);
    let (partial, _) = step(&warm, &[], &[flow.sink.0], &format!("{name}, data from another file"));
    assert_eq!(partial.findings.len(), 1, "{name}: {partial:?}");
    assert_eq!(partial.findings[0]["rule"], format!("ward:{name}/{}", flow.injection).as_str());
    warm.write(flow.source.0, &flow.source.1.replace(flow.data, "\"all\""));
    let constant = check(&warm, &[flow.sink.0]);
    assert!(constant.findings.is_empty(), "{name}: {:?}", constant.findings);
}

#[test]
fn a_check_after_an_edit_follows_data_from_another_file() {
    FLOWS.iter().for_each(reports_data_from_another_file);
}

const SCRIPT: (&str, &str) = ("tool.js", "import { exec } from 'child_process';\n\nexport function handle(req) {\n  exec(req.query.cmd);\n}\n");

/// What a full check of a Swift or Rust flow reports with its rule alone is what it reports with a
/// JavaScript file and a JavaScript taint rule added, in the Swift or Rust files.
fn is_the_same_with_another_language(flow: &Flow) {
    let name = flow.name;
    let files = [flow.fixed, &[flow.source, flow.sink]].concat();
    let rule = format!("\"{name}.{}\"", flow.injection);
    let alone = check(&project(flow.glob, &format!("preset = \"none\"\ninclude = [{rule}]"), "", &files), &[]);
    let mixed = [files.as_slice(), &[SCRIPT]].concat();
    let both = format!("preset = \"none\"\ninclude = [{rule}, \"javascript.command-injection\"]");
    let all = check(&project("**/*", &both, "", &mixed), &[]);
    let (script, own): (Vec<_>, Vec<_>) = all.findings.iter().cloned().partition(|finding| finding["file"] == SCRIPT.0);
    assert!(!script.is_empty() && !own.is_empty(), "{name}: {:?}", all.findings);
    assert_eq!(alone.findings, own, "{name}: another language changes the findings");
}

#[test]
fn swift_and_rust_findings_do_not_depend_on_the_rules_of_another_language() {
    FLOWS.iter().filter(|flow| matches!(flow.name, "swift" | "rust")).for_each(is_the_same_with_another_language);
}

const PYTHON_FILES: [(&str, &str); 5] = [PYTHON.sink, PYTHON.caller, PYTHON.other, PYTHON.added, ("alone.py", "def alone(value):\n    unused = 1\n    return value\n")];

#[test]
fn several_deleted_renamed_and_unused_files_agree_with_a_full_check() {
    let warm = project(PYTHON.glob, &strict(PYTHON.name), "", &PYTHON_FILES);
    let (sink, caller) = (PYTHON.sink.0, PYTHON.caller.0);
    step(&warm, &[], &[sink], "first");
    let both = [Edit::Prepend(sink, PYTHON.comment), Edit::Prepend(caller, PYTHON.comment)];
    let (partial, _) = step(&warm, &both, &[caller, sink], "several paths");
    assert_eq!(partial.analysed, 2);
    let (partial, _) = step(&warm, &[Edit::Prepend("alone.py", "# a note\n")], &["alone.py"], "a file no other uses");
    assert!(partial.analysed == 1 && !partial.findings.is_empty(), "{partial:?}");
    let (partial, _) = step(&warm, &[Edit::Rename(caller, "page.py")], &[caller, "page.py"], "a renamed file");
    assert!(partial.analysed <= 1, "{partial:?}");
    let (partial, _) = step(&warm, &[Edit::Remove("page.py")], &["page.py"], "a deleted file");
    assert!(partial.analysed == 0 && partial.waiting == 0, "{partial:?}");
    assert_eq!(warm.check().1, 0, "nothing is left to analyse");
}

#[test]
fn a_path_that_makes_the_check_full_runs_every_rule() {
    let warm = project(PYTHON.glob, &strict(PYTHON.name), "\"files.py\"", &PYTHON_FILES);
    let partial = check(&warm, &[PYTHON.sink.0]);
    let full = check(&warm.cold(), &[]);
    assert_eq!(partial.findings, full.findings);
    assert_eq!(partial.waiting, 0);
}

/// A file that was not edited and cannot be read as source gives the check after an edit what it
/// gives a full check.
#[test]
fn a_broken_or_oversized_file_that_was_not_edited_is_as_in_a_full_check() {
    let warm = project(PYTHON.glob, &strict(PYTHON.name), "", &PYTHON_FILES);
    step(&warm, &[], &[PYTHON.sink.0], "first");
    let large = "value = 1\n".repeat(600_000);
    for (what, path, text) in [("syntax error", "broken.py", "def broken(:\n"), ("oversized", "large.py", large.as_str())] {
        warm.write(path, text);
        step(&warm, &[], &[PYTHON.sink.0], what);
        step(&warm, &[], &[PYTHON.sink.0], &format!("{what}, again"));
    }
    std::fs::write(warm.0.join("binary.py"), [b'x', b' ', b'=', b' ', 0xff, 0xfe, b'\n']).expect("write");
    step(&warm, &[], &[PYTHON.sink.0], "not UTF-8");
}
