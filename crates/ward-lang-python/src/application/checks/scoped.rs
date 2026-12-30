//! The checks that read the scopes of a unit.
use super::{scoped, scoped_limit, scoped_unit, scoped_with_body};
use crate::domain::checks as c;
use crate::domain::checks::support::ScopedBoxed;
use std::collections::BTreeMap;
use ward_analysis_api::domain::scope::ScopeKind;
use ward_analysis_engine::application::rule::{BodyError, CheckFactory, RuleBody};

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = BTreeMap::from([
        (
            "unused-import-binding".to_owned(),
            scoped_unit(|| Box::new(c::unused_import_binding)),
        ),
        (
            "python-unused-binding".to_owned(),
            scoped(|| Box::new(c::unused_local_variable)),
        ),
        (
            "runtime-import-in-type-checking-block".to_owned(),
            scoped_unit(|| Box::new(c::runtime_import_in_type_checking_block)),
        ),
        (
            "missing-f-string-syntax".to_owned(),
            scoped_unit(|| Box::new(c::missing_f_string_syntax)),
        ),
        (
            "typing-only-standard-library-import".to_owned(),
            scoped_unit(|| Box::new(c::typing_only_standard_library_import)),
        ),
        (
            "typing-only-first-party-import".to_owned(),
            scoped_unit(|| Box::new(c::typing_only_first_party_import)),
        ),
        (
            "typing-only-third-party-import".to_owned(),
            scoped_unit(|| Box::new(c::typing_only_third_party_import)),
        ),
        (
            "unquoted-type-alias".to_owned(),
            scoped_unit(|| Box::new(c::unquoted_type_alias)),
        ),
        (
            "quoted-type-alias".to_owned(),
            scoped_unit(|| Box::new(c::quoted_type_alias)),
        ),
        (
            "builtin-attribute-shadowing".to_owned(),
            scoped_unit(|| Box::new(c::builtin_attribute_shadowing)),
        ),
        (
            "star-import-usage".to_owned(),
            scoped(|| Box::new(c::star_import_usage)),
        ),
        (
            "unused-annotation".to_owned(),
            scoped(|| Box::new(c::unused_annotation)),
        ),
        (
            "undefined-export".to_owned(),
            scoped(|| Box::new(c::undefined_export)),
        ),
        (
            "redefined-outer-name".to_owned(),
            scoped(|| Box::new(c::redefined_outer_name)),
        ),
        (
            "unused-unpacked-binding".to_owned(),
            scoped(|| Box::new(c::unused_unpacked_binding)),
        ),
        (
            "unbound-local".to_owned(),
            scoped(|| Box::new(c::unbound_local)),
        ),
        (
            "sys-exit-call".to_owned(),
            scoped(|| Box::new(c::sys_exit_call)),
        ),
        (
            "redefinition".to_owned(),
            scoped(|| Box::new(c::redefinition)),
        ),
        (
            "loop-closure".to_owned(),
            scoped(|| Box::new(c::loop_closure)),
        ),
        (
            "module-constant-name".to_owned(),
            scoped_unit(|| Box::new(c::module_constant_name)),
        ),
        (
            "function-redefined".to_owned(),
            scoped(|| Box::new(c::function_redefined)),
        ),
        (
            "possibly-unused-variable".to_owned(),
            scoped(|| Box::new(c::possibly_unused_variable)),
        ),
        (
            "python-variable-distance".to_owned(),
            scoped_limit("max", c::variable_distance),
        ),
        ("outside-scope".to_owned(), scoped_with_body(outside_scope)),
    ]);
    all.extend(comprehension_checks());
    all
}

/// The loops that a comprehension or a copy replaces, told apart by where their names are read.
fn comprehension_checks() -> [(String, CheckFactory); 3] {
    [
        (
            "manual-list-copy".to_owned(),
            scoped_unit(|| Box::new(c::manual_list_copy)),
        ),
        (
            "manual-list-comprehension".to_owned(),
            scoped_unit(|| Box::new(c::manual_list_comprehension)),
        ),
        (
            "manual-dict-comprehension".to_owned(),
            scoped_unit(|| Box::new(c::manual_dict_comprehension)),
        ),
    ]
}

fn outside_scope(body: &RuleBody) -> Result<ScopedBoxed, BodyError> {
    let kinds = body.strings("kinds")?;
    let mut within = Vec::new();
    for name in body.strings("within")? {
        within.push(
            scope_kind(&name)
                .ok_or_else(|| BodyError::Invalid(format!("unknown scope kind {name}")))?,
        );
    }
    Ok(Box::new(move |root, view| {
        c::outside_scope(root, view, &kinds, &within)
    }))
}

fn scope_kind(name: &str) -> Option<ScopeKind> {
    match name {
        "MODULE" => Some(ScopeKind::Module),
        "CLASS" => Some(ScopeKind::Class),
        "FUNCTION" => Some(ScopeKind::Function),
        "BLOCK" => Some(ScopeKind::Block),
        "COMPREHENSION" => Some(ScopeKind::Comprehension),
        "LAMBDA" => Some(ScopeKind::Lambda),
        _ => None,
    }
}
