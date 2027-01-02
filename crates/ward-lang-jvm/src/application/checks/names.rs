//! The factories of the names checks.
use super::factories::{Plain, built, plain_table};
use crate::domain::checks::names::{
    listed_names, named_after_class, negative_booleans, outer_type_filename, type_name_mismatch, type_names,
    type_parameter_qualifiers,
};
use crate::domain::checks::names::listed_names::IllegalThrows;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const ILLEGAL_TYPES: [&str; 12] = [
    "HashMap",
    "HashSet",
    "LinkedHashMap",
    "LinkedHashSet",
    "TreeMap",
    "TreeSet",
    "java.util.HashMap",
    "java.util.HashSet",
    "java.util.LinkedHashMap",
    "java.util.LinkedHashSet",
    "java.util.TreeMap",
    "java.util.TreeSet",
];

const PLAIN: [Plain; 9] = [
    ("named-like-contextual-keyword", type_names::named_like_contextual_keyword),
    ("class-named-like-type-parameter", type_names::class_named_like_type_parameter),
    ("type-parameter-naming", type_names::type_parameter_naming),
    ("variable-name-same-as-type", type_names::variable_name_same_as_type),
    ("type-parameter-shadowing", type_names::type_parameter_shadowing),
    ("negative-boolean", negative_booleans::negative_boolean),
    ("outer-type-filename", outer_type_filename::outer_type_filename),
    ("type-parameter-qualifier", type_parameter_qualifiers::type_parameter_qualifier),
    ("type-name-mismatch", type_name_mismatch::type_name_mismatch),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "member-named-after-class".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let find = match body.required("member")?.as_str() {
                    "field" => named_after_class::field_named_after_class(),
                    "method" => named_after_class::method_named_after_class(),
                    other => {
                        return Err(BodyError::Invalid(format!(
                            "member must be field or method: {other}"
                        )));
                    }
                };
                built(body, find)
            }),
        ),
        (
            "illegal-instantiation".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    listed_names::illegal_instantiation(body.optional_strings("classes")?),
                )
            }),
        ),
        ("illegal-type".to_owned(), CheckFactory::new(illegal_type)),
        ("illegal-throws".to_owned(), CheckFactory::new(illegal_throws)),
        (
            "return-count".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let find = listed_names::return_count(body.integer("max")?, body.integer("max-for-void")?);
                built(body, find)
            }),
        ),
    ])
}

fn illegal_type(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mut names = body.optional_strings("illegal-class-names")?;
    let defaults = names.is_empty();
    if defaults {
        names = ILLEGAL_TYPES.into_iter().map(str::to_owned).collect();
    }
    built(body, listed_names::illegal_type(names, defaults))
}

fn illegal_throws(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let config = IllegalThrows {
        classes: body.strings("illegal-classes")?,
        ignored_names: body.strings("ignored-method-names")?,
        ignore_overridden: body.boolean_or("ignore-overridden-methods", true)?,
    };
    built(body, listed_names::illegal_throws(config))
}
