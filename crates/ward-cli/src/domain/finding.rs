//! What a gate found: findings, their severities, the part of a gate they belong to, and how many
//! of them a report lists.

/// Severity of one finding, aligned with the SARIF result levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingSeverity {
    Error,
    Warning,
    Note,
}

impl FindingSeverity {
    /// The lowercase label of the JSON and text reports.
    pub fn label(self) -> &'static str {
        match self {
            FindingSeverity::Error => "error",
            FindingSeverity::Warning => "warning",
            FindingSeverity::Note => "note",
        }
    }
}

/// One step of the path that leads to a finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindingStep {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub message: String,
}

/// One violation reported by a gate. `file` is root-relative with `/` separators; the location
/// parts are `None` when the tool does not report them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub tool: String,
    pub rule_id: String,
    pub severity: FindingSeverity,
    pub message: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub help_uri: Option<String>,
    pub path: Vec<FindingStep>,
    pub confidence: Option<String>,
    pub assumptions: Vec<String>,
}

/// The findings a report shows for one gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visible<'a> {
    pub items: Vec<&'a Finding>,
    /// All findings of the gate.
    pub total: usize,
    /// Findings below the severity threshold.
    pub hidden: usize,
    /// Whether `items` was capped.
    pub truncated: bool,
}

/// Findings a report lists per gate when `max-findings` says nothing else.
pub const DEFAULT_LIMIT: usize = 50;

/// All findings of one gate. Renderers apply the threshold and the limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateFindings {
    items: Vec<Finding>,
    limit: usize,
}

impl Default for GateFindings {
    fn default() -> GateFindings {
        GateFindings::of(Vec::new())
    }
}

impl GateFindings {
    /// Keeps `items` in report order with the default limit.
    pub fn of(items: Vec<Finding>) -> GateFindings {
        GateFindings { items, limit: DEFAULT_LIMIT }
    }

    /// The same findings, listed at most `max` at a time; 0 lists all.
    pub fn with_limit(self, max: usize) -> GateFindings {
        GateFindings { limit: max, ..self }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Every finding, in report order.
    pub fn items(&self) -> &[Finding] {
        &self.items
    }

    /// The listing limit; 0 lists all.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// The findings at or above `threshold`, capped at the limit when it is set.
    pub fn visible(&self, threshold: SeverityThreshold) -> Visible<'_> {
        let matching: Vec<&Finding> = self.items.iter().filter(|finding| threshold.includes(finding.severity)).collect();
        let cap = if self.limit == 0 { matching.len() } else { self.limit.min(matching.len()) };
        Visible { total: self.items.len(), hidden: self.items.len() - matching.len(), truncated: matching.len() > cap, items: matching[..cap].to_vec() }
    }
}

/// One part of a gate that checks several things, such as a rule category of the `ward` gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateSection {
    pub name: String,
    pub errors: u32,
    pub warnings: u32,
}

/// The minimum finding severity of a rendered report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeverityThreshold {
    Error,
    Warning,
    Info,
}

impl SeverityThreshold {
    pub fn parse(value: &str) -> Result<SeverityThreshold, String> {
        match value.to_lowercase().as_str() {
            "error" => Ok(SeverityThreshold::Error),
            "warning" => Ok(SeverityThreshold::Warning),
            "info" => Ok(SeverityThreshold::Info),
            _ => Err("expected error, warning or info".to_owned()),
        }
    }

    /// Whether findings of `severity` are shown at this threshold.
    pub fn includes(self, severity: FindingSeverity) -> bool {
        match self {
            SeverityThreshold::Error => severity == FindingSeverity::Error,
            SeverityThreshold::Warning => severity != FindingSeverity::Note,
            SeverityThreshold::Info => true,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            SeverityThreshold::Error => "error",
            SeverityThreshold::Warning => "warning",
            SeverityThreshold::Info => "info",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(severity: FindingSeverity) -> Finding {
        Finding {
            tool: "ward".to_owned(),
            rule_id: "ward:x/y".to_owned(),
            severity,
            message: "m".to_owned(),
            file: Some("a.py".to_owned()),
            line: Some(1),
            column: None,
            help_uri: None,
            path: Vec::new(),
            confidence: None,
            assumptions: Vec::new(),
        }
    }

    fn findings(limit: usize) -> GateFindings {
        let items = vec![finding(FindingSeverity::Error), finding(FindingSeverity::Note), finding(FindingSeverity::Warning), finding(FindingSeverity::Error)];
        GateFindings::of(items).with_limit(limit)
    }

    #[test]
    fn severities_have_report_labels_and_the_threshold_includes_what_it_should() {
        assert_eq!([FindingSeverity::Error.label(), FindingSeverity::Warning.label(), FindingSeverity::Note.label()], ["error", "warning", "note"]);
        let all = [FindingSeverity::Error, FindingSeverity::Warning, FindingSeverity::Note];
        let shown = |threshold: SeverityThreshold| all.map(|severity| threshold.includes(severity));
        assert_eq!(shown(SeverityThreshold::Error), [true, false, false]);
        assert_eq!(shown(SeverityThreshold::Warning), [true, true, false]);
        assert_eq!(shown(SeverityThreshold::Info), [true, true, true]);
    }

    #[test]
    fn the_threshold_hides_findings_below_it_and_counts_them() {
        let all = findings(50);
        let visible = all.visible(SeverityThreshold::Warning);
        assert_eq!((visible.items.len(), visible.total, visible.hidden, visible.truncated), (3, 4, 1, false));
    }

    #[test]
    fn the_limit_caps_the_list_and_zero_lists_all() {
        let two = findings(2);
        let capped = two.visible(SeverityThreshold::Info);
        assert_eq!((capped.items.len(), capped.total, capped.hidden, capped.truncated), (2, 4, 0, true));
        let unlimited = findings(0);
        let all = unlimited.visible(SeverityThreshold::Info);
        assert_eq!((all.items.len(), all.truncated), (4, false));
        assert!(!findings(1).is_empty() && GateFindings::default().is_empty());
    }
}
