//! The declarative checks that only Rust rules use, and the providers a Rust run registers.
mod magic_number;
mod too_many_methods;
pub mod taint;

use crate::domain::fact_lints as facts;
use crate::domain::flag_parameter::BooleanFlagParameterCheck;
use crate::domain::lints;
use crate::domain::typed::{
    ForKvMapCheck, GetFirstCheck, IterKvMapCheck, LenZeroCheck, ManualContainsCheck, MapCloneCheck, RedundantClosureCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{
    BuiltCheck, CheckFactory, CheckProvider, CoreCheckProvider, RuleBody, forbidden_node,
};
use ward_analysis_engine::domain::check::RuleCheck;

/// The checks of the Rust module.
#[derive(Debug, Clone, Copy, Default)]
pub struct RustCheckProvider;

fn message_only(build: fn(String) -> Box<dyn RuleCheck>) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| Ok(BuiltCheck::Unit(build(body.required("message")?))))
}

/// A shape rule whose matches the type facts confirm (#1327): the body holds the shape of a
/// `forbidden-node` rule, and `refine` keeps the matches the facts bear out. A refinement that
/// reads no facts (`typed` false) runs on the file alone.
fn refining(refine: facts::Refine, typed: bool) -> CheckFactory {
    CheckFactory::with_modifiers(move |body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(facts::refined(Box::new(inner), refine, typed)))
    })
}

/// A `forbidden-node` shape whose matches the rest of the file can excuse.
fn excused(exempt: lints::Exempt) -> CheckFactory {
    CheckFactory::with_modifiers(move |body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(lints::exempting(Box::new(inner), exempt)))
    })
}

/// A `forbidden-node` shape whose matches each say which Rust their advice needs.
fn versioned(need: lints::Need) -> CheckFactory {
    CheckFactory::with_modifiers(move |body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(lints::needing(Box::new(inner), need)))
    })
}

/// A `forbidden-node` shape of a query handed a `format!`, kept where the text has a run-time value.
fn runtime_sql() -> CheckFactory {
    CheckFactory::with_modifiers(|body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(lints::without_constant_text(Box::new(inner))))
    })
}

/// A `forbidden-node` shape of a spawned child bound to a name, with the children dropped in other ways.
fn zombie_processes() -> CheckFactory {
    CheckFactory::with_modifiers(|body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(facts::zombie_processes(Box::new(inner), body.required("message")?)))
    })
}

/// A `forbidden-node` shape of `min` and `max`, kept where both bounds are known and in order.
fn known_clamp() -> CheckFactory {
    CheckFactory::with_modifiers(|body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(facts::known_clamp(Box::new(inner))))
    })
}

/// A `forbidden-node` shape of a peekable iterator bound to a name, kept where the code only iterates it.
fn unused_peekable() -> CheckFactory {
    CheckFactory::with_modifiers(|body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(facts::only_iterated(facts::refined(Box::new(inner), facts::PEEKABLE_BINDING, true))))
    })
}

/// The checks of the rules that suggest a method of the standard library.
fn receiver_checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-unnecessary-get-then-check".to_owned(), refining(facts::GET_THEN_CHECK, true)),
        ("rust-bool-assert-comparison".to_owned(), refining(facts::BOOL_ASSERT, true)),
        ("rust-manual-instant-elapsed".to_owned(), refining(facts::INSTANT_ELAPSED, true)),
        ("rust-unused-io-amount".to_owned(), refining(facts::IO_AMOUNT, true)),
        ("rust-unused-peekable".to_owned(), unused_peekable()),
        ("rust-manual-clamp".to_owned(), known_clamp()),
    ]
}

impl CheckProvider for RustCheckProvider {
    fn name(&self) -> &str {
        "rust"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        unused_and_dead_checks().into_iter().chain(declaration_checks()).chain(style_checks()).chain(expression_type_checks()).chain(expression_checks()).chain(parameter_and_transmute_checks()).chain(receiver_checks()).chain(flag_parameter_checks()).chain(magic_number::checks()).chain(too_many_methods::checks()).collect()
    }
}

