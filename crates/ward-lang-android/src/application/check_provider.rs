//! The checks of the Android rules, named `android-` followed by what they look for.
use crate::domain::rule::{
    AllowBackupCheck, ApplicationFlagCheck, ContentDescriptionCheck, ExportedComponentCheck, HardcodedTextCheck,
    NetworkConfigCleartextCheck, UnusedResourcesCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, CheckProvider, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;

/// Contributes the Android checks to the check registry.
pub struct AndroidCheckProvider;

fn unit(build: fn(&RuleBody) -> Box<dyn RuleCheck>) -> CheckFactory {
    CheckFactory::new(move |body| Ok(BuiltCheck::Unit(build(body))))
}

impl CheckProvider for AndroidCheckProvider {
    fn name(&self) -> &str {
        "android"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        BTreeMap::from([
            (
                "android-exported-component".to_owned(),
                CheckFactory::new(|body| {
                    Ok(BuiltCheck::Unit(Box::new(ExportedComponentCheck::new(body.required("component")?))))
                }),
            ),
            (
                "android-application-flag".to_owned(),
                CheckFactory::new(|body| {
                    Ok(BuiltCheck::Unit(Box::new(ApplicationFlagCheck::new(body.required("attribute")?, body.required("message")?))))
                }),
            ),
            ("android-cleartext-traffic".to_owned(), unit(|_| Box::new(NetworkConfigCleartextCheck))),
            ("android-allow-backup".to_owned(), unit(|_| Box::new(AllowBackupCheck))),
            ("android-hardcoded-text".to_owned(), unit(|_| Box::new(HardcodedTextCheck))),
            ("android-content-description".to_owned(), unit(|_| Box::new(ContentDescriptionCheck))),
            (
                "android-unused-resources".to_owned(),
                CheckFactory::new(|_| Ok(BuiltCheck::Project(Box::new(UnusedResourcesCheck)))),
            ),
        ])
    }
}

/// The providers of this crate, for the registry of an engine.
#[must_use]
pub fn android_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![Box::new(AndroidCheckProvider)]
}
