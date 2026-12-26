//! Writes a report file as UTF-8: a temporary file in the same directory, then a rename, so a
//! reader never sees half a report.

use crate::infrastructure::best_effort::best_effort;
use crate::domain::gate::ReportSink;
use std::fs;
use std::path::Path;

#[derive(Default)]
pub struct FileReportSink;

impl ReportSink for FileReportSink {
    fn persist(&self, target: &Path, content: &str) -> Result<(), String> {
        let absolute = std::path::absolute(target).map_err(|e| e.to_string())?;
        let directory = absolute.parent().ok_or("no directory")?;
        fs::create_dir_all(directory).map_err(|e| e.to_string())?;
        let temporary = directory.join(format!(".ward-report-{}.tmp", std::process::id()));
        fs::write(&temporary, content).map_err(|e| e.to_string())?;
        fs::rename(&temporary, &absolute).map_err(|e| {
            best_effort("temporary-file-removal-failed", fs::remove_file(&temporary));
            e.to_string()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_is_written_with_its_directories_and_replaces_an_older_one() {
        let dir = std::env::temp_dir().join(format!("ward-cli-sink-{}", std::process::id()));
        let file = dir.join("a/b/report.json");
        FileReportSink.persist(&file, "one").unwrap();
        FileReportSink.persist(&file, "two").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "two");
        assert_eq!(fs::read_dir(dir.join("a/b")).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_target_that_cannot_be_written_is_an_error() {
        let dir = std::env::temp_dir().join(format!("ward-cli-sink-bad-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert!(FileReportSink.persist(&dir, "x").is_err());
        assert!(FileReportSink.persist(Path::new("/"), "x").is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
