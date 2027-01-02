//! The factories of the Java checks on newer language features (#1233).
use crate::domain::checks::libraries::modern_java::{self, NullMarkedCheck, NullMarkedSite, UnnamedVariableCheck};
use crate::domain::checks::finder_checks::FindCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

fn null_marked(site: NullMarkedSite, body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Project(Box::new(NullMarkedCheck::new(site, body.required("message")?))))
}

fn unnamed_variable(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(UnnamedVariableCheck::new(body.required("message")?))))
}

fn traditional_javadoc(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(body.required("message")?, modern_java::traditional_javadoc()))))
}

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("null-marked-class".to_owned(), CheckFactory::new(|body| null_marked(NullMarkedSite::Class, body))),
        ("null-marked-package-info".to_owned(), CheckFactory::new(|body| null_marked(NullMarkedSite::PackageInfo, body))),
        ("traditional-javadoc".to_owned(), CheckFactory::new(traditional_javadoc)),
        ("unnamed-variable".to_owned(), CheckFactory::new(unnamed_variable)),
    ])
}