/// The checks of code that is dead, unused or written in a way that has a shorter form.
fn unused_and_dead_checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-dead-code".to_owned(), message_only(facts::dead_code)),
        ("rust-clone-on-copy".to_owned(), message_only(facts::clone_on_copy)),
        ("rust-named-arguments-used-positionally".to_owned(), message_only(lints::named_arguments_used_positionally)),
        ("rust-unused-imports".to_owned(), message_only(facts::unused_imports)),
        ("rust-duplicate-underscore-argument".to_owned(), message_only(lints::duplicate_underscore_argument)),
        ("rust-get-first".to_owned(), message_only(GetFirstCheck::boxed)),
        ("rust-sql-built-from-parameter".to_owned(), runtime_sql()),
        ("rust-zombie-processes".to_owned(), zombie_processes()),
        ("rust-sql-string-formatting".to_owned(), message_only(lints::sql_string_formatting)),
        ("rust-for-kv-map".to_owned(), message_only(ForKvMapCheck::boxed)),
        ("rust-iter-kv-map".to_owned(), message_only(|message| lints::needing(IterKvMapCheck::boxed(message), lints::into_keys))),
        ("rust-manual-contains".to_owned(), message_only(ManualContainsCheck::boxed)),
        ("rust-len-zero".to_owned(), message_only(LenZeroCheck::boxed)),
        ("rust-map-clone".to_owned(), message_only(MapCloneCheck::boxed)),
        ("rust-multiple-inherent-impl".to_owned(), message_only(lints::multiple_inherent_impl)),
        ("rust-single-use-lifetimes".to_owned(), message_only(lints::single_use_lifetimes)),
        ("rust-unconditional-recursion".to_owned(), message_only(lints::unconditional_recursion)),
        ("rust-undocumented-unsafe-blocks".to_owned(), message_only(lints::undocumented_unsafe_blocks)),
        ("rust-unused-doc-comments".to_owned(), message_only(lints::unused_doc_comments)),
        ("rust-reversed-empty-ranges".to_owned(), message_only(lints::reversed_empty_ranges)),
        ("rust-duplicate-mod".to_owned(), message_only(lints::duplicate_mod)),
        ("rust-manual-range-patterns".to_owned(), message_only(lints::manual_range_patterns)),
        ("rust-unused-labels".to_owned(), message_only(lints::unused_labels)),
        ("rust-unused-lifetimes".to_owned(), message_only(lints::unused_lifetimes)),
        ("rust-needless-lifetimes".to_owned(), message_only(lints::needless_lifetimes)),
        ("rust-copy-iterator".to_owned(), message_only(lints::copy_iterator)),
        ("rust-unsafe-derive-deserialize".to_owned(), message_only(lints::unsafe_derive_deserialize)),
        ("rust-inconsistent-struct-constructor".to_owned(), message_only(lints::inconsistent_struct_constructor)),
        ("rust-default-constructed-unit-structs".to_owned(), message_only(lints::default_constructed_unit_structs)),
        ("rust-non-send-fields-in-send-ty".to_owned(), message_only(lints::non_send_fields_in_send_ty)),
        ("rust-misnamed-getters".to_owned(), message_only(lints::misnamed_getters)),
        ("rust-struct-field-names".to_owned(), message_only(lints::struct_field_names)),
        ("rust-enum-variant-names".to_owned(), message_only(lints::enum_variant_names)),
        ("rust-module-name-repetitions".to_owned(), message_only(lints::module_name_repetitions)),
        ("rust-unused-type-parameters".to_owned(), message_only(lints::unused_type_parameters)),
        ("rust-derived-hash-with-manual-eq".to_owned(), message_only(lints::derived_hash_with_manual_eq)),
        ("rust-derive-ord-xor-partial-ord".to_owned(), message_only(lints::derive_ord_xor_partial_ord)),
        ("rust-expl-impl-clone-on-copy".to_owned(), message_only(lints::expl_impl_clone_on_copy)),
        ("rust-non-canonical-clone-impl".to_owned(), message_only(lints::non_canonical_clone_impl)),
    ]
}

