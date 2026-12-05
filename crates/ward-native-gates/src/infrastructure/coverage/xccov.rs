//! Reads production line coverage from the report `xcrun xccov view --report --json` prints,
//! leaving out test bundles.

use crate::domain::coverage::LineCoverage;
use serde_json::Value;

const RUN_TESTS_FIRST: &str = " Run the xcodebuild-test check first, so .ward/reports/xcode/tests.xcresult exists.";

/// # Errors
/// Fails with why the report cannot be used.
pub fn read(stdout: &str) -> Result<LineCoverage, String> {
    let start = if stdout.starts_with('{') { Some(0) } else { stdout.find("\n{").map(|at| at + 1) };
    let Some(start) = start else { return Err(format!("xccov printed no JSON report.{RUN_TESTS_FIRST}")) };
    let targets = serde_json::from_str::<Value>(&stdout[start..]).ok().and_then(|report| production(&report)).ok_or("xccov's JSON report cannot be parsed.")?;
    let (covered, executable) = targets.iter().fold((0_i64, 0_i64), |(covered, executable), (hit, lines)| (covered + hit, executable + lines));
    if executable == 0 {
        return Err("xccov's report has no executable production lines. Enable code coverage for the scheme's test action.".to_owned());
    }
    Ok(LineCoverage { covered: u64::try_from(covered).unwrap_or(0), executable: u64::try_from(executable).unwrap_or(0) })
}

/// The covered and executable lines of every target that is not a test bundle; `None` when the
/// report does not have the shape of xccov's.
fn production(report: &Value) -> Option<Vec<(i64, i64)>> {
    let targets = match report {
        Value::Null => return Some(Vec::new()),
        Value::Object(fields) => fields.get("targets").unwrap_or(&Value::Null),
        _ => return None,
    };
    let items = match targets {
        Value::Null => return Some(Vec::new()),
        Value::Array(items) => items,
        _ => return None,
    };
    let mut found = Vec::new();
    for item in items.iter().filter(|item| !item.is_null()) {
        let target = item.as_object()?;
        let count = |name: &str| target.get(name).map_or(Some(0), |value| if value.is_null() { Some(0) } else { value.as_i64() });
        let product = match target.get("buildProductPath") {
            None | Some(Value::Null) => "",
            Some(Value::String(text)) => text,
            Some(_) => return None,
        };
        // A test bundle's product is AppTests.xctest/AppTests, or .../Contents/MacOS/AppTests on macOS.
        if !(product.ends_with(".xctest") || product.contains(".xctest/")) {
            found.push((count("coveredLines")?, count("executableLines")?));
        }
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_targets_are_summed_and_test_bundles_left_out() {
        let json = r#"{"targets":[{"buildProductPath":"/b/App.app/App","coveredLines":6,"executableLines":10},{"buildProductPath":"/b/AppTests.xctest/Contents/MacOS/AppTests","coveredLines":9,"executableLines":9},null,{"buildProductPath":"/b/Kit.framework/Kit","coveredLines":1,"executableLines":2}]}"#;
        assert_eq!(read(&format!("warning: noise\n{json}")), Ok(LineCoverage { covered: 7, executable: 12 }));
        assert_eq!(read(json), Ok(LineCoverage { covered: 7, executable: 12 }));
    }

    #[test]
    fn what_xccov_cannot_say_is_named() {
        assert!(read("no json here").unwrap_err().starts_with("xccov printed no JSON report. Run the xcodebuild-test check first"));
        assert_eq!(read("{\"targets\": 3}").unwrap_err(), "xccov's JSON report cannot be parsed.");
        assert_eq!(read("{\"targets\": [{\"coveredLines\": \"x\"}]}").unwrap_err(), "xccov's JSON report cannot be parsed.");
        assert_eq!(read("{} trailing").unwrap_err(), "xccov's JSON report cannot be parsed.");
        assert!(read("{}").unwrap_err().starts_with("xccov's report has no executable production lines."));
        let only_tests = r#"{"targets":[{"buildProductPath":"T.xctest","coveredLines":1,"executableLines":1}]}"#;
        assert!(read(only_tests).is_err());
    }
}
