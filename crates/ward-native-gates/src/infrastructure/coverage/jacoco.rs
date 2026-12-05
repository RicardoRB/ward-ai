//! Reads a JaCoCo XML report: `package`, `sourcefile` and `line nr/ci/mb/cb` elements.

use crate::domain::coverage::{Entry, FileLines, Kind, LineHits};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Whether the head of a file looks like XML or a `report` element.
pub fn accepts(head: &str) -> bool {
    let start = head.trim_start();
    start.starts_with("<?xml") || start.starts_with("<report")
}

#[derive(Default)]
struct Collector {
    entries: Vec<Entry>,
    coverable: BTreeSet<u32>,
    covered: BTreeSet<u32>,
    branches: BTreeMap<u32, u32>,
    covered_branches: BTreeMap<u32, u32>,
    directory: String,
    file: Option<String>,
}

fn attribute(tag: &BytesStart<'_>, name: &str) -> Option<String> {
    tag.attributes().flatten().find(|found| found.key.local_name().as_ref() == name).and_then(|found| found.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|value| value.into_owned()))
}

/// A positive count: like `SafeXml.intAttribute` of 0.12.x, zero, negative and malformed values are absent.
fn number(tag: &BytesStart<'_>, name: &str) -> Option<u32> {
    attribute(tag, name)?.trim().parse().ok().filter(|value| *value > 0)
}

impl Collector {
    fn visit(&mut self, tag: &BytesStart<'_>) {
        match tag.local_name().as_ref() {
            "package" => {
                self.flush();
                self.directory = attribute(tag, "name").unwrap_or_default();
            }
            "sourcefile" => {
                self.flush();
                self.file = Some(attribute(tag, "name").unwrap_or_default());
            }
            "line" => self.mark(tag),
            _ => {}
        }
    }

    fn mark(&mut self, tag: &BytesStart<'_>) {
        let (Some(_), Some(line)) = (&self.file, number(tag, "nr")) else { return };
        self.coverable.insert(line);
        if number(tag, "ci").is_some() {
            self.covered.insert(line);
        }
        let (missed, hit) = (number(tag, "mb").unwrap_or(0), number(tag, "cb").unwrap_or(0));
        if missed + hit > 0 {
            self.branches.insert(line, missed + hit);
            self.covered_branches.insert(line, hit);
        }
    }

    fn flush(&mut self) {
        let coverable = std::mem::take(&mut self.coverable);
        let covered = std::mem::take(&mut self.covered);
        let branches = std::mem::take(&mut self.branches);
        let covered_branches = std::mem::take(&mut self.covered_branches);
        if let Some(file) = self.file.take() {
            let name = if self.directory.is_empty() { file } else { format!("{}/{file}", self.directory) };
            self.entries.push(Entry { kind: Kind::PackageFile, name, lines: FileLines::new(coverable, covered, branches, covered_branches) });
        }
    }
}

/// # Errors
/// Fails with a message that names the report when it is not XML or its root is not `report`.
pub fn read(report: &Path, text: &str) -> Result<LineHits, String> {
    let shown = report.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let mut reader = Reader::from_str(text);
    let mut collector = Collector::default();
    let mut first = true;
    loop {
        match reader.read_event().map_err(|_| format!("{shown} is not a readable XML file"))? {
            Event::Start(tag) | Event::Empty(tag) => {
                let root = tag.local_name().as_ref().to_owned();
                if first && root != "report" {
                    return Err(format!("{shown} is not a JaCoCo report: the root is {root}"));
                }
                first = false;
                collector.visit(&tag);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    collector.flush();
    log::debug!("event=jacoco-read entries={}", collector.entries.len());
    Ok(LineHits { report: report.to_path_buf(), entries: collector.entries, records_branches: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = "<?xml version=\"1.0\"?><!DOCTYPE report PUBLIC \"-//JACOCO//DTD Report 1.1//EN\" \"report.dtd\"><report name=\"x\"><package name=\"a/b\"><sourcefile name=\"Foo.java\"><line nr=\"3\" mi=\"0\" ci=\"2\" mb=\"1\" cb=\"1\"/><line nr=\"4\" mi=\"1\" ci=\"0\"/></sourcefile><sourcefile name=\"Bar.java\"><line nr=\"1\" ci=\"1\"/></sourcefile></package></report>";

    #[test]
    fn sourcefiles_become_package_entries_with_lines_and_branches() {
        let hits = read(Path::new("jacoco.xml"), REPORT).expect("valid");
        assert!(accepts("<?xml") && accepts(" <report") && !accepts("SF:"));
        let names: Vec<&str> = hits.entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["a/b/Foo.java", "a/b/Bar.java"]);
        let foo = &hits.entries[0].lines;
        assert_eq!((foo.coverable.len(), foo.covered.len(), foo.branch_count(), foo.covered_branch_count()), (2, 1, 2, 1));
        assert_eq!(hits.entries[0].kind, Kind::PackageFile);
    }

    #[test]
    fn zero_and_negative_counts_are_absent_as_in_0_12_x() {
        let report = "<report><package name=\"p\"><sourcefile name=\"A.java\"><line nr=\"0\" ci=\"1\"/><line nr=\"-2\" ci=\"1\"/><line nr=\"5\" ci=\"0\" mb=\"0\" cb=\"0\"/></sourcefile></package></report>";
        let lines = &read(Path::new("j.xml"), report).expect("valid").entries[0].lines;
        assert_eq!((lines.coverable.len(), lines.covered.len(), lines.branch_count()), (1, 0, 0));
    }

    #[test]
    fn another_root_or_broken_xml_is_refused_by_name() {
        assert_eq!(read(Path::new("c.xml"), "<coverage/>").unwrap_err(), "c.xml is not a JaCoCo report: the root is coverage");
        assert_eq!(read(Path::new("c.xml"), "<report><a></b></report>").unwrap_err(), "c.xml is not a readable XML file");
    }
}
