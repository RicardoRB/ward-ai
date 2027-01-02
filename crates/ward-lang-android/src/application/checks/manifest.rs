//! The checks on the manifest and the network configuration.
use super::unit;
use crate::domain::rule::{AllowBackupCheck, ApplicationFlagCheck, ExportedComponentCheck, NetworkConfigCleartextCheck};
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory};

pub(crate) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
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
    ]
}
