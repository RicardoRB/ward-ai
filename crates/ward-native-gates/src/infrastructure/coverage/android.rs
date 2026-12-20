//! Reads the production line coverage of the JaCoCo XML reports that AGP writes for the debug unit
//! tests, summed over every module that has one.

use super::files::module_directories;
use super::xml::attribute;
use crate::domain::coverage::LineCoverage;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::path::Path;

// shortcut: AGP's debug unit-test JaCoCo XML is assumed at this path, not checked against a live
// AGP build; confirm it before relying on the gate in a release.
const REPORT: &str = "build/reports/coverage/test/debug/report.xml";
const RUN_TESTS_FIRST: &str = " Run the android-coverage check's command, which writes the report.";

/// # Errors
/// Fails with why the reports cannot be used.
pub fn read(root: &Path) -> Result<LineCoverage, String> {
    let reports: Vec<_> = module_directories(root).into_iter().map(|directory| directory.join(REPORT)).filter(|report| report.is_file()).collect();
    if reports.is_empty() {
        return Err(format!("No JaCoCo XML report was found under build/reports.{RUN_TESTS_FIRST}"));
    }
    let (mut covered, mut missed) = (0_u64, 0_u64);
    for report in &reports {
        let shown = report.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let (hit, lost) = std::fs::read_to_string(report).ok().and_then(|text| totals(&text)).ok_or_else(|| format!("{shown} cannot be parsed as a JaCoCo report."))?;
        covered += hit;
        missed += lost;
    }
    if covered + missed == 0 {
        return Err("The JaCoCo report has no executable lines. Enable unit test coverage for the debug build type.".to_owned());
    }
    Ok(LineCoverage { covered, executable: covered + missed })
}

/// The covered and missed LINE counts of the counter that is a direct child of the report element,
/// which holds the totals of every package; `None` when the XML or a count is unreadable.
fn totals(text: &str) -> Option<(u64, u64)> {
    let mut reader = Reader::from_str(text);
    let mut depth = 0_usize;
    let mut found = None;
    loop {
        match reader.read_event().ok()? {
            Event::Start(tag) => {
                depth += 1;
                found = found.or_else(|| line_counter(depth, &tag));
            }
            Event::Empty(tag) => found = found.or_else(|| line_counter(depth + 1, &tag)),
            Event::End(_) => depth = depth.checked_sub(1)?,
            Event::Eof => break,
            _ => {}
        }
    }
    found.unwrap_or(Ok((0, 0))).ok()
}

/// The counts of a LINE counter at the report's top level; `Err` when it is one and a count is unreadable.
fn line_counter(depth: usize, tag: &BytesStart<'_>) -> Option<Result<(u64, u64), ()>> {
    let value = |name: &str| attribute(tag, name);
    let counts = || Some((value("covered")?.trim().parse().ok()?, value("missed")?.trim().parse().ok()?));
    (depth == 2 && tag.local_name().as_ref() == "counter" && value("type").as_deref() == Some("LINE")).then(|| counts().ok_or(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT_XML: &str = "<?xml version=\"1.0\"?><!DOCTYPE report PUBLIC \"-//JACOCO//DTD Report 1.1//EN\" \"report.dtd\"><report name=\"m\"><package name=\"p\"><counter type=\"LINE\" missed=\"90\" covered=\"90\"/></package><counter type=\"INSTRUCTION\" missed=\"1\" covered=\"1\"/><counter type=\"LINE\" missed=\"6\" covered=\"4\"/></report>";

    #[test]
    fn the_total_line_counter_of_the_report_element_is_read() {
        assert_eq!(totals(REPORT_XML), Some((4, 6)));
        assert_eq!(totals("<report><package/></report>"), Some((0, 0)));
        assert_eq!(totals("<report><counter type=\"LINE\" missed=\"x\" covered=\"1\"/></report>"), None);
        assert_eq!(totals("<report><a></report>"), None);
    }

    #[test]
    fn reports_are_summed_over_modules_and_each_problem_is_named() {
        let root = std::env::temp_dir().join(format!("ward-android-{}", std::process::id()));
        if root.exists() {
            std::fs::remove_dir_all(&root).expect("clean");
        }
        assert!(std::fs::create_dir_all(&root).is_ok());
        assert!(read(&root).unwrap_err().starts_with("No JaCoCo XML report was found under build/reports."));
        for module in ["app", "lib"] {
            let directory = root.join(module).join("build/reports/coverage/test/debug");
            assert!(std::fs::create_dir_all(&directory).is_ok());
            assert!(std::fs::write(directory.join("report.xml"), REPORT_XML).is_ok());
        }
        assert_eq!(read(&root), Ok(LineCoverage { covered: 8, executable: 20 }));
        assert!(std::fs::write(root.join("app/build/reports/coverage/test/debug/report.xml"), "<report><a></report>").is_ok());
        assert_eq!(read(&root).unwrap_err(), "report.xml cannot be parsed as a JaCoCo report.");
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}
