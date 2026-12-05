//! Reads a Cobertura report, which Coverlet writes for .NET: the per-line hits of its `class`
//! elements. A class that is nested or compiler-generated names the same file as its owner, so the
//! entries are merged by file name downstream.

use super::xml::{attribute, number};
use crate::domain::coverage::{Entry, FileLines, Kind, LineHits};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Whether the head of a file holds the `coverage` root element.
pub fn accepts(head: &str) -> bool {
    head.contains("<coverage ") || head.contains("<coverage>")
}

#[derive(Default)]
struct Collector {
    entries: Vec<Entry>,
    coverable: BTreeSet<u32>,
    covered: BTreeSet<u32>,
    branches: BTreeMap<u32, u32>,
    covered_branches: BTreeMap<u32, u32>,
    file: String,
}

impl Collector {
    fn visit(&mut self, tag: &BytesStart<'_>) {
        match tag.local_name().as_ref() {
            "class" => {
                self.flush();
                self.file = attribute(tag, "filename").unwrap_or_default();
            }
            "line" => self.mark(tag),
            _ => {}
        }
    }

    fn mark(&mut self, tag: &BytesStart<'_>) {
        let Some(line) = number(tag, "number").filter(|_| !self.file.is_empty()) else { return };
        self.coverable.insert(line);
        if number(tag, "hits").is_some() {
            self.covered.insert(line);
        }
        if let Some((hit, total)) = attribute(tag, "condition-coverage").as_deref().and_then(conditions) {
            self.covered_branches.insert(line, hit);
            self.branches.insert(line, total);
        }
    }

    fn flush(&mut self) {
        let lines = FileLines::new(std::mem::take(&mut self.coverable), std::mem::take(&mut self.covered), std::mem::take(&mut self.branches), std::mem::take(&mut self.covered_branches));
        let file = std::mem::take(&mut self.file);
        if !file.is_empty() {
            self.entries.push(Entry { kind: Kind::Path, name: file, lines });
        }
    }
}

/// The first `(covered/total)` of a `condition-coverage` value such as `50% (1/2)`.
fn conditions(text: &str) -> Option<(u32, u32)> {
    let digits = |part: &str| (!part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())).then(|| part.parse::<u32>().ok()).flatten();
    text.split('(').skip(1).find_map(|tail| {
        let (pair, _) = tail.split_once(')')?;
        let (hit, total) = pair.split_once('/')?;
        Some((digits(hit)?, digits(total)?))
    })
}

/// # Errors
/// Fails with a message that names the report when it is not XML or its root is not `coverage`.
pub fn read(report: &Path, text: &str) -> Result<LineHits, String> {
    let shown = report.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let mut reader = Reader::from_str(text);
    let mut collector = Collector::default();
    let mut first = true;
    loop {
        match reader.read_event().map_err(|_| format!("{shown} is not a readable XML file"))? {
            Event::Start(tag) | Event::Empty(tag) => {
                let root = tag.local_name().as_ref().to_owned();
                if first && root != "coverage" {
                    return Err(format!("{shown} is not a Cobertura report: the root is {root}"));
                }
                first = false;
                collector.visit(&tag);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    collector.flush();
    log::debug!("event=cobertura-read entries={}", collector.entries.len());
    Ok(LineHits { report: report.to_path_buf(), entries: collector.entries, records_branches: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = "<?xml version=\"1.0\"?><coverage line-rate=\"1\"><packages><package name=\"P\"><classes><class name=\"A\" filename=\"src/A.cs\"><lines><line number=\"3\" hits=\"2\" branch=\"True\" condition-coverage=\"50% (1/2)\"/><line number=\"4\" hits=\"0\"/><line number=\"0\" hits=\"1\"/></lines></class><class name=\"A/Inner\" filename=\"src/A.cs\"><lines><line number=\"9\" hits=\"1\"/></lines></class><class name=\"B\"><lines><line number=\"1\" hits=\"1\"/></lines></class></classes></package></packages></coverage>";

    #[test]
    fn classes_become_path_entries_with_lines_and_branches() {
        let hits = read(Path::new("coverage.cobertura.xml"), REPORT).expect("valid");
        assert!(accepts("<?xml?><coverage line-rate") && accepts("<coverage>") && !accepts("<report>"));
        assert_eq!(hits.entries.len(), 2);
        let first = &hits.entries[0];
        assert_eq!((first.kind, first.name.as_str()), (Kind::Path, "src/A.cs"));
        assert_eq!((first.lines.coverable.len(), first.lines.covered.len(), first.lines.branch_count(), first.lines.covered_branch_count()), (2, 1, 2, 1));
    }

    #[test]
    fn a_foreign_root_and_broken_xml_are_named() {
        assert_eq!(read(Path::new("x.xml"), "<report/>").unwrap_err(), "x.xml is not a Cobertura report: the root is report");
        assert_eq!(read(Path::new("x.xml"), "<coverage><class></coverage>").unwrap_err(), "x.xml is not a readable XML file");
        assert_eq!(conditions("100% (2/2) (1/2)"), Some((2, 2)));
        assert_eq!(conditions("(a/b) (3/4)"), Some((3, 4)));
        assert_eq!(conditions("no pair"), None);
    }
}
