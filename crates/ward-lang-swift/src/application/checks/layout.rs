//! The checks on where braces, attributes and parameters stand.
use super::factories::finder;
use crate::domain::checks::layout::DeploymentTarget;
use crate::domain::checks::attribute_lines;
use crate::domain::checks::braces;
use crate::domain::checks::layout;
use crate::domain::checks::shorthand;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("swift-sorted-enum-cases".to_owned(), finder(layout::sorted_enum_cases)),
        ("swift-right-curly".to_owned(), finder(layout::right_curly)),
        ("swift-closure-parameter-position".to_owned(), finder(layout::closure_parameter_position)),
        ("swift-parameter-alignment".to_owned(), finder(layout::parameter_alignment)),
        ("swift-annotation-on-same-line".to_owned(), finder(attribute_lines::annotation_on_same_line)),
        ("swift-attributes".to_owned(), finder(attribute_lines::attributes)),
        ("swift-contrasted-opening-brace".to_owned(), finder(braces::contrasted_opening_brace)),
        ("swift-shorthand-argument".to_owned(), finder(shorthand::shorthand_argument)),
        ("swift-deployment-target".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            let mut targets = BTreeMap::new();
            for platform in ["iOS", "macOS", "tvOS", "watchOS"] {
                let key = format!("{}-deployment-target", platform.to_lowercase());
                if let Some(value) = body.string(&key)? {
                    targets.insert(platform.to_owned(), value);
                }
            }
            Ok(BuiltCheck::Unit(Box::new(DeploymentTarget {
                message,
                targets,
            })))
        })),
    ]
}
