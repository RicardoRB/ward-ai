//! The factories of the inheritance checks.
use super::factories::{Plain, built, plain_table, typed_finder};
use crate::domain::checks::calls::dropped_result_set;
use crate::domain::checks::finder_checks::{TypedCheck, TypedHitCheck};
use crate::domain::checks::inheritance::{
    clone_return, constructor_calls, constructor_super, functional_interface, inherited, inherited_signature,
    method_override, overload_clash, override_checks, return_contracts, super_calls, symbol_members as
        members, useless_override,
};
use crate::domain::checks::inheritance::constructor_calls::Scanned;
use crate::domain::checks::inheritance::inherited_signature::Mode as SignatureMode;
use crate::domain::checks::inheritance::method_override::Criteria;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 11] = [
    ("self-always-returns-this", return_contracts::self_always_returns_this),
    ("cache-loader-null", return_contracts::cache_loader_null),
    ("inconsistent-hash-code", members::inconsistent_hash_code),
    ("inconsistent-overloads", members::inconsistent_overloads),
    ("unsynchronized-overrides-synchronized", members::unsynchronized_overrides_synchronized),
    ("overriding-method-inconsistent-argument-names", members::overriding_method_inconsistent_argument_names),
    ("redundant-throws", members::redundant_throws),
    ("exposed-private-type", members::exposed_private_type),
    ("ambiguous-method-reference", members::ambiguous_method_reference),
    ("call-super-in-constructor", constructor_super::call_super_in_constructor),
    ("clone-return-type", clone_return::clone_return_type),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "widened-override".to_owned(),
            CheckFactory::new(|body| typed_check(body, override_checks::widened_need(), override_checks::widened_override())),
        ),
        (
            "useless-abstract-method".to_owned(),
            CheckFactory::new(|body| typed_check(body, override_checks::useless_need(), override_checks::useless_abstract())),
        ),
        ("inherited-signature".to_owned(), CheckFactory::new(inherited_signature)),
        ("constructor-calls-overridable-method".to_owned(), CheckFactory::new(constructor_calls)),
        (
            "functional-interface-method-changed".to_owned(),
            typed_finder(
                functional_interface::need,
                functional_interface::functional_interface_method_changed,
            ),
        ),
        ("method-override".to_owned(), CheckFactory::new(method_override)),
        (
            "varargs-override-mismatch".to_owned(),
            typed_finder(method_override::need, method_override::varargs_mismatch),
        ),
        (
            "functional-interface-clash".to_owned(),
            typed_finder(overload_clash::need, overload_clash::functional_interface_clash),
        ),
        (
            "delegating-override".to_owned(),
            typed_finder(useless_override::need, useless_override::delegating_override),
        ),
        ("must-invoke-super".to_owned(), typed_finder(super_calls::super_need, super_calls::must_invoke_super)),
        ("for-override".to_owned(), CheckFactory::new(for_override)),
        ("inherited-member".to_owned(), CheckFactory::new(inherited_member)),
        (
            "inferred-ignored-result".to_owned(),
            typed_finder(inherited::ignored_need, inherited::inferred_ignored_result),
        ),
    ])
}

fn typed_check(body: &RuleBody, need: ward_analysis_engine::domain::rule::FactNeed, find: crate::domain::checks::finder_checks::TypedFind) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(body.required("message")?, need, find))))
}

fn inherited_signature(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = SignatureMode::named(&body.required("mode")?)
        .ok_or_else(|| BodyError::Invalid("unknown inherited-signature mode".to_owned()))?;
    let check = TypedCheck::new(
        body.required("message")?,
        mode.need(),
        inherited_signature::inherited_signature(mode),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn constructor_calls(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let scanned = Scanned {
        methods: body.optional_strings("methods")?,
        parameter_types: body.optional_strings("parameter-types")?,
    };
    let find = constructor_calls::constructor_calls_overridable_method(scanned);
    built(body, find)
}

fn method_override(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let criteria = Criteria {
        overridden_annotations: body.strings("overridden-annotations")?,
        required_annotations: body.optional_strings("required-annotations")?,
        require_super_call: body.boolean_or("require-super-call", false)?,
    };
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        method_override::need(),
        method_override::finder(criteria),
    ))))
}

fn for_override(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedHitCheck::new(
        body.required("message")?,
        dropped_result_set::calls_need(),
        super_calls::for_override(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn inherited_member(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let name = body.required("mode")?;
    let mode = inherited::Mode::named(&name)
        .ok_or_else(|| BodyError::Invalid(format!("unknown inherited-member mode '{name}'")))?;
    let check = TypedCheck::new(
        body.required("message")?,
        inherited::need(),
        inherited::inherited_member(mode),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}
