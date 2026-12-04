//! Check 3: `ward check --format json` of the reference and the candidate, byte for byte.

use crate::run::{Scratch, Ward, copy_tree, parallel, say, ward_toml};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The gates every pinned project runs: the native ones, which need no external tool.
const GATES: [(&str, &str); 4] = [
    ("format", "ward-format"),
    ("ward", "ward"),
    ("secrets", "secrets"),
    ("build-policy", "build-policy"),
];
const RULES: &str = "version = 1\n[select]\npreset = \"strict\"\n";
/// Directory below a scratch root in which the projects are copied and checked.
const RUN_DIR: &str = "ward-parity-json";

/// One line of `projects.txt`: `<name> | <directory> | <broken file, or empty>`.
#[derive(Debug, PartialEq)]
pub struct Project {
    pub name: String,
    pub source: PathBuf,
    /// A source file with a syntax error: it carries the syntax-error scenario.
    pub broken: Option<String>,
}

/// Reads and parses `projects.txt`; the projects are relative to its directory.
pub fn load_projects(list: &Path) -> Result<Vec<Project>, String> {
    let text = fs::read_to_string(list).map_err(|e| format!("{}: {e}", list.display()))?;
    parse_projects(&text, list.parent().unwrap_or(Path::new(".")))
}

/// Reads and parses the list of intended differences.
pub fn load_intended(file: &Path) -> Result<Vec<Intended>, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    parse_intended(&text)
}

pub fn parse_projects(text: &str, base: &Path) -> Result<Vec<Project>, String> {
    let mut projects = Vec::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let parts: Vec<&str> = line.split('|').map(str::trim).collect();
        if parts.len() != 3 {
            return Err(format!(
                "projects.txt: expected `name | dir | broken-file`: {line}"
            ));
        }
        projects.push(Project {
            name: parts[0].to_owned(),
            source: base.join(parts[1]),
            broken: (!parts[2].is_empty()).then(|| parts[2].to_owned()),
        });
    }
    Ok(projects)
}

/// An intended difference: the JSON location (a prefix of a path such as
/// `checks[1].findings[0].message`) in one project, and why it is intended.
#[derive(Debug, PartialEq)]
pub struct Intended {
    pub project: String,
    pub location: String,
    pub reason: String,
}

pub fn parse_intended(text: &str) -> Result<Vec<Intended>, String> {
    let mut entries = Vec::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let parts: Vec<&str> = line.splitn(3, '|').map(str::trim).collect();
        if parts.len() != 3 || parts[2].is_empty() {
            return Err(format!(
                "intended differences: expected `project | location | reason`: {line}"
            ));
        }
        entries.push(Intended {
            project: parts[0].to_owned(),
            location: parts[1].to_owned(),
            reason: parts[2].to_owned(),
        });
    }
    Ok(entries)
}

/// Zeroes the run time, the only value that changes between two runs of one program, and masks
/// line, column and message of the finding of a broken file (ANTLR and tree-sitter recover
/// differently, so they are not compared).
pub fn normalize(text: &str, broken: Option<&str>) -> Result<Value, String> {
    let mut value: Value = serde_json::from_str(text)
        .map_err(|error| format!("not JSON ({error}): {}", head(text)))?;
    walk(&mut value, broken);
    Ok(value)
}

fn walk(value: &mut Value, broken: Option<&str>) {
    match value {
        Value::Object(map) => {
            if map.contains_key("durationMs") {
                map.insert("durationMs".to_owned(), Value::from(0));
            }
            let masked = broken.is_some_and(|file| {
                map.get("file").and_then(Value::as_str) == Some(file) && map.contains_key("rule")
            });
            if masked {
                for key in ["line", "column", "message"] {
                    if map.contains_key(key) {
                        map.insert(key.to_owned(), Value::Null);
                    }
                }
            }
            map.values_mut().for_each(|child| walk(child, broken));
        }
        Value::Array(items) => items.iter_mut().for_each(|child| walk(child, broken)),
        _ => {}
    }
}

fn head(text: &str) -> String {
    text.chars().take(120).collect()
}

/// Number of findings, over every gate, that name `file`.
pub fn findings_on(value: &Value, file: &str) -> usize {
    let mut count = 0;
    count_findings(value, file, &mut count);
    count
}

fn count_findings(value: &Value, file: &str, count: &mut usize) {
    match value {
        Value::Object(map) => {
            if map.contains_key("rule") && map.get("file").and_then(Value::as_str) == Some(file) {
                *count += 1;
            }
            map.values()
                .for_each(|child| count_findings(child, file, count));
        }
        Value::Array(items) => items
            .iter()
            .for_each(|child| count_findings(child, file, count)),
        _ => {}
    }
}

/// The JSON locations at which two documents differ, in document order.
pub fn diff_paths(a: &Value, b: &Value) -> Vec<String> {
    let mut paths = Vec::new();
    diff(a, b, String::new(), &mut paths);
    paths
}

