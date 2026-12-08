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

/// Finds an `application` that lets the system back up all its data: `android:allowBackup="true"`
/// in any manifest, or no `allowBackup` with neither `fullBackupContent` nor `dataExtractionRules`
/// to say what is saved. The missing attribute is only read in the manifest that decides it: the
/// main source set (not `src/prod` or `src/debug`, which overlay it) of a manifest that declares a
/// launcher activity, because a library manifest has none. shortcut: an application whose launcher
/// comes from another manifest is not told apart from a library; upgrade by reading the module's
/// build file once the check sees more than one file.
pub struct AllowBackupCheck;

const BACKUP_MESSAGE: &str = "The application data can be backed up: set android:allowBackup=\"false\" or limit it with android:dataExtractionRules.";

impl AllowBackupCheck {
    fn finding(manifest_app: &SyntaxNode, decides: bool) -> Option<&SyntaxNode> {
        if let Some(allow) = attribute(manifest_app, ANDROID, "allowBackup") {
            return (value(allow) == "true").then_some(allow);
        }
        if !decides {
            return None;
        }
        let limited = attribute(manifest_app, ANDROID, "fullBackupContent").is_some() || attribute(manifest_app, ANDROID, "dataExtractionRules").is_some();
        (!limited).then_some(manifest_app)
    }
}

impl RuleCheck for AllowBackupCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let decides = in_main_source_set(unit.path()) && declares_launcher(root);
        elements(root)
            .into_iter()
            .filter(|element| name(element) == APPLICATION)
            .filter_map(|element| Self::finding(element, decides))
            .map(|found| RuleMatch::at(found.span, BACKUP_MESSAGE))
            .collect()
    }
}

/// Whether the manifest is not an overlay: its path has no `src/<source set>/` other than `main`.
fn in_main_source_set(path: &str) -> bool {
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    parts.windows(2).find(|pair| pair[0] == "src").is_none_or(|pair| pair[1] == "main")
}

/// Whether an intent filter of the manifest has the launcher category.
fn declares_launcher(root: &SyntaxNode) -> bool {
    elements(root).into_iter().filter(|element| name(element) == "category").any(|category| {
        attribute(category, ANDROID, "name").is_some_and(|found| value(found) == "android.intent.category.LAUNCHER")
    })
}
