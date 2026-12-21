//! Reads production line coverage from the llvm-cov export whose path `swift test
//! --show-codecov-path` prints, leaving out tests, build products and Ward's own files.

use super::report_paths::relativize;
use crate::domain::coverage::LineCoverage;
use serde_json::Value;
use std::path::Path;

const RUN_TESTS_FIRST: &str = " Run the tests with `swift test --enable-code-coverage` first; a failing test writes no export.";
const NO_PATH: &str = "The command printed no llvm-cov export path.";
const EXCLUDED_DIRECTORIES: [&str; 2] = [".build/", ".ward/"];

/// # Errors
/// Fails with why the export cannot be used.
pub fn read(root: &Path, stdout: &str) -> Result<LineCoverage, String> {
    let reported = stdout.lines().rfind(|line| !line.trim().is_empty()).unwrap_or("").trim();
    if reported.is_empty() {
        return Err(NO_PATH.to_owned());
    }
    let export = root.join(reported);
    if !export.is_file() {
        return Err(format!("The llvm-cov export {} is missing.{RUN_TESTS_FIRST}", relativize(root, reported).unwrap_or_default()));
    }
    let files = std::fs::read_to_string(&export).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()).and_then(|decoded| files(&decoded)).ok_or("The llvm-cov export cannot be parsed.")?;
    let (mut covered, mut executable) = (0_i64, 0_i64);
    for (_, lines) in files.iter().filter(|(name, _)| relativize(root, name).is_some_and(|shown| is_production(&shown))) {
        covered += lines.0;
        executable += lines.1;
    }
    if executable == 0 {
        return Err("The llvm-cov export has no executable production lines.".to_owned());
    }
    Ok(LineCoverage { covered: u64::try_from(covered).unwrap_or(0), executable: u64::try_from(executable).unwrap_or(0) })
}

/// Every file of the export with its `(covered, count)` lines; `None` when the export does not
/// have the shape of llvm-cov's.
fn files(export: &Value) -> Option<Vec<(String, (i64, i64))>> {
    let data = match export {
        Value::Null => return Some(Vec::new()),
        Value::Object(fields) => fields.get("data").unwrap_or(&Value::Null),
        _ => return None,
    };
    let entries = match data {
        Value::Null => return Some(Vec::new()),
        Value::Array(entries) => entries,
        _ => return None,
    };
    let mut found = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.is_null()) {
        let list = match entry.as_object()?.get("files") {
            None | Some(Value::Null) => continue,
            Some(Value::Array(list)) => list,
            Some(_) => return None,
        };
        for file in list.iter().filter(|file| !file.is_null()) {
            found.push(file_lines(file.as_object()?)?);
        }
    }
    Some(found)
}

fn file_lines(file: &serde_json::Map<String, Value>) -> Option<(String, (i64, i64))> {
    let name = match file.get("filename") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(_) => return None,
    };
    let lines = file.get("summary").filter(|summary| !summary.is_null()).and_then(|summary| summary.as_object().map(|fields| fields.get("lines")));
    let counts = match lines {
        None | Some(None | Some(Value::Null)) => (0, 0),
        Some(Some(Value::Object(lines))) => (count(lines.get("covered"))?, count(lines.get("count"))?),
        Some(Some(_)) => return None,
    };
    Some((name, counts))
}

fn count(value: Option<&Value>) -> Option<i64> {
    match value {
        None | Some(Value::Null) => Some(0),
        Some(number) => number.as_i64(),
    }
}

/// Leaves out build products, Ward's files and every directory named or ending in Tests.
fn is_production(file: &str) -> bool {
    if EXCLUDED_DIRECTORIES.iter().any(|prefix| file.starts_with(prefix)) {
        return false;
    }
    let segments: Vec<&str> = file.split('/').collect();
    !segments[..segments.len() - 1].iter().any(|segment| segment.ends_with("Tests"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn export(root: &Path, files: &str) {
        assert!(std::fs::write(root.join("export.json"), format!("{{\"data\":[{{\"files\":[{files}]}}]}}")).is_ok());
    }

    fn scratch() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("ward-llvm-{}-{:?}", std::process::id(), std::thread::current().id()));
        if root.exists() {
            std::fs::remove_dir_all(&root).expect("clean");
        }
        assert!(std::fs::create_dir_all(&root).is_ok());
        root
    }

    #[test]
    fn production_files_are_summed_and_tests_builds_and_ward_files_left_out() {
        let root = scratch();
        // A Windows path goes into the JSON with its backslashes escaped.
        let shown = root.display().to_string().replace('\\', "\\\\");
        let file = |name: &str, covered: u32, count: u32| format!("{{\"filename\":\"{name}\",\"summary\":{{\"lines\":{{\"count\":{count},\"covered\":{covered}}}}}}}");
        export(&root, &[file(&format!("{shown}/Sources/A.swift"), 3, 4), file(&format!("{shown}/Tests/ATests/T.swift"), 5, 5), file(&format!("{shown}/.build/checkouts/X.swift"), 5, 5), file("Sources/B.swift", 1, 2), file(&format!("{shown}/Sources/FooTests/H.swift"), 9, 9)].join(","));
        assert_eq!(read(&root, "log\nexport.json\n"), Ok(LineCoverage { covered: 4, executable: 6 }));
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    #[test]
    fn what_the_export_cannot_say_is_named() {
        let root = scratch();
        assert_eq!(read(&root, " \n").unwrap_err(), NO_PATH);
        assert!(read(&root, "gone.json").unwrap_err().starts_with("The llvm-cov export gone.json is missing. Run the tests"));
        assert!(std::fs::write(root.join("export.json"), "[1]").is_ok());
        assert_eq!(read(&root, "export.json").unwrap_err(), "The llvm-cov export cannot be parsed.");
        export(&root, "");
        assert_eq!(read(&root, "export.json").unwrap_err(), "The llvm-cov export has no executable production lines.");
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}
