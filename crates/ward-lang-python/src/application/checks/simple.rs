//! The checks whose rule body is only a message.
use super::message_only;
use crate::domain::checks as c;
use crate::domain::checks::support::Find;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

const CHECKS: &[(&str, Find)] = &[
    ("stop-iteration-return", c::stop_iteration_return),
    ("useless-else-on-loop", c::useless_else_on_loop),
    ("self-assigning-variable", c::self_assigning_variable),
    ("collapsible-if", c::collapsible_if),
    (
        "global-variable-not-assigned",
        c::global_variable_not_assigned,
    ),
    ("except-order", c::except_order),
    ("fstring-docstring", c::fstring_docstring),
    ("star-unpack-limit", c::star_unpack_limit),
    ("import-self", c::import_self),
    ("index-range", c::index_range),
    ("confusing-with", c::confusing_with),
    ("reimported", c::reimported),
    ("overlapping-except", c::overlapping_except),
    ("raise-non-exception", c::raise_non_exception),
    (
        "redefined-argument-from-local",
        c::redefined_argument_from_local,
    ),
    ("duplicate-format-argument", c::duplicate_format_argument),
    ("mixed-comparison-chain", c::mixed_comparison_chain),
    ("callable-comparison", c::callable_comparison),
    ("self-cls-assignment", c::self_cls_assignment),
    ("bare-capture-pattern", c::bare_capture_pattern),
    ("star-after-keyword", c::star_after_keyword),
    ("dunder-call", c::dunder_call),
    ("subprocess-run-check", c::subprocess_run_check),
    ("useless-return", c::useless_return),
    ("named-expr-without-context", c::named_expr_without_context),
    ("argument-order", c::argument_order),
    ("duplicate-handler", c::duplicate_handler),
    ("set-duplicates", c::set_duplicates),
    ("groupby-reuse", c::groupby_reuse),
    ("duplicate-argument-name", c::duplicate_argument_name),
    ("keyword-arg-before-vararg", c::keyword_arg_before_vararg),
    ("no-method-argument", c::no_method_argument),
    ("strip-characters", c::strip_characters),
    ("simplifiable-condition", c::simplifiable_condition),
    ("raise-without-from", c::raise_without_from),
    ("empty-abstract-method", c::empty_abstract_method),
    ("finally-jump", c::finally_jump),
    ("string-annotation", c::string_annotation),
    ("and-or-ternary", c::and_or_ternary),
    ("init-generator", c::init_generator),
    ("unassigned-call-expression", c::unassigned_call_expression),
    ("thread-instantiation", c::thread_instantiation),
    ("bad-super-call", c::bad_super_call),
    ("swap-variables", c::swap_variables),
    ("concat-join", c::concat_join),
    ("open-without-with", c::open_without_with),
    ("except-subclass-order", c::except_subclass_order),
    ("contextmanager-cleanup", c::contextmanager_cleanup),
    (
        "abstract-class-instantiated",
        c::abstract_class_instantiated,
    ),
    (
        "abstract-method-not-overridden",
        c::abstract_method_not_overridden,
    ),
    ("inconsistent-mro", c::inconsistent_mro),
    ("inherit-non-class", c::inherit_non_class),
    ("assigned-call-no-return", c::assigned_call_no_return),
    ("assigned-call-none", c::assigned_call_none),
    ("global-undefined", c::global_undefined),
    ("call-arguments-out-of-order", c::argument_order),
    ("exception-statement", c::exception_statement),
    ("field-call", c::field_call),
    ("match-positional", c::match_positional),
    ("missing-parentheses", c::missing_parentheses),
    ("pointless-string", c::pointless_string),
    ("first-argument", c::first_argument),
    ("nonlocal", c::nonlocal),
    ("special-method-signature", c::special_method_signature),
    ("repeated-keyword", c::repeated_keyword),
    ("pattern-count", c::pattern_count),
    ("shadowed-import", c::shadowed_import),
    ("unreachable-statement", c::unreachable_statement),
    ("override-signature-differs", c::override_signature_differs),
    ("override-parameter-renamed", c::override_parameter_renamed),
    (
        "inconsistent-return-statements",
        c::inconsistent_return_statements,
    ),
    ("overload-order", c::overload_order),
    ("ungrouped-imports", c::ungrouped_imports),
    ("format-index", c::format_index),
    ("slots-conflict", c::slots_conflict),
    ("slots-declare", c::slots_declare),
    ("slots-assign", c::slots_assign),
    ("attribute-outside-init", c::attribute_outside_init),
    (
        "redefined-slots-in-subclass",
        c::redefined_slots_in_subclass,
    ),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    CHECKS
        .iter()
        .map(|(name, find)| ((*name).to_owned(), message_only(*find)))
        .collect()
}
