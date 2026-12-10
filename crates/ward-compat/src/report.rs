//! The `ward check --format json` report: each check's name and status.

use serde_json::Value;

/// The checks of one run, in report order, with the raw text for failure messages.
#[derive(Debug, Clone)]
pub struct Report {
    pub raw: String,
    pub gates: Vec<(String, String)>,
}

impl Report {
    /// Reads the report document `stdout`.
    ///
    /// # Errors
    /// When `stdout` is not a JSON object with a `checks` array.
    pub fn parse(stdout: &str) -> Result<Report, String> {
        let document: Value = serde_json::from_str(stdout).map_err(|e| format!("not JSON ({e}):\n{stdout}"))?;
        let checks = document.get("checks").and_then(Value::as_array).ok_or("no `checks` array")?;
        let mut gates = Vec::new();
        for check in checks {
            let name = check.get("name").and_then(Value::as_str).ok_or("a check without a name")?;
            let status = check.get("status").and_then(Value::as_str).ok_or("a check without a status")?;
            gates.push((name.to_owned(), status.to_owned()));
        }
        Ok(Report { raw: stdout.to_owned(), gates })
    }

    /// The status of gate `name`, if it ran.
    pub fn status(&self, name: &str) -> Option<&str> {
        self.gates.iter().find(|(gate, _)| gate == name).map(|(_, status)| status.as_str())
    }

    /// The names of the gates that ran.
    pub fn names(&self) -> Vec<&str> {
        self.gates.iter().map(|(name, _)| name.as_str()).collect()
    }

    /// The gates whose status is not `PASSED`.
    pub fn not_passed(&self) -> Vec<&str> {
        self.gates.iter().filter(|(_, status)| status != "PASSED").map(|(name, _)| name.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = r#"{"checks":[{"name":"format","type":"format","status":"PASSED","findings":[]},{"name":"coverage","status":"FAILED","findings":[{"message":"Line coverage 10% is below"}]}]}"#;

    #[test]
    fn gates_keep_the_report_order_and_their_status() {
        let report = Report::parse(REPORT).expect("a report");
        assert_eq!(report.names(), ["format", "coverage"]);
        assert_eq!(report.status("coverage"), Some("FAILED"));
        assert_eq!(report.status("mutation"), None);
        assert_eq!(report.not_passed(), ["coverage"]);
    }

    #[test]
    fn text_that_is_not_a_report_is_rejected_with_the_text() {
        assert!(Report::parse("Exception in thread").unwrap_err().contains("Exception in thread"));
        assert!(Report::parse("{}").is_err());
    }
}