fn diff(a: &Value, b: &Value, path: String, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for (key, left) in x {
                let here = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                match y.get(key) {
                    Some(right) => diff(left, right, here, out),
                    None => out.push(here),
                }
            }
            for key in y.keys().filter(|key| !x.contains_key(*key)) {
                out.push(if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                });
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            for index in 0..x.len().max(y.len()) {
                let here = format!("{path}[{index}]");
                match (x.get(index), y.get(index)) {
                    (Some(left), Some(right)) => diff(left, right, here, out),
                    _ => out.push(here),
                }
            }
        }
        _ if a == b => {}
        _ => out.push(path),
    }
}

/// The offset of the first byte at which two texts differ, if they do.
pub fn first_diff_byte(a: &str, b: &str) -> Option<usize> {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    (0..x.len().max(y.len())).find(|&i| x.get(i) != y.get(i))
}

fn context(text: &str, offset: usize) -> String {
    let mut start = offset.saturating_sub(40);
    while !text.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = (offset + 40).min(text.len());
    while !text.is_char_boundary(end) {
        end += 1;
    }
    text[start..end].to_owned()
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Equal,
    /// Every differing location is covered by an entry of the list file.
    Explained(Vec<String>),
    Different {
        offset: usize,
        reference: String,
        candidate: String,
        unexplained: Vec<String>,
    },
    Failed(String),
}

fn covers(entry: &Intended, project: &str, path: &str) -> bool {
    entry.project == project
        && (path == entry.location
            || path.starts_with(&format!("{}.", entry.location))
            || path.starts_with(&format!("{}[", entry.location)))
}

/// Compares two raw outputs of one project.
pub fn compare(
    project: &Project,
    reference: &str,
    candidate: &str,
    intended: &[Intended],
) -> Outcome {
    let broken = project.broken.as_deref();
    let (a, b) = match (normalize(reference, broken), normalize(candidate, broken)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(error), _) => return Outcome::Failed(format!("reference: {error}")),
        (_, Err(error)) => return Outcome::Failed(format!("candidate: {error}")),
    };
    if let Some(file) = broken {
        for (who, value) in [("reference", &a), ("candidate", &b)] {
            let count = findings_on(value, file);
            if count != 1 {
                return Outcome::Failed(format!(
                    "{who} reports {count} findings on the broken file {file}, expected exactly 1"
                ));
            }
        }
    }
    let (text_a, text_b) = (a.to_string(), b.to_string());
    let Some(offset) = first_diff_byte(&text_a, &text_b) else {
        return Outcome::Equal;
    };
    let paths = diff_paths(&a, &b);
    let unexplained: Vec<String> = paths
        .iter()
        .filter(|path| {
            !intended
                .iter()
                .any(|entry| covers(entry, &project.name, path))
        })
        .cloned()
        .collect();
    if unexplained.is_empty() {
        Outcome::Explained(paths)
    } else {
        Outcome::Different {
            offset,
            reference: context(&text_a, offset),
            candidate: context(&text_b, offset),
            unexplained,
        }
    }
}

fn run_one(ward: &Ward, project: &Project, work: &Path) -> Result<String, String> {
    let dir = work.join(RUN_DIR).join(&project.name);
    let _ = fs::remove_dir_all(&dir);
    copy_tree(
        &project.source,
        &dir,
        &["target", "node_modules", ".git", ".ward"],
    )
    .map_err(|error| format!("{}: {error}", project.source.display()))?;
    unmask_broken(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join("ward.toml"), ward_toml(&GATES)).map_err(|e| e.to_string())?;
    fs::write(dir.join("ward-rules.toml"), RULES).map_err(|e| e.to_string())?;
    ward.check_json(&dir, &["--gate", "format,ward,secrets,build-policy"])
}

/// Broken sources are committed as `<name>.broken` so that the repository's own format and
/// analysis gates do not read them; the copy under test gets the real name.
fn unmask_broken(dir: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            unmask_broken(&path)?;
        } else if path.extension().is_some_and(|ext| ext == "broken") {
            fs::rename(&path, path.with_extension(""))?;
        }
    }
    Ok(())
}

/// Runs both programs over every project, each in its own scratch root with the same path
/// below it, and prints one line per project. Returns whether every project is equal or explained.
pub fn run(
    reference: &Ward,
    candidate: &Ward,
    projects: &[Project],
    intended: &[Intended],
    jobs: usize,
    out: &mut dyn Write,
) -> Result<bool, String> {
    let scratch_a = Scratch::new("reference").map_err(|e| e.to_string())?;
    let scratch_b = Scratch::new("candidate").map_err(|e| e.to_string())?;
    // The root of the project is part of the JSON; `normalize_root` makes the two scratch roots equal.
    let mut ok = true;
    let outcomes = parallel(projects, jobs, |project| {
        let a = run_one(reference, project, scratch_a.path());
        let b = run_one(candidate, project, scratch_b.path());
        (a, b)
    });
    for (project, (a, b)) in projects.iter().zip(outcomes) {
        let outcome = match (a, b) {
            (Ok(a), Ok(b)) => compare(
                project,
                &normalize_root(&a, scratch_a.path()),
                &normalize_root(&b, scratch_b.path()),
                intended,
            ),
            (Err(error), _) | (_, Err(error)) => Outcome::Failed(error),
        };
        ok &= report(out, &project.name, &outcome);
    }
    Ok(ok)
}