/// The checks of how items are declared and named.
fn declaration_checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-non-canonical-partial-ord-impl".to_owned(), message_only(lints::non_canonical_partial_ord_impl)),
        ("rust-new-without-default".to_owned(), message_only(lints::new_without_default)),
        ("rust-self-named-constructors".to_owned(), message_only(lints::self_named_constructors)),
        ("rust-missing-safety-doc".to_owned(), message_only(lints::missing_safety_doc)),
        ("rust-missing-errors-doc".to_owned(), message_only(lints::missing_errors_doc)),
        ("rust-missing-panics-doc".to_owned(), message_only(lints::missing_panics_doc)),
        ("rust-unnecessary-safety-doc".to_owned(), message_only(lints::unnecessary_safety_doc)),
        ("rust-empty-line-after-doc-comments".to_owned(), message_only(lints::empty_line_after_doc_comments)),
        ("rust-empty-line-after-outer-attr".to_owned(), message_only(lints::empty_line_after_outer_attr)),
        ("rust-empty-docs".to_owned(), message_only(lints::empty_docs)),
        ("rust-match-same-arms".to_owned(), message_only(lints::match_same_arms)),
        ("rust-min-max".to_owned(), message_only(lints::min_max)),
        ("rust-new-ret-no-self".to_owned(), message_only(lints::new_ret_no_self)),
        ("rust-return-self-not-must-use".to_owned(), message_only(lints::return_self_not_must_use)),
        ("rust-too-long-first-doc-paragraph".to_owned(), message_only(lints::too_long_first_doc_paragraph)),
        ("rust-doc-paragraphs-missing-punctuation".to_owned(), message_only(lints::doc_paragraphs_missing_punctuation)),
        ("rust-many-single-char-names".to_owned(), message_only(lints::many_single_char_names)),
        ("rust-bad-bit-mask".to_owned(), message_only(lints::bad_bit_mask)),
        ("rust-ineffective-bit-mask".to_owned(), message_only(lints::ineffective_bit_mask)),
        ("rust-redundant-comparisons".to_owned(), message_only(lints::redundant_comparisons)),
        ("rust-branches-sharing-code".to_owned(), message_only(lints::branches_sharing_code)),
        ("rust-literal-string-with-formatting-args".to_owned(), message_only(lints::literal_string_with_formatting_args)),
        ("rust-match-overlapping-arm".to_owned(), message_only(lints::match_overlapping_arm)),
        ("rust-possible-missing-else".to_owned(), message_only(lints::possible_missing_else)),
        ("rust-suspicious-else-formatting".to_owned(), message_only(lints::suspicious_else_formatting)),
        ("rust-suspicious-assignment-formatting".to_owned(), message_only(lints::suspicious_assignment_formatting)),
        ("rust-suspicious-unary-op-formatting".to_owned(), message_only(lints::suspicious_unary_op_formatting)),
        ("rust-unnecessary-safety-comment".to_owned(), message_only(lints::unnecessary_safety_comment)),
        ("rust-doc-lazy-continuation".to_owned(), message_only(lints::doc_lazy_continuation)),
        ("rust-doc-overindented-list-items".to_owned(), message_only(lints::doc_overindented_list_items)),
        ("rust-test-attr-in-doctest".to_owned(), message_only(lints::test_attr_in_doctest)),
        ("rust-doc-broken-link".to_owned(), message_only(lints::doc_broken_link)),
        ("rust-doc-suspicious-footnotes".to_owned(), message_only(lints::doc_suspicious_footnotes)),
        ("rust-doc-markdown".to_owned(), message_only(lints::doc_markdown)),
        ("rust-needless-update".to_owned(), message_only(lints::needless_update)),
        ("rust-missing-fields-in-debug".to_owned(), message_only(lints::missing_fields_in_debug)),
        ("rust-manual-noop-waker".to_owned(), message_only(lints::manual_noop_waker)),
        ("rust-approx-constant".to_owned(), versioned(lints::tau_constant)),
        ("rust-assigning-clones".to_owned(), versioned(lints::clone_into)),
        ("rust-question-mark".to_owned(), versioned(lints::question_mark_of_option)),
        ("rust-unnecessary-lazy-evaluations".to_owned(), versioned(lints::then_some)),
        ("rust-manual-inspect".to_owned(), versioned(lints::inspect_of_value)),
        ("rust-unnecessary-map-or".to_owned(), versioned(lints::map_or_predicate)),
        ("rust-duration-suboptimal-units".to_owned(), versioned(lints::duration_unit)),
        ("rust-option-as-ref-deref".to_owned(), versioned(lints::as_deref_of_result)),
        ("rust-manual-rem-euclid".to_owned(), versioned(lints::rem_euclid_in_constant)),
        ("rust-from-over-into".to_owned(), versioned(lints::from_of_foreign_type)),
        ("rust-wrong-self-convention".to_owned(), excused(lints::conversions_of_copy_types)),
        ("rust-redundant-locals".to_owned(), excused(lints::moves_into_blocks)),
        ("rust-uninit-assumed-init".to_owned(), excused(lints::arrays_of_uninit)),
        ("rust-mut-range-bound".to_owned(), excused(lints::writes_that_leave)),
        ("rust-manual-range-contains".to_owned(), excused(lints::float_constant_bounds)),
        ("rust-arithmetic-side-effects".to_owned(), excused(lints::exact_arithmetic)),
        ("rust-min-ident-chars".to_owned(), excused(lints::trait_parameter_names)),
        ("rust-into-iter-without-iter".to_owned(), excused(lints::private_iterables)),
        ("rust-must-use-candidate".to_owned(), excused(lints::must_use_returns)),
        ("rust-range-minus-one".to_owned(), excused(lints::ranges_of_fixed_type)),
        ("rust-range-plus-one".to_owned(), excused(lints::ranges_of_fixed_type)),
        ("rust-mutex-atomic".to_owned(), excused(lints::beside_condvar)),
        ("rust-trivially-copy-pass-by-ref".to_owned(), excused(lints::returned_references)),
        ("rust-unnecessary-box-returns".to_owned(), excused(lints::large_boxes)),
        ("rust-iter-on-single-items".to_owned(), excused(lints::mixed_branches)),
        ("rust-iter-on-empty-collections".to_owned(), excused(lints::mixed_branches)),
        ("rust-unnecessary-trailing-comma".to_owned(), message_only(lints::unnecessary_trailing_comma)),
    ]
}

