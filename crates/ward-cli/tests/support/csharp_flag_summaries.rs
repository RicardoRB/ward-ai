//! #1362: the C# flag parameter rule after an edit, which reads a stored summary of each unchanged
//! file and parses only the edited one.
use crate::configuration;
use crate::edited_project::Project;
use std::fs;
use std::path::PathBuf;

const CSHARP_PRINTER: &str = "namespace App;\n\npublic class Printer\n{\n    public void Print(bool loud)\n    {\n        if (loud) { }\n    }\n}\n";
const CSHARP_PRINT_CALLER: &str = "namespace App;\n\npublic class Caller\n{\n    public void Run(Printer printer)\n    {\n        printer.Print(true);\n    }\n}\n";
const CSHARP_FLAG_RULE: &str = "csharp.flag-parameter-only-selects-branch";

/// The declaring file, the calling file and one that has nothing to do with them, checked once.
fn csharp_flag_project() -> (Project, Vec<String>, String) {
    let project = Project::new(&[("Printer.cs", CSHARP_PRINTER), ("Caller.cs", CSHARP_PRINT_CALLER), ("Other.cs", "namespace App;\n\npublic class Other\n{\n}\n")]);
    for (path, text) in &configuration("**/*.cs", CSHARP_FLAG_RULE) {
        project.write(path, text);
    }
    let (base, _, log) = project.run();
    assert_eq!(base.len(), 1, "the flag is reported: {base:?}");
    (project, base, log)
}

/// An edit of only the file that declares a flag parameter gives what a cold run gives.
#[test]
fn csharp_flag_declared_in_an_edited_file_is_read_again() {
    let (project, base, _) = csharp_flag_project();
    let stored = CSHARP_PRINTER.replace("if (loud) { }", "if (loud) { }\n        var kept = loud;");
    let overloaded = CSHARP_PRINTER.replace("    public void Print(bool loud)", "    public void Print(bool loud, int times = 0) { }\n    public void Print(bool loud)");
    let moved = CSHARP_PRINTER.replace("namespace App;\n", "namespace App;\n\n// Prints.\n");
    let edits = [("used another way", stored.as_str(), 0), ("restored", CSHARP_PRINTER, 1), ("a second overload", overloaded.as_str(), 0), ("a line added above", moved.as_str(), 1)];
    for (name, text, reported) in edits {
        project.write("Printer.cs", text);
        let (warm, _) = project.check();
        assert_eq!(warm, project.cold().check().0, "{name}: warm and cold differ");
        assert_eq!(warm.len(), reported, "{name}: {warm:?}");
        assert_eq!(warm != base, name != "restored", "{name}: {warm:?}");
    }
}

#[test]
fn csharp_unchanged_file_is_not_parsed_again_for_the_flag_parameter_rule() {
    let (project, base, cold) = csharp_flag_project();
    assert!(cold.contains("files=3 parsed=3 cached=0"), "{cold}");
    project.write("Caller.cs", &format!("// Calls the printer.\n{CSHARP_PRINT_CALLER}"));
    let (found, _, warm) = project.run();
    assert_eq!(found, base);
    assert!(warm.contains("files=3 parsed=1 cached=2"), "{warm}");
}

/// The stored summaries of the project: the cache entries whose second line is the
/// framed text of one.
fn summary_entries(project: &Project) -> Vec<(PathBuf, String)> {
    let entries = fs::read_dir(project.0.join(".ward/cache/analysis")).expect("cache");
    entries
        .filter_map(|entry| {
            let path = entry.expect("entry").path();
            let summary = fs::read_to_string(&path).ok()?.split_once('\n').filter(|(_, text)| text.split_once(':').is_some_and(|(_, summary)| summary.starts_with("[1,[")))?.1.to_owned();
            Some((path, summary))
        })
        .collect()
}

/// An entry that is cut short, and one that is whole but in another format, are built again.
#[test]
fn csharp_damaged_stored_summary_is_built_again() {
    let (project, base, _) = csharp_flag_project();
    let entries = summary_entries(&project);
    assert_eq!(entries.len(), 3, "one summary for each file");
    for (number, (path, summary)) in entries.iter().enumerate() {
        let other_format = summary.replacen("[1,", "[2,", 1);
        let damaged = if number == 0 {
            format!("{}\n{other_format}", ward_analysis_api::application::sha256(&other_format))
        } else {
            format!("{}\n{}", ward_analysis_api::application::sha256(summary), &summary[..summary.len() / 2])
        };
        fs::write(path, damaged).expect("damage");
    }
    project.write("Other.cs", "namespace App;\n\npublic class Other\n{\n    public int Size() => 1;\n}\n");
    let (found, _, log) = project.run();
    assert!(log.contains("files=3 parsed=3 cached=0"), "{log}");
    assert_eq!(found, base);
    assert_eq!(found, project.cold().check().0, "warm and cold differ");
}