/// The two runs use different scratch roots; the root is replaced by a fixed text.
fn normalize_root(text: &str, root: &Path) -> String {
    let real = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    [real.as_path(), root]
        .iter()
        .fold(text.to_owned(), |text, form| {
            text.replace(&*form.to_string_lossy(), "<root>")
        })
}

fn report(out: &mut dyn Write, name: &str, outcome: &Outcome) -> bool {
    match outcome {
        Outcome::Equal => say!(out, "OK        {name}"),
        Outcome::Explained(paths) => say!(out, "EXPLAINED {name}: {}", paths.join(", ")),
        Outcome::Different {
            offset,
            reference,
            candidate,
            unexplained,
        } => {
            say!(
                out,
                "DIFFERENT {name}: first differing byte {offset}; at {}",
                unexplained[0]
            );
            say!(out, "            reference: …{reference}…");
            say!(out, "            candidate: …{candidate}…");
        }
        Outcome::Failed(why) => say!(out, "FAILED    {name}: {why}"),
    }
    matches!(outcome, Outcome::Equal | Outcome::Explained(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str, broken: Option<&str>) -> Project {
        Project {
            name: name.to_owned(),
            source: PathBuf::new(),
            broken: broken.map(str::to_owned),
        }
    }

    const BASE: &str = r#"{"checks":[{"name":"ward","durationMs":12,"findings":[{"rule":"r","file":"a.py","line":1,"column":2,"message":"m"}]}]}"#;

    #[test]
    fn equal_when_only_the_run_time_differs() {
        let other = BASE.replace("\"durationMs\":12", "\"durationMs\":999");
        assert_eq!(
            compare(&project("p", None), BASE, &other, &[]),
            Outcome::Equal
        );
    }

    #[test]
    fn shows_the_first_differing_byte_of_a_changed_finding() {
        let other = BASE.replace("\"line\":1", "\"line\":7");
        let Outcome::Different {
            offset,
            unexplained,
            ..
        } = compare(&project("p", None), BASE, &other, &[])
        else {
            panic!("expected a difference");
        };
        assert_eq!(unexplained, vec!["checks[0].findings[0].line"]);
        assert_eq!(&BASE[offset - 5..offset], "line\"");
    }

    #[test]
    fn a_listed_difference_is_explained_only_for_its_project() {
        let other = BASE.replace("\"line\":1", "\"line\":7");
        let entry = Intended {
            project: "p".into(),
            location: "checks[0].findings[0]".into(),
            reason: "r".into(),
        };
        assert!(matches!(
            compare(&project("p", None), BASE, &other, &[entry]),
            Outcome::Explained(_)
        ));
        let entry = Intended {
            project: "q".into(),
            location: "checks".into(),
            reason: "r".into(),
        };
        assert!(matches!(
            compare(&project("p", None), BASE, &other, &[entry]),
            Outcome::Different { .. }
        ));
    }

    #[test]
    fn the_broken_file_ignores_line_column_and_message() {
        let other = BASE.replace(
            "\"line\":1,\"column\":2,\"message\":\"m\"",
            "\"line\":9,\"column\":9,\"message\":\"x\"",
        );
        assert_eq!(
            compare(&project("b", Some("a.py")), BASE, &other, &[]),
            Outcome::Equal
        );
    }

    #[test]
    fn the_broken_file_must_have_exactly_one_finding() {
        let two = BASE.replace(
            "}]}]}",
            "},{\"rule\":\"s\",\"file\":\"a.py\",\"line\":1}]}]}",
        );
        assert!(
            matches!(compare(&project("b", Some("a.py")), BASE, &two, &[]), Outcome::Failed(why) if why.starts_with("candidate reports 2"))
        );
        let none = BASE.replace("a.py", "z.py");
        assert!(
            matches!(compare(&project("b", Some("a.py")), &none, BASE, &[]), Outcome::Failed(why) if why.starts_with("reference reports 0"))
        );
    }

    #[test]
    fn a_different_rule_on_the_broken_file_is_still_a_difference() {
        let other = BASE.replace("\"rule\":\"r\"", "\"rule\":\"other\"");
        assert!(matches!(
            compare(&project("b", Some("a.py")), BASE, &other, &[]),
            Outcome::Different { .. }
        ));
    }

    #[test]
    fn parses_the_list_files() {
        let projects = parse_projects(
            "# c\na | fixtures/a | \nb | broken/b | B.java\n",
            Path::new("/x"),
        )
        .unwrap();
        assert_eq!(projects[1].broken.as_deref(), Some("B.java"));
        assert_eq!(projects[0].source, PathBuf::from("/x/fixtures/a"));
        assert!(parse_intended("p | checks[0] | because\n").is_ok());
        assert!(parse_intended("p | checks[0] |\n").is_err());
    }
}