/// The checks of style and of the code a type decides.
fn style_checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-type-complexity".to_owned(), message_only(lints::type_complexity)),
        ("rust-similar-names".to_owned(), message_only(lints::similar_names)),
        ("rust-single-call-fn".to_owned(), message_only(lints::single_call_fn)),
        ("rust-mod-module-files".to_owned(), message_only(lints::mod_module_files)),
        ("rust-self-named-module-files".to_owned(), message_only(lints::self_named_module_files)),
        ("rust-definition-in-module-root".to_owned(), message_only(lints::definition_in_module_root)),
        ("rust-doc-link-code".to_owned(), message_only(lints::doc_link_code)),
        ("rust-elidable-lifetime-names".to_owned(), message_only(lints::elidable_lifetime_names)),
        ("rust-mixed-read-write-in-expression".to_owned(), message_only(lints::mixed_read_write_in_expression)),
        ("rust-only-used-in-recursion".to_owned(), message_only(lints::only_used_in_recursion)),
        ("rust-self-only-used-in-recursion".to_owned(), message_only(lints::self_only_used_in_recursion)),
        ("rust-possible-missing-comma".to_owned(), message_only(lints::possible_missing_comma)),
        ("rust-shadow-unrelated".to_owned(), message_only(lints::shadow_unrelated)),
        ("rust-suspicious-operation-groupings".to_owned(), message_only(lints::suspicious_operation_groupings)),
        ("rust-cast-enum-constructor".to_owned(), message_only(facts::cast_enum_constructor)),
        ("rust-rest-pat-in-fully-bound-structs".to_owned(), message_only(facts::rest_pat_in_fully_bound_structs)),
        ("rust-rest-pattern-accessible-field".to_owned(), message_only(facts::rest_pattern_accessible_field)),
        ("rust-multiple-unsafe-ops-per-block".to_owned(), message_only(facts::multiple_unsafe_ops_per_block)),
        ("rust-non-zero-suggestions".to_owned(), message_only(facts::non_zero_suggestions)),
        ("rust-index-refutable-slice".to_owned(), message_only(facts::index_refutable_slice)),
        ("rust-pointers-in-nomem-asm-block".to_owned(), message_only(facts::pointers_in_nomem_asm_block)),
        ("rust-uninhabited-references".to_owned(), message_only(facts::uninhabited_references)),
        ("rust-invalid-regex".to_owned(), message_only(facts::invalid_regex)),
        ("rust-serde-api-misuse".to_owned(), message_only(facts::serde_api_misuse)),
        ("rust-unused-async-trait-impl".to_owned(), message_only(facts::unused_async_trait_impl)),
        ("rust-iter-out-of-bounds".to_owned(), message_only(facts::iter_out_of_bounds)),
        ("rust-redundant-slicing".to_owned(), message_only(facts::redundant_slicing)),
        ("rust-missing-asserts-for-indexing".to_owned(), message_only(facts::missing_asserts_for_indexing)),
        ("rust-chunks-exact-to-as-chunks".to_owned(), message_only(facts::chunks_exact_to_as_chunks)),
        ("rust-inherent-to-string-shadow-display".to_owned(), message_only(facts::inherent_to_string_shadow_display)),
        ("rust-iter-with-drain".to_owned(), message_only(facts::iter_with_drain)),
        ("rust-uninlined-format-args".to_owned(), message_only(facts::uninlined_format_args)),
        ("rust-boxed-local".to_owned(), message_only(facts::boxed_local)),
        ("rust-needless-borrows-for-generic-args".to_owned(), message_only(facts::needless_borrows_for_generic_args)),
        ("rust-by-ref-peekable-peek".to_owned(), message_only(facts::by_ref_peekable_peek)),
        ("rust-unnecessary-mut-passed".to_owned(), message_only(facts::unnecessary_mut_passed)),
        ("rust-let-underscore-future".to_owned(), message_only(facts::let_underscore_future)),
        ("rust-let-underscore-must-use".to_owned(), message_only(facts::let_underscore_must_use)),
        ("rust-mismatched-bit-width-type".to_owned(), message_only(facts::mismatched_bit_width_type)),
        ("rust-invalid-upcast-comparisons".to_owned(), message_only(facts::invalid_upcast_comparisons)),
        ("rust-redundant-clone".to_owned(), message_only(facts::redundant_clone)),
        ("rust-collection-is-never-read".to_owned(), message_only(facts::collection_is_never_read)),
        ("rust-needless-type-cast".to_owned(), message_only(facts::needless_type_cast)),
        ("rust-readonly-write-lock".to_owned(), message_only(facts::readonly_write_lock)),
        ("rust-redundant-iter-cloned".to_owned(), message_only(facts::redundant_iter_cloned)),
        ("rust-unused-trait-names".to_owned(), message_only(facts::unused_trait_names)),
        ("rust-volatile-composites".to_owned(), message_only(facts::volatile_composites)),
        ("rust-coerce-container-to-any".to_owned(), message_only(facts::coerce_container_to_any)),
        ("rust-unit-arg".to_owned(), message_only(facts::unit_arg)),
        ("rust-significant-drop-tightening".to_owned(), message_only(facts::significant_drop_tightening)),
        ("rust-assert-is-empty".to_owned(), message_only(facts::assert_is_empty)),
        (
            "rust-redundant-closure".to_owned(),
            message_only(RedundantClosureCheck::boxed),
        ),
    ]
}

