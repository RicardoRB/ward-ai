//! The factories of the shapes checks.
use super::factories::{Plain, built, find_check, plain_table, unset_pattern};
use crate::domain::checks::shapes::{descendant_token, enclosing_method, guarded_shape, scoped_shape};
use crate::domain::checks::shapes::compact_accessor::compact_constructor_accessor;
use crate::domain::checks::shapes::descendant_count::{CountedKinds, DescendantCountCheck};
use crate::domain::checks::shapes::descendant_token::Limits;
use crate::domain::checks::shapes::enclosing_method::Criteria as EnclosingCriteria;
use crate::domain::checks::shapes::guarded_shape::{Forbidden, Guard};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::Shape;

const PLAIN: [Plain; 1] = [
    ("compact-constructor-accessor", compact_constructor_accessor),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("descendant-token".to_owned(), CheckFactory::new(descendant)),
        ("enclosing-method".to_owned(), CheckFactory::new(enclosing_method)),
        ("scoped-shape".to_owned(), CheckFactory::new(scoped_shape)),
        ("guarded-shape".to_owned(), CheckFactory::new(guarded)),
        ("descendant-count".to_owned(), CheckFactory::new(descendant_count)),
    ])
}

fn descendant(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let limits = Limits {
        parents: body.string_list("parents")?,
        limited: body.string_list("limited")?,
        minimum_depth: body.integer_or("minimum-depth", 0)?,
        maximum_depth: body.integer_or("maximum-depth", usize::MAX)?,
        minimum_number: body.integer_or("minimum-number", 0)?,
        maximum_number: body.integer_or("maximum-number", usize::MAX)?,
        sum: body.boolean_or("sum-token-counts", false)?,
    };
    find_check(body, descendant_token::descendant_token(limits))
}

fn enclosing_method(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let child = body.string_or("child", "")?;
    let criteria = EnclosingCriteria {
        kinds: body.optional_strings("kinds")?,
        text: unset_pattern(body, "text")?,
        methods: body.optional_strings("methods")?,
        annotation: unset_pattern(body, "annotation")?,
        child: (!child.is_empty()).then_some(child),
        outside_throw: body.boolean_or("outside-throw", false)?,
    };
    built(body, enclosing_method::enclosing_method(criteria))
}

/// Nodes of a shape that what a name means does not make harmless.
fn scoped_shape(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let shapes = body
        .strings("shape")?
        .iter()
        .map(|shape| Shape::parse(shape).map_err(BodyError::Invalid))
        .collect::<Result<Vec<_>, _>>()?;
    let name = body.required("unless")?;
    let unless = scoped_shape::Unless::named(&name)
        .ok_or_else(|| BodyError::Invalid(format!("unknown scoped-shape exception '{name}'")))?;
    built(body, scoped_shape::scoped_shape(body.required("kind")?, shapes, unless))
}

fn guarded(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let shapes = body
        .strings("shape")?
        .iter()
        .map(|text| Shape::parse(text).map_err(BodyError::Invalid))
        .collect::<Result<Vec<_>, _>>()?;
    let name = body.required("unless")?;
    let guard = Guard::named(&name).ok_or_else(|| BodyError::Invalid(format!("unless: unknown guard {name}")))?;
    let forbidden = Forbidden {
        kinds: body.strings("kinds")?.into_iter().collect(),
        shapes,
        modifiers: body.optional_strings("modifiers")?.into_iter().collect(),
    };
    built(body, guarded_shape::guarded_shape(forbidden, guard))
}

fn descendant_count(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = DescendantCountCheck {
        kinds: body.strings("kinds")?,
        counted: CountedKinds {
            kinds: body.strings("counted")?,
            requires_sibling: body.string_map("requires-sibling")?,
            cancelled_by: body.string_map("cancelled-by")?,
            except_first_child: body.string_map("except-first-child")?,
        },
        base: body.integer_or("base", 0)?,
        max: body.integer("max")?,
        exempt_modifiers: body.optional_strings("exempt-modifiers")?,
        message: body.required("message")?,
    };
    Ok(BuiltCheck::Unit(Box::new(check)))
}
