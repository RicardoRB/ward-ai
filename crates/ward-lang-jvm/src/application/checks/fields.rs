//! The factories of the fields checks.
use super::factories::{Plain, built, compiled, find_check, plain_table};
use crate::domain::checks::fields::{
    constructor_static_writes, ejb_statics, explicit_initialization, exposed_state, field_checks,
    field_design, hidden_field, internal_arrays, loggers, redundant_this, require_this, sealed_field_use,
    static_assignment, static_writes, stored_arrays,
};
use crate::domain::checks::fields::exposed_state::{Criteria, Exposure};
use crate::domain::checks::fields::unwritten_public_field::UnwrittenPublicField;
use crate::domain::checks::finder_checks::FindCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

const PLAIN: [Plain; 9] = [
    ("static-assignment-in-constructor", constructor_static_writes::static_assignment_in_constructor),
    ("immutable-field", field_design::immutable_field),
    ("singular-field", field_design::singular_field),
    ("uninitialized-field", field_design::uninitialized_field),
    ("static-ejb-field", ejb_statics::static_ejb_field),
    ("array-is-stored-directly", stored_arrays::array_is_stored_directly),
    ("assignment-to-non-final-static", static_assignment::assignment_to_non_final_static),
    ("more-than-one-logger", loggers::more_than_one_logger),
    ("method-returns-internal-array", internal_arrays::method_returns_internal_array),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("redundant-this".to_owned(), CheckFactory::new(redundant_this)),
        ("require-this".to_owned(), CheckFactory::new(|body| find_check(body, require_this::require_this()))),
        ("exposed-state".to_owned(), CheckFactory::new(exposed_state)),
        ("unwritten-public-field".to_owned(), CheckFactory::new(unwritten_public_field)),
        (
            "field-access".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let name = body.required("mode")?;
                let mode = field_checks::Mode::named(&name)
                    .ok_or_else(|| BodyError::Invalid(format!("unknown field-access mode '{name}'")))?;
                built(body, field_checks::field_access(mode))
            }),
        ),
        (
            "synchronized-on-updated-field".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    field_checks::synchronized_on_updated_field(
                        body.boolean_or("guarding-only", false)?,
                    ),
                )
            }),
        ),
        (
            "super-constructor-read".to_owned(),
            CheckFactory::new(|body: &RuleBody| built(body, field_checks::super_constructor_read())),
        ),
        (
            "hidden-field".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let options = hidden_field::HiddenOptions {
                    ignore_constructor_parameter: body
                        .boolean_or("ignore-constructor-parameter", false)?,
                    ignore_setter: body.boolean_or("ignore-setter", false)?,
                };
                built(body, hidden_field::hidden_field(options))
            }),
        ),
        (
            "sealed-field-use".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let name = body.required("mode")?;
                let usage = sealed_field_use::Use::named(&name).ok_or_else(|| {
                    BodyError::Invalid(format!("unknown sealed-field-use mode '{name}'"))
                })?;
                built(body, sealed_field_use::sealed_field_use(usage))
            }),
        ),
        (
            "static-write-from-instance".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    static_writes::static_write_from_instance(body.required("mode")? == "locked"),
                )
            }),
        ),
        (
            "explicit-initialization".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    explicit_initialization::explicit_initialization(body.boolean_or("only-object-references", false)?),
                )
            }),
        ),
    ])
}

fn redundant_this(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let options = redundant_this::RedundantThisOptions {
        check_methods: body.boolean_or("check-methods", false)?,
        allow_adjacent_to_required_this: body.boolean_or("allow-adjacent-to-required-this", true)?,
    };
    let check = FindCheck::new(body.required("message")?, redundant_this::redundant_this(options));
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn exposed_state(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let criteria = Criteria {
        exposure: if body.boolean_or("store", false)? {
            Exposure::Stored
        } else {
            Exposure::Returned
        },
        static_fields: body.boolean_or("static", false)?,
        buffers: body.boolean_or("buffers", false)?,
        types: required_pattern(body, "types")?.into(),
        public_static_method: body.boolean_or("public-static-method", false)?,
    };
    built(body, exposed_state::exposed_state(criteria))
}

fn required_pattern(body: &RuleBody, key: &str) -> Result<JavaRegex, BodyError> {
    compiled(key, &body.required(key)?)
}

fn unwritten_public_field(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Project(Box::new(UnwrittenPublicField::new(
        body.required("message")?,
    ))))
}
