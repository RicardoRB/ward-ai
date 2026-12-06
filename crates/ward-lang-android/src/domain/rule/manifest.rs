//! The checks that read the manifest and the network security configuration.
use super::nodes::{ANDROID, android_true, attribute, elements, has_child, name, value};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const APPLICATION: &str = "application";
const PROVIDER: &str = "provider";
const EXPORTED: &str = "exported";

/// Finds a manifest component of one kind (`service`, `receiver` or `provider`) that other
/// applications can reach and that asks for no permission. A component is exported with
/// `android:exported="true"`, or, for a service or receiver, with an intent filter and no
/// `exported` attribute. A permission is `android:permission`; a provider also accepts a read or
/// a write permission, as Android Lint does, or a `path-permission` child.
pub struct ExportedComponentCheck {
    component: String,
}

impl ExportedComponentCheck {
    pub fn new(component: String) -> Self {
        Self { component }
    }

    fn exported(&self, element: &SyntaxNode) -> bool {
        match attribute(element, ANDROID, EXPORTED) {
            Some(declared) => value(declared) == "true",
            None => self.component != PROVIDER && has_child(element, "intent-filter"),
        }
    }

    fn protected(&self, element: &SyntaxNode) -> bool {
        has(element, "permission")
            || self.component == PROVIDER
            && (has(element, "readPermission") || has(element, "writePermission") || has_child(element, "path-permission"))
    }
}

fn has(element: &SyntaxNode, local: &str) -> bool {
    attribute(element, ANDROID, local).is_some_and(|found| !value(found).trim().is_empty())
}

impl RuleCheck for ExportedComponentCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        elements(root)
            .into_iter()
            .filter(|element| name(element) == self.component)
            .filter(|element| self.exported(element))
            .filter(|element| !self.protected(element))
            .map(|element| {
                let at = attribute(element, ANDROID, EXPORTED).unwrap_or(element);
                RuleMatch::at(
                    at.span,
                    format!("Exported {} requires no permission: add android:permission or set android:exported=\"false\".", self.component),
                )
            })
            .collect()
    }
}

/// Finds an `application` element that sets one Android attribute to `true`, such as
/// `android:debuggable`. The finding points at the attribute.
pub struct ApplicationFlagCheck {
    attribute: String,
    message: String,
}

impl ApplicationFlagCheck {
    pub fn new(attribute: String, message: String) -> Self {
        Self { attribute, message }
    }
}

impl RuleCheck for ApplicationFlagCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        elements(root)
            .into_iter()
            .filter(|element| name(element) == APPLICATION && android_true(element, &self.attribute))
            .filter_map(|element| attribute(element, ANDROID, &self.attribute))
            .map(|found| RuleMatch::at(found.span, self.message.clone()))
            .collect()
    }
}

/// Finds cleartext traffic that the application allows: `android:usesCleartextTraffic="true"` on
/// the manifest's `application`, and `cleartextTrafficPermitted="true"` on a `base-config` or
/// `domain-config` of a network security configuration.
pub struct NetworkConfigCleartextCheck;

impl NetworkConfigCleartextCheck {
    fn flag(element: &SyntaxNode) -> Option<&SyntaxNode> {
        let kind = name(element);
        if kind == APPLICATION && android_true(element, "usesCleartextTraffic") {
            return attribute(element, ANDROID, "usesCleartextTraffic");
        }
        if kind == "base-config" || kind == "domain-config" {
            return attribute(element, "", "cleartextTrafficPermitted").filter(|found| value(found) == "true");
        }
        None
    }
}

impl RuleCheck for NetworkConfigCleartextCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        elements(root)
            .into_iter()
            .filter_map(Self::flag)
            .map(|found| RuleMatch::at(found.span, "Cleartext traffic is allowed: use HTTPS and set the flag to false."))
            .collect()
    }
}

/// Finds an `application` that lets the system back up all its data: `android:allowBackup="true"`,
/// or no `allowBackup` with neither `fullBackupContent` nor `dataExtractionRules` to say what is
/// saved.
pub struct AllowBackupCheck;

const BACKUP_MESSAGE: &str = "The application data can be backed up: set android:allowBackup=\"false\" or limit it with android:dataExtractionRules.";

impl AllowBackupCheck {
    fn finding(manifest_app: &SyntaxNode) -> Option<&SyntaxNode> {
        if let Some(allow) = attribute(manifest_app, ANDROID, "allowBackup") {
            return (value(allow) == "true").then_some(allow);
        }
        let limited = attribute(manifest_app, ANDROID, "fullBackupContent").is_some() || attribute(manifest_app, ANDROID, "dataExtractionRules").is_some();
        (!limited).then_some(manifest_app)
    }
}

impl RuleCheck for AllowBackupCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        elements(root)
            .into_iter()
            .filter(|element| name(element) == APPLICATION)
            .filter_map(Self::finding)
            .map(|found| RuleMatch::at(found.span, BACKUP_MESSAGE))
            .collect()
    }
}
