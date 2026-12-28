//! #1406: methods added, changed, renamed and removed and a call cycle closed and opened in a file
//! that the sink file calls.
use crate::edited_project::Edit;
use crate::method_edits::{CLEAN, METHOD_EDITS};
use crate::project::{project, step};

fn every_method_edit(name: &str) {
    for language in METHOD_EDITS.iter().filter(|language| language.name == name) {
        let files = [language.fixed, &[language.caller, (language.steps, language.base)]].concat();
        let select = format!("preset = \"none\"\ninclude = [\"{}\"]", language.rule);
        let warm = project(language.glob, &select, "", &files);
        let paths = [language.caller.0, language.steps];
        let (partial, _) = step(&warm, &[], &paths, &format!("{name}, base"));
        assert!(!partial.findings.is_empty(), "{name}: the base project finds the flow");
        for (what, text) in language.edits {
            let (partial, _) = step(&warm, &[Edit::Write(language.steps, text)], &paths, &format!("{name}, {what}"));
            if what == CLEAN {
                assert!(partial.findings.is_empty(), "{name}, {what}: no flow is left: {partial:?}");
            }
        }
    }
}

#[test]
fn python_checks_after_an_edit_agree_after_methods_of_a_called_file_change() {
    every_method_edit("python");
}

#[test]
fn java_checks_after_an_edit_agree_after_methods_of_a_called_file_change() {
    every_method_edit("java");
}

#[test]
fn kotlin_checks_after_an_edit_agree_after_methods_of_a_called_file_change() {
    every_method_edit("kotlin");
}

#[test]
fn csharp_checks_after_an_edit_agree_after_methods_of_a_called_file_change() {
    every_method_edit("csharp");
}

#[test]
fn typescript_checks_after_an_edit_agree_after_methods_of_a_called_file_change() {
    every_method_edit("typescript");
}

#[test]
fn javascript_checks_after_an_edit_agree_after_methods_of_a_called_file_change() {
    every_method_edit("javascript");
}
