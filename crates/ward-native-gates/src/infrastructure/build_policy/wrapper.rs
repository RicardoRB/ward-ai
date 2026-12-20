//! The tool version a wrapper properties file names in its `distributionUrl`.

use super::paths;
use crate::domain::build_policy::{BuildFileError, ToolVersion};
use regex::Regex;
use std::path::Path;

const KEY: &str = "distributionUrl";

/// None when the file does not exist; an error when it names no version.
pub fn read(properties: &Path, shown: &str, tool: &str, distribution: &str) -> Result<Option<ToolVersion>, BuildFileError> {
    if !properties.is_file() {
        return Ok(None);
    }
    let text = paths::read(properties, shown)?;
    let key = Regex::new(&format!(r"(?m)^\s*{KEY}\s*[=:]\s*(\S+)")).map_err(|_| BuildFileError::new(shown, "no pattern"))?;
    let unescaped = text.replace("\\:", ":");
    let url = key.captures(&unescaped).and_then(|found| found.get(1)).ok_or_else(|| BuildFileError::new(shown, &format!("no {KEY} names a version")))?;
    let number = Regex::new(&format!(r"{}(\d+(?:\.\d+)*)", regex::escape(distribution))).map_err(|_| BuildFileError::new(shown, "no pattern"))?;
    let version = number.captures(url.as_str()).and_then(|found| found.get(1)).ok_or_else(|| BuildFileError::new(shown, &format!("{KEY} names no version")))?;
    Ok(Some(ToolVersion { tool: tool.to_owned(), version: version.as_str().to_owned(), file: shown.to_owned(), line: paths::line_of(&text, KEY) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn properties(name: &str, body: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("ward-wrapper-{name}-{}.properties", std::process::id()));
        assert!(std::fs::write(&path, body).is_ok());
        path
    }

    #[test]
    fn the_version_comes_from_the_distribution_url_with_its_line() {
        let path = properties("ok", "# c\nwrapperVersion=3\ndistributionUrl=https\\://repo.maven.apache.org/maven2/org/apache/maven/apache-maven/3.8.8/apache-maven-3.8.8-bin.zip\n");
        let found = read(&path, ".mvn/wrapper/maven-wrapper.properties", "maven", "apache-maven-").unwrap_or_default();
        assert_eq!(found.map(|tool| (tool.version, tool.line)), Some(("3.8.8".to_owned(), 3)));
        std::fs::remove_file(&path).expect("cleanup");
    }

    #[test]
    fn a_missing_file_is_none_and_a_file_without_a_version_is_an_error() {
        assert_eq!(read(Path::new("/missing/x.properties"), "x", "maven", "apache-maven-"), Ok(None));
        let none = properties("none", "other=1\n");
        assert_eq!(read(&none, "w", "maven", "apache-maven-").err().map(|e| e.0), Some("w: no distributionUrl names a version".to_owned()));
        let bad = properties("bad", "distributionUrl=https://example.com/x.zip\n");
        assert_eq!(read(&bad, "w", "maven", "apache-maven-").err().map(|e| e.0), Some("w: distributionUrl names no version".to_owned()));
        let _ = (std::fs::remove_file(&none), std::fs::remove_file(&bad));
    }
}