/// The checks of the lints that the type of an expression decides (#1280).
fn expression_type_checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-cast-enum-truncation".to_owned(), message_only(facts::cast_enum_truncation)),
        ("rust-cast-lossless".to_owned(), message_only(facts::cast_lossless)),
        ("rust-cast-ptr-alignment".to_owned(), message_only(facts::cast_ptr_alignment)),
        ("rust-cast-slice-different-sizes".to_owned(), message_only(facts::cast_slice_different_sizes)),
        ("rust-cloned-instead-of-copied".to_owned(), message_only(facts::cloned_instead_of_copied)),
        ("rust-drop-non-drop".to_owned(), message_only(facts::drop_non_drop)),
        ("rust-explicit-auto-deref".to_owned(), message_only(facts::explicit_auto_deref)),
        ("rust-flat-map-option".to_owned(), message_only(facts::flat_map_option)),
        ("rust-forget-non-drop".to_owned(), message_only(facts::forget_non_drop)),
        ("rust-ignored-unit-patterns".to_owned(), message_only(facts::ignored_unit_patterns)),
        ("rust-implicit-clone".to_owned(), message_only(facts::implicit_clone)),
        ("rust-inefficient-to-string".to_owned(), message_only(facts::inefficient_to_string)),
        ("rust-large-enum-variant".to_owned(), message_only(facts::large_enum_variant)),
        ("rust-large-types-passed-by-value".to_owned(), message_only(facts::large_types_passed_by_value)),
        ("rust-match-wildcard-for-single-variants".to_owned(), message_only(facts::match_wildcard_for_single_variants)),
        ("rust-missing-trait-methods".to_owned(), message_only(facts::missing_trait_methods)),
    ]
}

