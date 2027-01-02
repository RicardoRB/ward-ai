//! The factories of the imports checks.
use super::factories::{Plain, built, plain_table, typed_finder, with_limit};
use crate::domain::checks::finder_checks::{TypedHitCheck, TypedHitFind};
use crate::domain::checks::imports::{
    custom_import_order, import_control, import_counts, import_declarations, import_order,
    nested_static_import, static_imports,
};
use crate::domain::checks::imports::custom_import_order::Rules;
use crate::domain::checks::imports::import_declarations::IllegalImports;
use crate::domain::checks::imports::import_order::Order;
use crate::domain::checks::imports::module_order::{
    ModulePlacement, module_directive_order, module_import_order,
};
use crate::domain::checks::imports::qualified_type::QualifiedTypeCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::rule::FactNeed;

const PLAIN: [Plain; 1] = [
    ("redundant-import", import_declarations::redundant_import),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("import-order".to_owned(), CheckFactory::new(import_order)),
        ("import-control".to_owned(), CheckFactory::new(import_control)),
        ("custom-import-order".to_owned(), CheckFactory::new(custom_import_order)),
        ("module-directive-order".to_owned(), CheckFactory::new(directive_order)),
        ("module-import-order".to_owned(), CheckFactory::new(module_import_order_check)),
        (
            "non-canonical-static-import".to_owned(),
            typed_hits(static_imports::need(), static_imports::non_canonical_static_import),
        ),
        (
            "unnecessary-type-argument".to_owned(),
            typed_hits(static_imports::need(), static_imports::unnecessary_type_argument),
        ),
        ("unnecessary-qualified-type".to_owned(), CheckFactory::new(unnecessary_qualified_type)),
        (
            "nested-type-static-import".to_owned(),
            typed_finder(
                nested_static_import::need,
                nested_static_import::nested_type_static_import,
            ),
        ),
        ("static-import-count".to_owned(), with_limit("max", import_counts::static_import_count_limit)),
        ("import-count".to_owned(), with_limit("minimum", import_counts::import_count)),
        (
            "static-import".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    import_declarations::static_import(body.optional_strings("excludes")?),
                )
            }),
        ),
        ("illegal-import".to_owned(), CheckFactory::new(illegal_import)),
        (
            "avoid-module-import".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let max = body.integer_or("max-allowed-module-imports", 0)?;
                built(
                    body,
                    import_declarations::avoid_module_import(body.optional_strings("excludes")?, max),
                )
            }),
        ),
    ])
}

fn import_order(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let order = Order {
        groups: if body.contains("groups") {
            body.string_list("groups")?
        } else {
            Vec::new()
        },
        ordered: body.boolean_or("ordered", true)?,
        separated: body.boolean_or("separated", false)?,
        case_sensitive: body.boolean_or("case-sensitive", true)?,
    };
    built(
        body,
        import_order::import_order(&order).map_err(BodyError::Invalid)?,
    )
}

fn import_control(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let rules = if body.contains("rules") {
        body.string_list("rules")?
    } else {
        Vec::new()
    };
    let find = import_control::import_control(&rules, &body.required("path")?)
        .map_err(BodyError::Invalid)?;
    built(body, find)
}

fn custom_import_order(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let rules = Rules {
        order: body.required("custom-import-order-rules")?,
        special: body.required("special-imports-regexp")?,
        standard: body.required("standard-package-regexp")?,
        third_party: body.required("third-party-package-regexp")?,
        sort_alphabetically: body.boolean_or("sort-imports-in-group-alphabetically", false)?,
        separate_lines: body.boolean_or("separate-line-between-groups", true)?,
    };
    built(
        body,
        custom_import_order::custom_import_order(&rules).map_err(BodyError::Invalid)?,
    )
}

fn directive_order(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let order = if body.contains("order") {
        body.string_list("order")?
    } else {
        Vec::new()
    };
    let separation = body.boolean_or("validate-block-separation", true)?;
    built(body, module_directive_order(order, separation))
}

fn module_import_order_check(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let placement = match body.string_or("option", "top")?.as_str() {
        "top" => ModulePlacement::Top,
        "bottom" => ModulePlacement::Bottom,
        other => return Err(BodyError::Invalid(format!("option: {other}"))),
    };
    let separated = body.boolean_or("separated", false)?;
    built(body, module_import_order(placement, separated))
}

/// A check that reports at the places of a typed finder, reading the call and type facts.
fn typed_hits(need: FactNeed, build: fn() -> TypedHitFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
            body.required("message")?,
            need.clone(),
            build(),
        ))))
    })
}

fn unnecessary_qualified_type(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let members = if body.boolean_or("own-members", false)? {
        Some(body.required("own-member-message")?)
    } else {
        None
    };
    Ok(BuiltCheck::Unit(Box::new(QualifiedTypeCheck::new(
        body.required("message")?,
        members,
    ))))
}

fn illegal_import(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let config = IllegalImports {
        packages: body.optional_strings("illegal-pkgs")?,
        classes: body.optional_strings("illegal-classes")?,
        regexp: body.boolean_or("regexp", false)?,
    };
    built(
        body,
        import_declarations::illegal_import(config).map_err(BodyError::Invalid)?,
    )
}
