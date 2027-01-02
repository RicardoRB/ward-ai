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
pub(crate) use unused_field::{Uses, classes_and_structs};

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

use crate::domain::syntax::TreeScan;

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

/// The builder of a check that is more than a finder.
type Own = fn(String) -> Box<dyn RuleCheck>;

/// The typed rules, one table for each module that holds rules.
const RULES: &[&[(&str, Entry)]] = &[
    archive_entry::RULES,
    attribute_literal::RULES,
    boolean_comparison::RULES,
    callback_calls::RULES,
    cancellation::RULES,
    cast_through_conversion::RULES,
    castable::RULES,
    collection_builder::RULES,
    collection_expression::RULES,
    collection_initializer::RULES,
    collection_other::RULES,
    composite_format::RULES,
    concrete_type::RULES,
    constant_expected::RULES,
    could_be_static::RULES,
    count_async::RULES,
    dataset_generated::RULES,
    dataset_graph::RULES,
    dataset_member::RULES,
    dead_condition::RULES,
    dictionary_keys::RULES,
    disposal::RULES,
    disposal_flow::RULES,
    element_cast::RULES,
    encryptor_iv::RULES,
    enumeration::RULES,
    equatable::RULES,
    event_handler::RULES,
    exception_constructors::RULES,
    exceptions::RULES,
    explicit_interface::RULES,
    exposed_list::RULES,
    foreach_cast::RULES,
    format_string::RULES,
    generic_math::RULES,
    has_flag::RULES,
    hash_code::RULES,
    hidden_method::RULES,
    hierarchy::RULES,
    incorrect_suffix::RULES,
    int_ptr::RULES,
    interfaces::RULES,
    intrinsics::RULES,
    json_parse::RULES,
    kdf_iterations::RULES,
    labeled_jump::RULES,
    lambda_types::RULES,
    linq::RULES,
    linq_cast::RULES,
    lock_object::RULES,
    logging::RULES,
    logging_cost::RULES,
    memory::RULES,
    memory_manager::RULES,
    mvc::RULES,
    non_serializable::RULES,
    null_guard::RULES,
    operator_alternate::RULES,
    overridable_call::RULES,
    parameter_names::RULES,
    paths::RULES,
    pointer_field::RULES,
    primary_constructor::RULES,
    private_interface::RULES,
    property_accessor::RULES,
    property_get_method::RULES,
    range_indexer::RULES,
    range_operator::RULES,
    reach::RULES,
    readonly_span::RULES,
    readonly_struct::RULES,
    redundant_lambda::RULES,
    reference_cycle::RULES,
    regex_calls::RULES,
    response_headers::RULES,
    root_store_add::RULES,
    search_values::RULES,
    sets::RULES,
    settable_collection::RULES,
    should_be_property::RULES,
    single_character::RULES,
    spans::RULES,
    static_function::RULES,
    storage_sas::RULES,
    streams::RULES,
    string_comparison::RULES,
    string_search::RULES,
    strings::RULES,
    switch_enum::RULES,
    sync_in_async::RULES,
    tasks::RULES,
    this_qualification::RULES,
    unbound_nameof::RULES,
    unused_value::RULES,
    uri_argument::RULES,
    validating_reader::RULES,
    value_task::RULES,
    value_types::RULES,
    view_state_key::RULES,
    visible_api::RULES,
    when_any::RULES,
    xml_derived_default::RULES,
    xml_schema_by_url::RULES,
    xml_schema_read::RULES,
    xml_without_reader::RULES,
];

/// The rules that build their own check, one table for each module.
const OWN_RULES: &[&[(&str, Own)]] = &[
    argument_null::OWN_RULES,
    assembly_attributes::OWN_RULES,
    file_directive::OWN_RULES,
    namespace_folder::OWN_RULES,
    nullable_directive::OWN_RULES,
];

/// The tree scans of the modules here (the rules of `csharp-scan`), one table for each.
pub(super) const SCAN_GROUPS: &[&[(&str, TreeScan)]] = &[
    case_only::SCANS,
    metrics::SCANS,
    serialization::SCANS,
    suppress_message::SCANS,
    token_order::SCANS,
    tuple_names::SCANS,
    unused_field::SCANS,
];

/// The check of the rule called `name`, reporting `message`.
#[must_use]
pub fn typed(name: &str, message: String) -> Option<Box<dyn RuleCheck>> {
    if let Some((_, build)) = OWN_RULES.iter().copied().flatten().find(|(rule, _)| *rule == name) {
        return Some(build(message));
    }
    let (_, (kinds, facts, find)) = RULES.iter().copied().flatten().find(|(rule, _)| *rule == name)?;
    Some(Box::new(Typed { message, kinds, facts, find: *find }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_modules_hold_a_typed_rule_of_one_name() {
        let mut names: Vec<&str> = RULES.iter().copied().flatten().map(|(name, _)| *name).chain(OWN_RULES.iter().copied().flatten().map(|(name, _)| *name)).collect();
        names.sort_unstable();
        let twice: Vec<&&str> = names.windows(2).filter(|pair| pair[0] == pair[1]).map(|pair| &pair[0]).collect();
        assert!(twice.is_empty(), "{twice:?}");
    }
}
