//! The `license` gate: every package of the inventory must pass the allow or deny policy.

use super::{LicenseService, PackageLicense};
use crate::domain::gate::{Finding, GateOutcome, Severity};
use crate::domain::license::{LicensePolicy, LicenseSettings, Mode, Outcome};
use crate::domain::project::Project;

pub const DENIED: &str = "ward:license/denied";
pub const NOT_ALLOWED: &str = "ward:license/not-allowed";
pub const UNKNOWN: &str = "ward:license/unknown";
const TOOL: &str = "ward";

pub struct LicenseGate {
    name: String,
    service: LicenseService,
    settings: LicenseSettings,
    policy: LicensePolicy,
}

impl LicenseGate {
    pub fn new(name: &str, service: LicenseService, settings: LicenseSettings) -> LicenseGate {
        LicenseGate { name: name.to_owned(), service, policy: LicensePolicy::new(settings.clone()), settings }
    }

    pub fn execute(&self, project: &Project) -> GateOutcome {
        log::debug!("event=license-policy mode={}", if self.settings.mode == Mode::Allow { "ALLOW" } else { "DENY" });
        let licenses = match self.service.licenses(project, &self.settings.scopes) {
            Ok(licenses) => licenses,
            Err(error) => return GateOutcome::execution_error(&self.name, &error.to_string()),
        };
        let findings = licenses.iter().filter_map(|license| self.finding(license)).collect();
        GateOutcome::of_findings(&self.name, &format!("{} package(s)", licenses.len()), findings)
    }

    fn finding(&self, license: &PackageLicense) -> Option<Finding> {
        let Some(expression) = &license.expression else {
            let severity = if self.settings.unknown_fails { Severity::Error } else { Severity::Warning };
            return Some(self.located(license, UNKNOWN, severity, &format!("has an unknown license: {}", license.unknown_reason())));
        };
        let verdict = self.policy.check(expression);
        if verdict.ok() {
            return None;
        }
        let denied = verdict.outcome == Outcome::Denied;
        let declared = license.declared();
        let message = format!(
            "is licensed {}{}{} [{}]",
            expression.render(),
            if declared.is_empty() { String::new() } else { format!(" (declared: {declared})") },
            if denied { ", which the policy denies" } else { ", which the policy does not allow" },
            verdict.entry
        );
        Some(self.located(license, if denied { DENIED } else { NOT_ALLOWED }, Severity::Error, &message))
    }

    fn located(&self, license: &PackageLicense, rule: &str, severity: Severity, message: &str) -> Finding {
        let dependency = &license.dependency;
        let file = if dependency.declared_in.is_empty() { &dependency.source } else { &dependency.declared_in };
        let subject = format!("{} {}:{}", dependency.id.ecosystem.purl_type(), dependency.id.name, dependency.id.version);
        Finding {
            gate: self.name.clone(),
            tool: TOOL.to_owned(),
            rule: rule.to_owned(),
            severity,
            message: format!("{subject} {message}"),
            file: Some(file.clone()),
            line: None,
            column: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dependency::{DependencyScope, Ecosystem, InventoryError};
    use crate::domain::gate::Status;
    use crate::domain::license::DeclaredLicense;
    use crate::domain::test_support::{dependency, licenses, project, FakeCatalog, FakeLicenses, FakeSource};

    fn gate(settings: LicenseSettings, readers: &[(&str, &str)], names: &[&str]) -> LicenseGate {
        let all = names.iter().map(|name| dependency(Ecosystem::Maven, name, "1.0", DependencyScope::Runtime, true)).collect();
        let service = LicenseService::new(Box::new(FakeSource::of(all)), licenses(FakeLicenses::with(readers)), Box::new(FakeCatalog));
        LicenseGate::new("license", service, settings)
    }

    #[test]
    fn a_denied_license_fails_with_the_policy_entry_and_the_declaring_file() {
        let outcome = gate(LicenseSettings::defaults(), &[("g:ok", "MIT"), ("g:bad", "GPL-3.0-only")], &["g:ok", "g:bad"]).execute(&project());
        assert_eq!((outcome.status, outcome.errors, outcome.warnings), (Status::Failed, 1, 0));
        assert_eq!(outcome.summary, "2 package(s), 1 finding(s)");
        let finding = &outcome.findings[0];
        assert_eq!((finding.rule.as_str(), finding.file.as_deref(), finding.tool.as_str()), (DENIED, Some("app/pom.xml"), "ward"));
        assert_eq!(finding.message, "maven g:bad:1.0 is licensed GPL-3.0-only (declared: GPL-3.0-only), which the policy denies [deny GPL-*]");
    }

    #[test]
    fn allow_mode_rejects_what_is_not_listed_and_unknown_can_warn() {
        let settings = LicenseSettings { mode: Mode::Allow, patterns: vec!["MIT".to_owned(), "Apache-2.0".to_owned()], unknown_fails: false, ..LicenseSettings::defaults() };
        let outcome = gate(settings, &[("g:gpl", "GPL-2.0"), ("g:odd", "Strange")], &["g:gpl", "g:odd", "g:none"]).execute(&project());
        assert_eq!((outcome.status, outcome.errors, outcome.warnings), (Status::Failed, 1, 2));
        let rules: Vec<&str> = outcome.findings.iter().map(|f| f.rule.as_str()).collect();
        assert_eq!(rules, vec![NOT_ALLOWED, UNKNOWN, UNKNOWN]);
        assert!(outcome.findings[0].message.ends_with("which the policy does not allow [allow [MIT, Apache-2.0]]"));
        assert!(outcome.findings[1].message.ends_with("has an unknown license: nothing installed"));
    }

    #[test]
    fn an_unknown_license_fails_by_default_and_a_clean_inventory_passes() {
        let outcome = gate(LicenseSettings::defaults(), &[], &["g:none"]).execute(&project());
        assert_eq!((outcome.status, outcome.errors), (Status::Failed, 1));
        let clean = gate(LicenseSettings::defaults(), &[("g:a", "Apache-2.0")], &["g:a"]).execute(&project());
        assert_eq!((clean.status, clean.summary.as_str()), (Status::Passed, "1 package(s), 0 finding(s)"));
        let _ = DeclaredLicense::of("x");
    }

    #[test]
    fn an_unusable_inventory_is_an_execution_error() {
        let service = LicenseService::new(Box::new(FakeSource(Err(InventoryError::new("/p", "mvn", "boom", "fix")))), Default::default(), Box::new(FakeCatalog));
        let outcome = LicenseGate::new("license", service, LicenseSettings::defaults()).execute(&project());
        assert_eq!(outcome.status, Status::ExecutionError);
        assert!(outcome.summary.starts_with("Cannot read the dependencies of /p"));
    }
}
