//! The C# checks that decide on the type facts of the project: the declared types, their members
//! and the calls that resolve to one method. A fact that is unknown makes the check report
//! nothing. A rule body names one with `check = "csharp-typed"` and `rule = "<name>"`.

mod archive_entry;
mod argument_null;
mod assembly_attributes;
mod attribute_literal;
mod body_locals;
mod boolean_comparison;
mod body_paths;
mod callback_calls;
mod cancellation;
mod case_only;
mod cast_through_conversion;
mod castable;
mod collection_builder;
mod collection_expression;
mod collection_initializer;
mod collection_other;
mod composite_format;
mod concrete_type;
mod constant_expected;
mod could_be_static;
mod count_async;
mod dataset_generated;
mod dataset_graph;
mod dataset_member;
mod dead_condition;
mod dictionary_keys;
mod disposal;
mod disposal_flow;
mod element_cast;
mod encryptor_iv;
mod enumeration;
mod equatable;
mod event_handler;
mod exception_constructors;
mod exceptions;
mod explicit_interface;
mod exposed_list;
mod file_directive;
mod foreach_cast;
mod format_string;
mod framework;
mod generic_math;
mod has_flag;
mod hash_code;
mod hidden_method;
mod hierarchy;
mod incorrect_suffix;
mod int_ptr;
mod interfaces;
mod intrinsics;
mod json_parse;
mod kdf_iterations;
mod labeled_jump;
mod lambda_types;
mod library;
mod linq;
mod linq_cast;
mod lock_object;
mod logging;
mod logging_cost;
mod memory;
mod memory_manager;
mod metrics;
mod mvc;
mod namespace_folder;
mod non_serializable;
mod null_guard;
mod nullable_directive;
mod operator_alternate;
mod overridable_call;
mod parameter_names;
mod paths;
mod pointer_field;
mod primary_constructor;
mod private_interface;
mod project;
mod property_accessor;
mod property_get_method;
mod range_indexer;
mod range_operator;
mod reach;
mod readonly_span;
mod readonly_struct;
mod redundant_lambda;
mod redundant_lambda_callee;
mod redundant_lambda_constructor;
mod reference_cycle;
mod regex_calls;
mod response_headers;
mod root_store_add;
mod scope_values;
mod search_values;
mod serialization;
mod serialized;
mod sets;
mod settable_collection;
mod shaped;
mod should_be_property;
mod single_character;
mod spans;
mod static_function;
mod storage_sas;
mod streams;
mod string_comparison;
mod string_search;
mod strings;
mod suppress_message;
mod switch_enum;
mod sync_in_async;
mod tasks;
mod this_qualification;
mod token_order;
mod tree;
mod tuple_names;
mod unbound_nameof;
mod unused_field;
mod unused_value;
mod uri_argument;
mod validating_reader;
mod value_task;
mod value_types;
mod view_state_key;
mod visible_api;
mod when_any;
mod xml_derived_default;
mod xml_schema_by_url;
mod xml_schema_read;
mod xml_without_reader;

pub(crate) use tree::{DEFERRED, Member, TypeDecl, type_declarations};
pub(crate) use case_only::identifiers_differ_by_case_only;
pub(crate) use metrics::{excessive_coupling, unmaintainable};
pub(crate) use serialization::serializable_interface_without_attribute;
pub(crate) use token_order::cancellation_token_not_last;
pub(crate) use suppress_message::invalid_global_suppression;
pub(crate) use tuple_names::{deconstructed, explicit_name};
pub(crate) use unused_field::{Uses, classes_and_structs, private_field_never_used};

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

type Find = fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span>;

/// A check made of one message, the facts it reads and the function that finds the places.
struct Typed {
    message: String,
    kinds: &'static [&'static str],
    facts: &'static [FactKind],
    find: Find,
}

