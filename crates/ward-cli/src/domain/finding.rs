//! What a gate found: findings, their severities, the part of a gate they belong to, and how many
//! of them a report lists.

pub use ward_analysis_api::domain::ir::Certainty;
use ward_analysis_engine::domain::check::Sources;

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
    /// How sure a taint flow is: `proven` or `possible`.
    pub flow_confidence: Option<String>,
    pub assumptions: Vec<String>,
    /// How sure Ward is of the finding; a `Low` one never fails a gate.
    pub certainty: Certainty,
    /// The finding lies in test code that the source declares (a `#[cfg(test)]` module, a test
    /// function), whatever its path.
    pub test_code: bool,
}

/// Whether a finding is in production code or in test code (#973).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingScope {
    Production,
    Test,
}

impl FindingScope {
    /// The lowercase label of the JSON and text reports.
    pub fn label(self) -> &'static str {
        match self {
            FindingScope::Production => "production",
            FindingScope::Test => "test",
        }
    }
}

impl Finding {
    /// `Test` when the analysis marked the finding as test code, or the file is a test source by
    /// the recognition of the `sources = "test"` rule parameter; a finding without a file that
    /// the analysis did not mark is production.
    pub fn scope(&self) -> FindingScope {
        match &self.file {
            _ if self.test_code => FindingScope::Test,
            Some(file) if Sources::Test.admits(file) => FindingScope::Test,
            _ => FindingScope::Production,
        }
    }
}

/// A finding the project itself suppressed (#974), with where the suppression came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuppressedFinding {
    pub finding: Finding,
    /// The suppression: a comment such as `eslint-disable-next-line`, or `osv-scanner.toml`.
    pub by: String,
    /// The reason the suppression gives, when it gives one.
    pub reason: Option<String>,
}

/// The findings a report shows for one gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visible<'a> {
    pub items: Vec<&'a Finding>,
    /// Every finding of low certainty, apart from `items`, the severity threshold and the limit.
    pub low: Vec<&'a Finding>,
    /// All findings of high certainty of the gate.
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

    /// The same findings, only those of the rules in `ids`; all of them when `ids` is empty.
    pub fn only_rules(self, ids: &[String]) -> GateFindings {
        if ids.is_empty() {
            return self;
        }
        GateFindings { items: self.items.into_iter().filter(|finding| ids.contains(&finding.rule_id)).collect(), ..self }
    }

    /// The listing limit; 0 lists all.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// The findings of high certainty, in report order. Only these count toward a failure and
    /// reach an agent.
    pub fn confident(&self) -> impl Iterator<Item = &Finding> {
        self.items.iter().filter(|finding| finding.certainty == Certainty::High)
    }

    /// The findings of low certainty, in report order.
    pub fn low(&self) -> impl Iterator<Item = &Finding> {
        self.items.iter().filter(|finding| finding.certainty == Certainty::Low)
    }

    /// The findings of high certainty at or above `threshold`, capped at the limit when it is
    /// set, and apart from them every finding of low certainty.
    pub fn visible(&self, threshold: SeverityThreshold) -> Visible<'_> {
        let confident: Vec<&Finding> = self.confident().collect();
        let matching: Vec<&Finding> = confident.iter().copied().filter(|finding| threshold.includes(finding.severity)).collect();
        let cap = if self.limit == 0 { matching.len() } else { self.limit.min(matching.len()) };
        Visible { total: confident.len(), hidden: confident.len() - matching.len(), truncated: matching.len() > cap, items: matching[..cap].to_vec(), low: self.low().collect() }
    }
}

/// How many findings of high certainty one rule reported in a gate (#1254).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleCount {
    pub rule: String,
    pub category: String,
    pub count: usize,
}

/// The rules of `findings` with their counts of high certainty, most findings first and by id on a
/// tie; `category_of` names the category of a rule id.
pub fn rule_counts<'a>(findings: impl Iterator<Item = &'a str>, category_of: impl Fn(&str) -> String) -> Vec<RuleCount> {
    let mut counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    findings.for_each(|rule| *counts.entry(rule).or_default() += 1);
    let mut rules: Vec<RuleCount> = counts.into_iter().map(|(rule, count)| RuleCount { rule: rule.to_owned(), category: category_of(rule), count }).collect();
    rules.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.rule.cmp(&b.rule)));
    rules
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
            flow_confidence: None, certainty: Certainty::High, test_code: false,
            assumptions: Vec::new(),
        }
    }

    #[test]
    fn a_finding_in_a_test_file_has_the_test_scope() {
        let at = |file: Option<&str>| Finding { file: file.map(str::to_owned), ..finding(FindingSeverity::Error) };
        assert_eq!(at(Some("src/main/java/A.java")).scope(), FindingScope::Production);
        for test in ["src/test/java/ATest.java", "tests/a.test.js", "pkg/test_a.py", "a.spec.ts"] {
            assert_eq!(at(Some(test)).scope(), FindingScope::Test, "{test}");
        }
        assert_eq!(at(None).scope(), FindingScope::Production);
        assert_eq!([FindingScope::Production.label(), FindingScope::Test.label()], ["production", "test"]);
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
    fn low_confidence_findings_are_kept_apart_from_the_threshold_the_limit_and_the_totals() {
        let low = Finding { certainty: Certainty::Low, ..finding(FindingSeverity::Error) };
        let all = GateFindings::of(vec![finding(FindingSeverity::Error), low.clone(), low.clone()]).with_limit(1);
        let visible = all.visible(SeverityThreshold::Error);
        assert_eq!((visible.items.len(), visible.total, visible.hidden, visible.truncated, visible.low.len()), (1, 1, 0, false, 2));
        assert_eq!((all.confident().count(), all.low().count()), (1, 2));
    }

    #[test]
    fn a_finding_marked_as_test_code_is_test_scope_on_any_path_and_an_unmarked_one_follows_its_path() {
        let at = |file: Option<&str>, test_code: bool| Finding { file: file.map(str::to_owned), test_code, ..finding(FindingSeverity::Error) };
        assert_eq!(at(Some("src/lib.rs"), true).scope(), FindingScope::Test);
        assert_eq!(at(None, true).scope(), FindingScope::Test);
        assert_eq!(at(Some("src/lib.rs"), false).scope(), FindingScope::Production);
        assert_eq!(at(Some("tests/it.rs"), false).scope(), FindingScope::Test);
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
