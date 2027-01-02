//! What the change says it means to move: `testdata/findings/intended/*.txt` names rules, with the
//! reason of each, and `testdata/findings/accepted/*.txt` records the losses of security rules that
//! a person accepted. Only the files the change itself adds or edits count, so nothing an earlier
//! change left allows anything.

use super::catalog::Catalogs;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

pub const INTENDED: &str = "testdata/findings/intended";
pub const ACCEPTED: &str = "testdata/findings/accepted";
/// The names an intended entry may hold besides rule ids.
const OTHER_NAMES: [&str; 2] = ["syntax", "skipped-files"];
/// `rule | place | person | reason`.
const ACCEPTED_FIELDS: usize = 4;

/// The person who accepted one loss.
#[derive(Debug, PartialEq)]
pub struct Acceptance {
    pub person: String,
    pub reason: String,
}

/// The allowances of the change.
#[derive(Debug, Default)]
pub struct Allowances {
    /// Rule id, `syntax` or `skipped-files` to why the change moves it.
    pub intended: BTreeMap<String, String>,
    /// Rule id and `file:line:column`, or `removed`.
    pub accepted: BTreeMap<(String, String), Acceptance>,
}

fn git(repo: &Path, arguments: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["-c", "core.quotePath=false"])
        .args(arguments)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !output.status.success() {
        return Err(format!("git {arguments:?}: {}", String::from_utf8_lossy(&output.stderr)));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The files below `directory` that differ from the merge base of `base`, committed or not.
fn changed(repo: &Path, base: &str, directory: &str) -> Result<Vec<String>, String> {
    let fork = git(repo, &["merge-base", base, "HEAD"])?;
    let mut files: Vec<String> = git(
        repo,
        &["diff", "--name-only", "--no-renames", "--diff-filter=AM", fork.trim(), "--", directory],
    )?
        .lines()
        .map(str::to_owned)
        .collect();
    let untracked = git(repo, &["ls-files", "--others", "--exclude-standard", "--", directory])?;
    files.extend(untracked.lines().map(str::to_owned));
    files.retain(|file| file.ends_with(".txt"));
    files.sort();
    files.dedup();
    Ok(files)
}

/// The lines of the changed files of `directory`, each with where it stands.
fn entries(repo: &Path, base: &str, directory: &str) -> Result<Vec<(String, String)>, String> {
    let mut entries = Vec::new();
    for file in changed(repo, base, directory)? {
        let text = fs::read_to_string(repo.join(&file)).map_err(|e| format!("{file}: {e}"))?;
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if !line.is_empty() && !line.starts_with('#') {
                entries.push((format!("{file}:{}", number + 1), line.to_owned()));
            }
        }
    }
    Ok(entries)
}

/// Reads the allowances of the change since `base`.
///
/// # Errors
/// Fails for a line that is not an entry, or that names a rule neither binary bundles.
pub fn read(repo: &Path, base: &str, catalogs: &Catalogs) -> Result<Allowances, String> {
    let mut allowances = Allowances::default();
    for (place, line) in entries(repo, base, INTENDED)? {
        let (rule, reason) = intended(&line).map_err(|e| format!("{place}: {e}"))?;
        if !catalogs.knows(&rule) && !OTHER_NAMES.contains(&rule.as_str()) {
            return Err(format!("{place}: {rule} is no rule of either binary"));
        }
        allowances.intended.insert(rule, reason);
    }
    for (place, line) in entries(repo, base, ACCEPTED)? {
        let (key, acceptance) = accepted(&line).map_err(|e| format!("{place}: {e}"))?;
        allowances.accepted.insert(key, acceptance);
    }
    Ok(allowances)
}

fn intended(line: &str) -> Result<(String, String), String> {
    match line.split_once('|').map(|(rule, reason)| (rule.trim(), reason.trim())) {
        Some((rule, reason)) if !rule.is_empty() && !reason.is_empty() => {
            Ok((rule.to_owned(), reason.to_owned()))
        }
        _ => Err("expected `rule id | reason`".to_owned()),
    }
}

fn accepted(line: &str) -> Result<((String, String), Acceptance), String> {
    let fields: Vec<&str> = line.splitn(ACCEPTED_FIELDS, '|').map(str::trim).collect();
    if fields.len() != ACCEPTED_FIELDS || fields.iter().any(|field| field.is_empty()) {
        return Err("expected `rule id | file:line:column | who accepted | reason`".to_owned());
    }
    // The report prints ready lines with `<...>` where the person writes.
    if fields[2..].iter().any(|field| field.contains(['<', '>'])) {
        return Err("write who accepted the loss and why in place of the <...>".to_owned());
    }
    let acceptance = Acceptance { person: fields[2].to_owned(), reason: fields[3].to_owned() };
    Ok(((fields[0].to_owned(), fields[1].to_owned()), acceptance))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_intended_entry_needs_a_rule_and_a_reason() {
        assert_eq!(intended("ward:java/a | narrower").unwrap().0, "ward:java/a");
        assert!(intended("ward:java/a").is_err());
        assert!(intended("ward:java/a |  ").is_err());
    }

    #[test]
    fn an_acceptance_needs_a_place_a_person_and_a_reason() {
        let ((rule, place), acceptance) = accepted("ward:java/a | x.java:1:2 | Ana | proven safe").unwrap();
        assert_eq!((rule.as_str(), place.as_str()), ("ward:java/a", "x.java:1:2"));
        assert_eq!(acceptance.person, "Ana");
        assert!(accepted("ward:java/a | x.java:1:2 | Ana").is_err());
        assert!(accepted("ward:java/a | x.java:1:2 |  | why").is_err());
        assert!(accepted("ward:java/a | x.java:1:2 | <who> | why").is_err());
    }
}