impl RuleCheck for Typed {
    /// Without type facts nothing is decided.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(self.kinds, self.facts)
    }

    fn matches_typed(&self, root: &SyntaxNode, _unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        in_source_order((self.find)(root, types), &self.message)
    }
}

/// The matches at `spans`, in source order and each place once.
fn in_source_order(mut spans: Vec<Span>, message: &str) -> Vec<RuleMatch> {
    spans.sort_by_key(|span| (span.start_line(), span.start_column()));
    spans.dedup();
    spans.into_iter().map(|span| RuleMatch::at(span, message.to_owned())).collect()
}

/// What a typed rule reads: the node kinds whose facts it asks for, the facts, and its finder.
type Entry = (&'static [&'static str], &'static [FactKind], Find);

/// The typed rules, by name.
const RULES: &[(&str, Entry)] = &[
    ("overridable-call-in-constructor", (&["class_declaration", "primary_expression"], &[FactKind::Members, FactKind::Call], overridable_call::find)),
    ("explicit-interface-without-visible-alternative", (&["class_declaration"], &[FactKind::Members], explicit_interface::find)),
    ("equatable-and-equals-mismatch", (&["class_declaration", "struct_declaration"], &[FactKind::Shape, FactKind::Members], equatable::find)),
    ("operator-overload-without-named-alternate", (&["class_declaration", "struct_declaration"], &[FactKind::Members], operator_alternate::find)),
    ("property-name-matches-get-method", (&["class_declaration", "struct_declaration"], &[FactKind::Members], property_get_method::find)),
    ("member-could-be-static", (&["class_declaration"], &[FactKind::Members], could_be_static::find)),
    ("method-should-be-property", (&["class_declaration", "struct_declaration"], &[FactKind::Members], should_be_property::find)),
    ("identifier-incorrect-suffix", (&["class_declaration", "struct_declaration", "interface_declaration", "enum_declaration", "record_declaration", "delegate_declaration"], &[FactKind::Members], incorrect_suffix::find)),
    ("logger-message-delegate-preferred", (logging::KINDS, &[FactKind::Type], logging::delegate_preferred)),
    ("logging-template-not-static", (logging::KINDS, &[FactKind::Type], logging::template_not_static)),
    ("logging-placeholder-name-pascal-case", (logging::KINDS, &[FactKind::Type], logging::placeholder_not_pascal_case)),
    ("logging-template-malformed", (logging::KINDS, &[FactKind::Type], logging::template_malformed)),
    ("format-argument-count-mismatch", (logging::KINDS, &[FactKind::Type], logging::argument_count)),
    ("when-all-or-wait-all-single-task", (tasks::KINDS, &[FactKind::Type], tasks::single_task)),
    ("configure-await-suppress-throwing-on-task-result", (tasks::KINDS, &[FactKind::Type], tasks::suppress_throwing_on_result)),
    ("stream-read-result-ignored", (streams::KINDS, &[FactKind::Type], streams::read_ignored)),
    ("end-of-stream-in-async-method", (streams::KINDS, &[FactKind::Type], streams::end_of_stream_in_async)),
    ("span-compared-to-null", (spans::KINDS, &[FactKind::Type], spans::compared_to_null)),
    ("span-clear-instead-of-fill", (spans::KINDS, &[FactKind::Type], spans::fill_with_zero)),
    ("has-flag-wrong-enum-argument", (has_flag::KINDS, &[FactKind::Type], has_flag::find)),
    ("xml-schema-added-by-url", (&["primary_expression", "argument_value"], &[FactKind::Type], xml_schema_by_url::find)),
    ("string-builder-typed-overload", (strings::KINDS, &[FactKind::Type], strings::builder_typed_overload)),
    ("span-based-string-concat", (strings::KINDS, &[FactKind::Type], strings::span_concat)),
    ("reference-equals-on-value-type", (value_types::KINDS, &[FactKind::Type, FactKind::Shape], value_types::reference_equals)),
    ("throw-if-null-value-type-argument", (value_types::KINDS, &[FactKind::Type, FactKind::Shape], value_types::throw_if_null)),
    ("block-copy-count-in-elements", (value_types::KINDS, &[FactKind::Type], value_types::block_copy_count)),
    ("linq-call-replaceable-by-property", (linq::KINDS, &[FactKind::Type], linq::property_instead_of_linq)),
    ("immutable-collection-converted-again", (linq::KINDS, &[FactKind::Type], linq::immutable_converted_again)),
    ("as-parallel-in-foreach", (linq::KINDS, &[FactKind::Type], linq::as_parallel_in_foreach)),
    ("dictionary-try-get-value-preferred", (linq::KINDS, &[FactKind::Type], linq::contains_key_then_read)),
    ("stream-memory-overload-missing", (memory::KINDS, &[FactKind::Type, FactKind::Members], memory::find)),
    ("invalid-format-string", (format_string::KINDS, &[FactKind::Type], format_string::find)),
    ("switch-missing-enum-cases", (switch_enum::KINDS, &[FactKind::Type, FactKind::Shape, FactKind::Members], switch_enum::find)),
    ("range-operator-preferred", (range_operator::KINDS, &[FactKind::Type], range_operator::find)),
    ("system-threading-lock-preferred", (lock_object::KINDS, &[FactKind::Type], lock_object::find)),
    ("hash-code-combine-preferred", (hash_code::KINDS, &[FactKind::Type], hash_code::find)),
    ("collection-expression-preferred", (collection_expression::KINDS, &[FactKind::Type, FactKind::Call], collection_expression::find)),
    ("member-access-this-qualification", (this_qualification::KINDS, &[FactKind::Type, FactKind::Call], this_qualification::find)),
    ("certificate-added-to-root-store", (&["primary_expression", "simple_name", "object_creation_expression"], &[FactKind::Type], root_store_add::find)),
    ("certificate-flows-to-root-store", (&["primary_expression", "simple_name", "object_creation_expression"], &[FactKind::Type], root_store_add::find_through_local)),
    ("archive-entry-path-traversal", (archive_entry::KINDS, &[FactKind::Type], archive_entry::find)),
    ("kdf-iteration-count-from-flow", (kdf_iterations::KINDS, &[FactKind::Type], kdf_iterations::find)),
    ("unsafe-dataset-in-deserialized-graph", (dataset_graph::KINDS, &[FactKind::Type, FactKind::Members], dataset_graph::find)),
    ("parameter-name-differs-from-base", (&["class_declaration"], &[FactKind::Members], parameter_names::find)),
    ("excessive-inheritance-depth", (&["class_declaration"], &[FactKind::Members], hierarchy::excessive_depth)),
    ("exception-type-not-public", (&["class_declaration"], &[FactKind::Members], hierarchy::exception_not_public)),
    ("discouraged-base-type", (&["class_declaration"], &[FactKind::Members], hierarchy::discouraged_base)),
    ("exception-standard-constructors-missing", (&["class_declaration"], &[FactKind::Members], exception_constructors::find)),
    ("comparable-operators-missing", (&["class_declaration", "struct_declaration"], &[FactKind::Shape, FactKind::Members], interfaces::comparable_operators_missing)),
    ("non-generic-collection-type", (&["class_declaration", "struct_declaration"], &[FactKind::Members], interfaces::non_generic_collection)),
    ("unsafe-dataset-in-serializable-type", (serialized::KINDS, &[FactKind::Members], dataset_member::find)),
    ("serialized-type-with-pointer-field", (serialized::KINDS, &[FactKind::Members], pointer_field::find)),
    ("insecure-xml-processing", (&["class_declaration"], &[FactKind::Members], xml_derived_default::find)),
    ("xml-parsed-without-xml-reader", (xml_without_reader::KINDS, &[FactKind::Type], xml_without_reader::find)),
    ("disposable-field-owner-not-disposable", (disposal::KINDS, &[FactKind::Members, FactKind::Type], disposal::owner_not_disposable)),
    ("disposable-field-not-disposed", (disposal::KINDS, &[FactKind::Members, FactKind::Type], disposal::field_not_disposed)),
    ("disposable-type-without-finalizer", (disposal::KINDS, &[FactKind::Members, FactKind::Type], disposal::without_finalizer)),
    ("dispose-pattern-incomplete", (&["class_declaration"], &[FactKind::Shape], disposal::pattern_incomplete)),
    ("base-class-method-hidden", (&["class_declaration"], &[FactKind::Members], hidden_method::find)),
    ("public-type-could-be-internal", (visible_api::PUBLIC_KINDS, &[FactKind::Members, FactKind::Shape], visible_api::public_in_executable)),
    ("reference-parameter-on-visible-method", (visible_api::REFERENCE_KINDS, &[FactKind::Type, FactKind::Members], visible_api::reference_parameter)),
    ("dispose-without-suppress-finalize", (disposal::KINDS, &[FactKind::Members, FactKind::Type], disposal::without_suppress_finalize)),
    ("generic-list-exposed", (exposed_list::KINDS, &[FactKind::Members, FactKind::Type], exposed_list::find)),
    ("sync-call-in-async-method", (sync_in_async::KINDS, &[FactKind::Type], sync_in_async::find)),
    ("cast-or-of-type-incompatible", (element_cast::KINDS, &[FactKind::Type], element_cast::find)),
    ("non-generic-event-handler-delegate", (event_handler::KINDS, &[FactKind::Members, FactKind::Type], event_handler::find)),
    ("max-response-headers-length", (response_headers::KINDS, &[FactKind::Type, FactKind::Constant], response_headers::find)),
    ("static-local-function", (static_function::KINDS, &[FactKind::Members], static_function::local_functions)),
    ("static-anonymous-function", (static_function::KINDS, &[FactKind::Members], static_function::anonymous_functions)),
    ("implicitly-typed-lambda", (lambda_types::KINDS, &[FactKind::Type], lambda_types::find)),
    ("linq-type-check-and-cast", (linq_cast::KINDS, &[FactKind::Type], linq_cast::find)),
    ("collection-initializer-preferred", (collection_initializer::KINDS, &[FactKind::Type], collection_initializer::find)),
    ("struct-or-member-could-be-readonly", (readonly_struct::KINDS, &[FactKind::Members], readonly_struct::find)),
    ("unused-expression-value", (unused_value::KINDS, &[FactKind::Type, FactKind::Call], unused_value::find)),
    ("exception-in-unexpected-member", (exceptions::KINDS, &[FactKind::Type, FactKind::Members], exceptions::find)),
    ("contains-call-redundant-for-sets", (sets::KINDS, &[FactKind::Type], sets::find)),
    ("path-combine-overload-preferred", (paths::KINDS, &[FactKind::Type, FactKind::Call], paths::find)),
    ("json-element-parse-preferred", (json_parse::KINDS, &[FactKind::Type, FactKind::Call], json_parse::find)),
    ("regex-is-match-before-match", (regex_calls::KINDS, &[FactKind::Type, FactKind::Call], regex_calls::find)),
    ("cancellation-token-not-forwarded", (cancellation::KINDS, &[FactKind::Type, FactKind::Call], cancellation::find)),
    ("range-indexer-instead-of-as-span", (range_indexer::KINDS, &[FactKind::Type, FactKind::Call], range_indexer::find)),
    ("dangerous-call-in-deserialization-callback", (callback_calls::KINDS, &[FactKind::Members, FactKind::Call], callback_calls::find)),
    ("xml-validating-reader-without-xml-reader", (validating_reader::KINDS, &[FactKind::Type], validating_reader::find)),
    ("reference-cycle-in-deserialized-graph", (serialized::KINDS, &[FactKind::Members], reference_cycle::find)),
    ("collection-expression-other", (collection_other::KINDS, &[FactKind::Type], collection_other::find)),
    ("simple-property-accessor", (property_accessor::KINDS, &[FactKind::Members], property_accessor::find)),
    ("hidden-explicit-cast", (foreach_cast::KINDS, &[FactKind::Type], foreach_cast::find)),
    ("labeled-jump-statement", (labeled_jump::KINDS, &[FactKind::Members], labeled_jump::find)),
    ("internal-type-not-sealed", (reach::KINDS, &[FactKind::Members], reach::not_sealed)),
    ("uninstantiated-internal-class", (reach::KINDS, &[FactKind::Members], reach::uninstantiated)),
    ("type-name-matches-namespace", (reach::KINDS, &[FactKind::Members], reach::named_like_namespace)),
    ("disposable-lost-before-dispose", (disposal_flow::KINDS, &[FactKind::Type, FactKind::Members], disposal_flow::lost_before_dispose)),
    ("disposable-passed-to-unawaited-task", (disposal_flow::KINDS, &[FactKind::Type, FactKind::Call], disposal_flow::passed_to_unawaited_task)),
    ("multiple-enumeration", (enumeration::KINDS, &[FactKind::Type, FactKind::Call], enumeration::find)),
    ("dead-conditional-code", (dead_condition::KINDS, &[FactKind::Type], dead_condition::find)),
    ("concrete-type-preferred", (concrete_type::KINDS, &[FactKind::Type, FactKind::Shape, FactKind::Members], concrete_type::find)),
    ("value-task-misuse", (value_task::KINDS, &[FactKind::Type, FactKind::Call], value_task::find)),
    ("task-delay-not-cancelled-after-when-any", (when_any::KINDS, &[FactKind::Type], when_any::find)),
    ("collection-expression-builder", (collection_builder::KINDS, &[FactKind::Type, FactKind::Call], collection_builder::find)),
    ("dataset-read-xml-in-generated-class", (dataset_generated::KINDS, &[FactKind::Type], dataset_generated::find)),
    ("non-serializable-field", (non_serializable::KINDS, &[FactKind::Members, FactKind::Type], non_serializable::find)),
    ("hidden-explicit-cast-in-source", (cast_through_conversion::KINDS, &[FactKind::Type], cast_through_conversion::find)),
    ("attribute-string-literal-unparsable", (attribute_literal::KINDS, &[FactKind::Type], attribute_literal::find)),
    ("composite-format-preferred", (composite_format::KINDS, &[FactKind::Type, FactKind::Call], composite_format::find)),
    ("constant-expected-attribute-misuse", (constant_expected::KINDS, &[FactKind::Type, FactKind::Shape, FactKind::Call, FactKind::Constant], constant_expected::find)),
    ("count-async-instead-of-any-async", (count_async::KINDS, &[FactKind::Type, FactKind::Call], count_async::find)),
    ("cross-platform-intrinsics-preferred", (intrinsics::KINDS, &[FactKind::Type, FactKind::Call], intrinsics::find)),
    ("dynamic-interface-castable-implementation", (castable::KINDS, &[FactKind::Members], castable::find)),
    ("expensive-logging-argument", (logging_cost::KINDS, &[FactKind::Type], logging_cost::find)),
    ("generic-math-interface-implementation", (generic_math::KINDS, &[FactKind::Shape], generic_math::find)),
    ("int-ptr-operator-behavior-change", (int_ptr::KINDS, &[FactKind::Type], int_ptr::find)),
    ("memory-manager-finalizer", (memory_manager::KINDS, &[FactKind::Members], memory_manager::find)),
    ("search-values-not-cached", (search_values::KINDS, &[FactKind::Type], search_values::find)),
    ("span-instead-of-readonly-span", (readonly_span::KINDS, &[FactKind::Type, FactKind::Members], readonly_span::find)),
    ("redundant-boolean-comparison", (boolean_comparison::KINDS, &[FactKind::Type], boolean_comparison::find)),
    ("single-character-string-argument", (single_character::KINDS, &[FactKind::Type], single_character::find)),
    ("redundant-lambda", (redundant_lambda::KINDS, &[FactKind::Type, FactKind::Call, FactKind::Members], redundant_lambda::find)),
    ("settable-collection-property", (settable_collection::KINDS, &[FactKind::Type, FactKind::Members], settable_collection::find)),
    ("dictionary-keys-contains", (dictionary_keys::KINDS, &[FactKind::Type, FactKind::Members], dictionary_keys::find)),
    ("string-search-without-comparison", (string_search::KINDS, &[FactKind::Type], string_search::without_comparison)),
    ("index-of-contains-comparison", (string_search::KINDS, &[FactKind::Type], string_search::index_of_contains)),
    ("string-comparison-kind", (string_comparison::KINDS, &[FactKind::Type, FactKind::Call], string_comparison::find)),
    ("uri-argument-passed-as-string", (uri_argument::KINDS, &[FactKind::Type, FactKind::Call], uri_argument::find)),
    ("account-shared-access-signature", (storage_sas::KINDS, &[FactKind::Type], storage_sas::account_signature)),
    ("shared-access-signature-without-policy", (storage_sas::KINDS, &[FactKind::Type, FactKind::Call], storage_sas::without_policy)),
    ("action-missing-antiforgery", (mvc::KINDS, &[FactKind::Members], mvc::missing_antiforgery)),
    ("action-missing-http-verb", (mvc::KINDS, &[FactKind::Members], mvc::missing_verb)),
    ("encryptor-iv-mismatch", (encryptor_iv::KINDS, &[FactKind::Type, FactKind::Call], encryptor_iv::find)),
    ("view-state-user-key-missing", (view_state_key::KINDS, &[FactKind::Members], view_state_key::find)),
    ("xml-schema-read-without-xml-reader", (xml_schema_read::KINDS, &[FactKind::Type, FactKind::Call], xml_schema_read::find)),
    ("sealed-method-for-private-interface", (&["class_declaration"], &[FactKind::Members], private_interface::find)),
    ("null-guard-throw-helper", (&["operator_expression"], &[FactKind::Call], null_guard::find)),
    ("primary-constructor-preferred", (&[], &[FactKind::Type], primary_constructor::find)),
    ("unbound-generic-in-nameof", (&[], &[FactKind::Type], unbound_nameof::find)),
];

