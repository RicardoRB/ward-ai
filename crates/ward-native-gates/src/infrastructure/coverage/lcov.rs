//! Reads an lcov report: `SF:` starts a record, `DA:` and `BRDA:` mark lines and branches.

use crate::domain::coverage::{Entry, FileLines, Kind, LineHits};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The position of the `taken` count in the data of a `BRDA:` record: line, block, branch, taken.
const BRANCH_TAKEN_FIELD: usize = 3;

/// Whether the head of a file looks like lcov.
pub fn accepts(head: &str) -> bool {
    let start = head.trim_start();
    start.starts_with("TN:") || start.starts_with("SF:")
}

#[derive(Default)]
struct Record {
    name: Option<String>,
    coverable: BTreeSet<u32>,
    covered: BTreeSet<u32>,
    branches: BTreeMap<u32, u32>,
    covered_branches: BTreeMap<u32, u32>,
}

/// # Errors
/// Fails with a message that names the report when a record is missing its `SF` line, a data line
/// is malformed, or the last record has no `end_of_record`.
pub fn read(report: &Path, text: &str) -> Result<LineHits, String> {
    let shown = report.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let mut entries = Vec::new();
    let mut record = Record::default();
    let mut records_branches = false;
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(name) = line.strip_prefix("SF:") {
            record.name = Some(name.to_owned());
        } else if let Some(data) = line.strip_prefix("DA:") {
            named(&record, &shown)?;
            mark_line(&mut record, data).ok_or_else(|| format!("{shown} is not an lcov report: a DA line is malformed"))?;
        } else if let Some(data) = line.strip_prefix("BRDA:") {
            named(&record, &shown)?;
            records_branches = true;
            mark_branch(&mut record, data).ok_or_else(|| format!("{shown} is not an lcov report: a BRDA line is malformed"))?;
        } else if line.starts_with("BRF:") {
            named(&record, &shown)?;
            records_branches = true;
        } else if line == "end_of_record" {
            named(&record, &shown)?;
            entries.push(close(std::mem::take(&mut record)));
        }
    }
    if record.name.is_some() {
        return Err(format!("{shown} is truncated: no end_of_record"));
    }
    log::debug!("event=lcov-read entries={}", entries.len());
    Ok(LineHits { report: report.to_path_buf(), entries, records_branches })
}

fn named(record: &Record, shown: &str) -> Result<(), String> {
    record.name.as_ref().map(|_| ()).ok_or_else(|| format!("{shown} is not an lcov report: a record has no SF line"))
}

fn close(record: Record) -> Entry {
    Entry { kind: Kind::Path, name: record.name.unwrap_or_default(), lines: FileLines::new(record.coverable, record.covered, record.branches, record.covered_branches) }
}

fn rounded(text: &str) -> Option<i64> {
    let value: f64 = text.trim().parse().ok()?;
    Some(value.round() as i64)
}

fn mark_line(record: &mut Record, data: &str) -> Option<()> {
    let parts: Vec<&str> = data.split(',').collect();
    let number: u32 = parts.first()?.trim().parse().ok()?;
    let hits = rounded(parts.get(1)?)?;
    record.coverable.insert(number);
    if hits > 0 {
        record.covered.insert(number);
    }
    Some(())
}

fn mark_branch(record: &mut Record, data: &str) -> Option<()> {
    let parts: Vec<&str> = data.split(',').collect();
    let number: u32 = parts.first()?.trim().parse().ok()?;
    let taken = parts.get(BRANCH_TAKEN_FIELD)?.trim();
    *record.branches.entry(number).or_insert(0) += 1;
    if taken != "-" && rounded(taken)? > 0 {
        *record.covered_branches.entry(number).or_insert(0) += 1;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_text(text: &str) -> Result<LineHits, String> {
        read(Path::new("coverage.lcov"), text)
    }

    #[test]
    fn records_give_lines_and_branches() {
        let hits = read_text("TN:\nSF:src/a.py\nDA:1,1\nDA:2,0\nBRDA:2,0,0,1\nBRDA:2,0,1,-\nend_of_record\n").expect("valid");
        assert!(hits.records_branches && accepts("TN:x") && accepts("  SF:a") && !accepts("<?xml"));
        let lines = &hits.entries[0].lines;
        assert_eq!((hits.entries[0].name.as_str(), lines.coverable.len(), lines.covered.len()), ("src/a.py", 2, 1));
        assert_eq!((lines.branch_count(), lines.covered_branch_count()), (2, 1));
    }

    #[test]
    fn malformed_and_truncated_reports_are_refused_by_name() {
        assert!(read_text("DA:1,1\n").unwrap_err().contains("a record has no SF line"));
        assert!(read_text("SF:a\nDA:x,1\nend_of_record\n").unwrap_err().contains("a DA line is malformed"));
        assert!(read_text("SF:a\nBRDA:1,0,0\nend_of_record\n").unwrap_err().contains("a BRDA line is malformed"));
        assert_eq!(read_text("SF:a\nDA:1,1\n").unwrap_err(), "coverage.lcov is truncated: no end_of_record");
        assert!(!read_text("SF:a\nBRF:0\nend_of_record\n").expect("valid").entries.is_empty());
    }
}
