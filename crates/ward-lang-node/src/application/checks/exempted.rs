//! The checks that are `forbidden-node` or `count` without the places one form of code excuses.
use crate::domain::checks::documented::{Documented, DocumentedCheck};
use crate::domain::checks::pattern_keys::OutsidePatternKeysCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody, forbidden_node, node_filter};
use ward_analysis_engine::domain::check::{CountCheck, ModifierTable};

/// `forbidden-node` without the property names that destructuring patterns read.
fn id_length(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let shapes = forbidden_node(body, ModifierTable::none())?;
    Ok(BuiltCheck::Unit(Box::new(OutsidePatternKeysCheck::new(shapes))))
}

/// `forbidden-node` without the findings at a documented form.
fn documented(form: Documented) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let shapes = forbidden_node(body, ModifierTable::none())?;
        Ok(BuiltCheck::Unit(Box::new(DocumentedCheck::new(shapes, form))))
    })
}

/// `count`, without the declarations of a loop head.
fn declaration_count(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let count = CountCheck::new(
        node_filter(body, ModifierTable::none())?,
        body.strings("counted")?,
        body.optional_strings("skip")?,
        body.integer("max")?,
        body.required("message")?,
    );
    Ok(BuiltCheck::Unit(Box::new(DocumentedCheck::new(count, Documented::LoopHead))))
}

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("node-id-length".to_owned(), CheckFactory::new(id_length)),
        ("node-runtime-module".to_owned(), documented(Documented::TypeOnlyModule)),
        ("node-untyped-return".to_owned(), documented(Documented::TypedReturn)),
        ("node-declaration-count".to_owned(), CheckFactory::new(declaration_count)),
        ("node-inherited-name".to_owned(), documented(Documented::Override)),
        ("node-empty-interface".to_owned(), documented(Documented::ExportedInterface)),
    ])
}
