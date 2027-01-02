//! The checks on unused resources.
use crate::domain::rule::{UnusedResourcesCheck};
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory};

pub(crate) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "android-unused-resources".to_owned(),
            CheckFactory::new(|_| Ok(BuiltCheck::Project(Box::new(UnusedResourcesCheck)))),
        ),
    ]
}