/// The checks of the expression lints that the types of the compiler decide (#1281).
/// The checks of the parameters a function takes more of than it needs, and of transmutes (#1281).
fn parameter_and_transmute_checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-needless-pass-by-ref-mut".to_owned(), message_only(facts::needless_pass_by_ref_mut)),
        ("rust-needless-pass-by-value".to_owned(), message_only(facts::needless_pass_by_value)),
        ("rust-transmute-undefined-repr".to_owned(), message_only(facts::transmute_undefined_repr)),
    ]
}

/// The check of a public function that branches on a boolean parameter.
fn flag_parameter_checks() -> Vec<(String, CheckFactory)> {
    let build = CheckFactory::new(|body: &RuleBody| {
        Ok(BuiltCheck::Unit(BooleanFlagParameterCheck::boxed(body.integer("max-lines")?, body.required("message")?)))
    });
    vec![("rust-boolean-flag-parameter".to_owned(), build)]
}

fn expression_checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-mut-mutex-lock".to_owned(), message_only(facts::mut_mutex_lock)),
        ("rust-needless-borrow".to_owned(), message_only(facts::needless_borrow)),
        ("rust-needless-nonzero-get".to_owned(), message_only(facts::needless_nonzero_get)),
        ("rust-needless-option-as-deref".to_owned(), message_only(facts::needless_option_as_deref)),
        ("rust-pattern-type-mismatch".to_owned(), message_only(facts::pattern_type_mismatch)),
        ("rust-ref-binding-to-reference".to_owned(), message_only(facts::ref_binding_to_reference)),
        ("rust-renamed-function-params".to_owned(), message_only(facts::renamed_function_params)),
        ("rust-result-large-err".to_owned(), message_only(facts::result_large_err)),
        ("rust-stable-sort-primitive".to_owned(), message_only(facts::stable_sort_primitive)),
        ("rust-suspicious-to-owned".to_owned(), message_only(facts::suspicious_to_owned)),
        ("rust-type-id-on-box".to_owned(), message_only(facts::type_id_on_box)),
        ("rust-unnecessary-debug-formatting".to_owned(), message_only(facts::unnecessary_debug_formatting)),
        ("rust-unnecessary-fallible-conversions".to_owned(), message_only(facts::unnecessary_fallible_conversions)),
        ("rust-unnecessary-to-owned".to_owned(), message_only(facts::unnecessary_to_owned)),
        ("rust-useless-asref".to_owned(), message_only(facts::useless_asref)),
        ("rust-zst-offset".to_owned(), message_only(facts::zst_offset)),
    ]
}

/// Every provider a run over Rust files registers: the shared checks, then the Rust ones.
#[must_use]
pub fn rust_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![
        Box::new(CoreCheckProvider),
        Box::new(RustCheckProvider),
        Box::new(taint::rust_taint_provider()),
    ]
}