/// The check of the rule called `name`, reporting `message`.
#[must_use]
pub fn typed(name: &str, message: String) -> Option<Box<dyn RuleCheck>> {
    match name {
        "redundant-nullable-directive" | "unnecessary-nullable-directive" => return Some(Box::new(nullable_directive::NullableDirective { message, unnecessary: name == "unnecessary-nullable-directive" })),
        "assembly-attribute-missing" => return Some(Box::new(assembly_attributes::AssemblyAttributes { message })),
        "public-argument-not-validated" => return Some(Box::new(argument_null::ArgumentNull { message })),
        "namespace-does-not-match-folder" => return Some(Box::new(namespace_folder::NamespaceFolder { message })),
        _ => {}
    }
    if let Some(which) = file_directive_rule(name) {
        return Some(Box::new(file_directive::FileDirective { message, which }));
    }
    let (_, (kinds, facts, find)) = RULES.iter().find(|(rule, _)| *rule == name)?;
    Some(Box::new(Typed { message, kinds, facts, find: *find }))
}

fn file_directive_rule(name: &str) -> Option<file_directive::Directive> {
    match name {
        "file-program-directive-whitespace" => Some(file_directive::Directive::Whitespace),
        "file-program-shebang-missing" => Some(file_directive::Directive::Shebang),
        _ => None,
    }
}
