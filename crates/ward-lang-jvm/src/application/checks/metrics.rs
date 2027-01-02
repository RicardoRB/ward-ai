//! The factories of the metrics checks.
use super::factories::{Limited, Plain, built, plain_table, stating_limit, with_limit};
use crate::domain::checks::finder_checks::{FindCheck, TypedHitCheck};
use crate::domain::checks::metrics::{
    anonymous_lines, class_coupling, data_class, god_class, limits, npath, statement_counts,
};
use crate::domain::checks::metrics::class_coupling::{Counting, Coupling};
use crate::domain::checks::metrics::law_of_demeter::LawOfDemeterCheck;
use crate::domain::checks::metrics::usage_distance::variable_declaration_usage_distance;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The distance a value may be away unless the project says otherwise.
const DEMETER_LIMIT: usize = 2;

const DEFAULT_DISTANCE: usize = 3;

const PLAIN: [Plain; 6] = [
    ("utility-class", limits::utility_class),
    ("public-in-non-public", limits::public_in_non_public),
    ("no-clone", || limits::object_method("clone", false)),
    ("no-finalizer", || limits::object_method("finalize", false)),
    ("super-clone", || limits::object_method("clone", true)),
    ("super-finalize", || limits::object_method("finalize", true)),
];

const LIMITED: [Limited; 5] = [
    ("nested-if", "problem-depth", limits::nested_if),
    ("field-limit", "max", limits::field_limit),
    ("method-limit", "max", limits::method_limit),
    ("public-count", "minimum", limits::public_count),
    ("switch-density", "minimum", limits::switch_density),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(LIMITED
        .into_iter()
        .map(|(name, key, build)| (name.to_owned(), with_limit(key, build))));
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("class-coupling".to_owned(), CheckFactory::new(class_coupling)),
        ("data-class".to_owned(), CheckFactory::new(data_class)),
        ("god-class".to_owned(), CheckFactory::new(god_class)),
        ("law-of-demeter".to_owned(), CheckFactory::new(law_of_demeter)),
        ("variable-declaration-usage-distance".to_owned(), CheckFactory::new(usage_distance)),
        (
            "npath".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    npath::npath(u64::try_from(body.integer("max")?).unwrap_or(u64::MAX)),
                )
            }),
        ),
        (
            "ncss".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let limit = |key: &str| -> Result<usize, BodyError> { body.integer(key) };
                built(
                    body,
                    statement_counts::ncss(
                        limit("method-maximum")?,
                        limit("class-maximum")?,
                        limit("file-maximum")?,
                    ),
                )
            }),
        ),
        (
            "parameter-limit".to_owned(),
            stating_limit("minimum", limits::parameter_limit, |minimum| {
                minimum.saturating_sub(1)
            }),
        ),
        ("anonymous-lines".to_owned(), with_limit("max", anonymous_lines::anonymous_lines)),
    ])
}

fn class_coupling(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let counting = Counting::named(&body.string_or("count", "references")?)
        .ok_or_else(|| BodyError::Invalid("unknown count".to_owned()))?;
    let max = body.integer("max")?;
    let coupling = Coupling {
        counting,
        type_kinds: body.optional_strings("types")?,
        excluded: body.optional_strings("excluded-classes")?,
        max,
    };
    let message = body.required("message")?.replace("{max}", &max.to_string());
    let find = class_coupling::class_coupling(coupling);
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(message, find))))
}

fn data_class(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(body, data_class::data_class())
}

fn god_class(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedHitCheck::new(
        body.required("message")?,
        god_class::need(),
        god_class::god_class(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn law_of_demeter(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let sources = if body.contains("trusted-types") {
        body.string_list("trusted-types")?
    } else {
        Vec::new()
    };
    let trusted = sources
        .iter()
        .map(|source| {
            JavaRegex::new(source)
                .map_err(|error| BodyError::Invalid(format!("trusted-types: {}", error.reason())))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let limit = body.integer_or("limit", DEMETER_LIMIT)?;
    if limit == 0 {
        return Err(BodyError::Invalid("limit: must be at least 1".to_owned()));
    }
    let check = LawOfDemeterCheck::new(body.required("message")?, limit, trusted);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn usage_distance(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let allowed = body.integer_or("allowed-distance", DEFAULT_DISTANCE)?;
    let ignore_finals = body.boolean_or("ignore-finals", true)?;
    built(body, variable_declaration_usage_distance(allowed, ignore_finals))
}
