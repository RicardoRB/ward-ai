//! The NullAway-style nullness checks, one per rule name of the nullness module.
use super::typed::built;
use crate::domain::checks::nullness::annotation_rules::{finder, names, need, plain};
use crate::domain::checks::finder_checks::TypedHitCheck;
use crate::domain::checks::nullness::override_nullness::{self, Mode};
use crate::domain::checks::finder_checks::{Hit, TypedCheck};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

/// A finder that reads the syntax of a file alone.
type PlainFind = fn(&SyntaxNode) -> Vec<Hit>;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_checks();
    all.extend(typed_checks());
    all.insert(
        "override-nullness".to_owned(),
        CheckFactory::new(override_nullness),
    );
    all
}

fn override_nullness(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = body.required("mode")?;
    let mode = Mode::named(&mode)
        .ok_or_else(|| BodyError::Invalid(format!("'mode': unknown mode {mode}")))?;
    let find = override_nullness::finder(mode, body.strings("nullable")?, body.strings("nonnull")?);
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        override_nullness::need(),
        find,
    ))))
}

fn plain_checks() -> BTreeMap<String, CheckFactory> {
    let plain: [(&str, PlainFind); 4] = [
        ("nullable-on-containing-class", plain::nullable_on_containing_class),
        ("nullable-parameter-dereferenced", plain::nullable_parameter_dereferenced),
        ("null-return-dereference", plain::null_return_dereference),
        ("nonnull-field-init", plain::nonnull_field_init),
    ];
    plain
        .into_iter()
        .map(|(name, find)| {
            (
                name.to_owned(),
                CheckFactory::new(move |body: &RuleBody| {
                    built(body, Box::new(move |root, _unit| find(root)))
                }),
            )
        })
        .collect()
}

fn typed_checks() -> BTreeMap<String, CheckFactory> {
    names()
        .into_iter()
        .map(|name| {
            (
                name.to_owned(),
                CheckFactory::new(move |body: &RuleBody| build(name, body)),
            )
        })
        .collect()
}

fn build(name: &str, body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = finder(name)
        .ok_or_else(|| BodyError::Invalid(format!("unknown nullness rule {name}")))?;
    Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
        body.required("message")?,
        need(name),
        find,
    ))))
}
