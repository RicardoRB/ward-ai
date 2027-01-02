//! The factories of the libraries checks.
use super::factories::{hit_finder, typed_finder};
use crate::domain::checks::finder_checks::FindCheck;
use crate::domain::checks::libraries::{generated_types as generated, modern_java, proto_checks as proto};
use crate::domain::checks::libraries::modern_java::{NullMarkedCheck, NullMarkedSite, UnnamedVariableCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("proto-null-comparison".to_owned(), hit_finder(proto::need, proto::proto_null_comparison)),
        (
            "proto-truth-mixed-descriptors".to_owned(),
            typed_finder(proto::need, proto::proto_truth_mixed_descriptors),
        ),
        ("wrong-oneof".to_owned(), hit_finder(proto::need, proto::wrong_oneof)),
        ("null-marked-class".to_owned(), CheckFactory::new(|body| null_marked(NullMarkedSite::Class, body))),
        (
            "null-marked-package-info".to_owned(),
            CheckFactory::new(|body| null_marked(NullMarkedSite::PackageInfo, body)),
        ),
        ("traditional-javadoc".to_owned(), CheckFactory::new(traditional_javadoc)),
        ("unnamed-variable".to_owned(), CheckFactory::new(unnamed_variable)),
        ("ignored-pure-getter".to_owned(), typed_finder(generated::need, generated::ignored_pure_getter)),
        ("lite-proto-to-string".to_owned(), typed_finder(generated::need, generated::lite_proto_to_string)),
        ("lite-enum-value-of".to_owned(), typed_finder(generated::need, generated::lite_enum_value_of)),
    ])
}

fn null_marked(site: NullMarkedSite, body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Project(Box::new(NullMarkedCheck::new(site, body.required("message")?))))
}

fn traditional_javadoc(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(body.required("message")?, modern_java::traditional_javadoc()))))
}

fn unnamed_variable(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(UnnamedVariableCheck::new(body.required("message")?))))
}
