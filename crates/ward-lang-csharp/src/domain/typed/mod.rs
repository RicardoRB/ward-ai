//! The C# checks that decide on the type facts of the project: the declared types, their members
//! and the calls that resolve to one method. A fact that is unknown makes the check report
//! nothing. A rule body names one with `check = "csharp-typed"` and `rule = "<name>"`.

mod case_only;
mod could_be_static;
mod disposal;
mod exceptions;
mod equatable;
mod exception_constructors;
mod explicit_interface;
mod has_flag;
mod hidden_method;
mod hierarchy;
mod incorrect_suffix;
mod interfaces;
mod library;
mod logging;
mod operator_alternate;
mod overridable_call;
mod parameter_names;
mod property_get_method;
mod root_store_add;
mod should_be_property;
mod spans;
mod streams;
mod tasks;
mod tree;
mod unused_field;
mod value_types;
mod visible_api;
mod xml_schema_by_url;

pub(crate) use tree::{DEFERRED, Member, TypeDecl, type_declarations};
pub(crate) use case_only::identifiers_differ_by_case_only;
pub(crate) use unused_field::{count, mentions, private_field_never_used};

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
        let mut spans = (self.find)(root, types);
        spans.sort_by_key(|span| (span.start_line(), span.start_column()));
        spans.dedup();
        spans.into_iter().map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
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
    ("certificate-added-to-root-store", (&["primary_expression", "simple_name", "object_creation_expression"], &[FactKind::Type], root_store_add::find)),
    ("reference-equals-on-value-type", (value_types::KINDS, &[FactKind::Type, FactKind::Call, FactKind::Shape], value_types::reference_equals)),
    ("throw-if-null-value-type-argument", (value_types::KINDS, &[FactKind::Type, FactKind::Call, FactKind::Shape], value_types::throw_if_null)),
    ("parameter-name-differs-from-base", (&["class_declaration"], &[FactKind::Members], parameter_names::find)),
    ("excessive-inheritance-depth", (&["class_declaration"], &[FactKind::Members], hierarchy::excessive_depth)),
    ("exception-type-not-public", (&["class_declaration"], &[FactKind::Members], hierarchy::exception_not_public)),
    ("discouraged-base-type", (&["class_declaration"], &[FactKind::Members], hierarchy::discouraged_base)),
    ("exception-standard-constructors-missing", (&["class_declaration"], &[FactKind::Members], exception_constructors::find)),
    ("comparable-operators-missing", (&["class_declaration", "struct_declaration"], &[FactKind::Shape, FactKind::Members], interfaces::comparable_operators_missing)),
    ("non-generic-collection-type", (&["class_declaration", "struct_declaration"], &[FactKind::Members], interfaces::non_generic_collection)),
    ("disposable-field-owner-not-disposable", (disposal::KINDS, &[FactKind::Members, FactKind::Type], disposal::owner_not_disposable)),
    ("disposable-field-not-disposed", (disposal::KINDS, &[FactKind::Members, FactKind::Type], disposal::field_not_disposed)),
    ("disposable-type-without-finalizer", (disposal::KINDS, &[FactKind::Members, FactKind::Type], disposal::without_finalizer)),
    ("dispose-pattern-incomplete", (&["class_declaration"], &[FactKind::Shape], disposal::pattern_incomplete)),
    ("base-class-method-hidden", (&["class_declaration"], &[FactKind::Members], hidden_method::find)),
    ("public-type-could-be-internal", (visible_api::PUBLIC_KINDS, &[FactKind::Members, FactKind::Shape], visible_api::public_in_executable)),
    ("reference-parameter-on-visible-method", (visible_api::REFERENCE_KINDS, &[FactKind::Type, FactKind::Members], visible_api::reference_parameter)),
    ("exception-in-unexpected-member", (exceptions::KINDS, &[FactKind::Type, FactKind::Members], exceptions::find)),
];

/// The check of the rule called `name`, reporting `message`.
#[must_use]
pub fn typed(name: &str, message: String) -> Option<Box<dyn RuleCheck>> {
    let (_, (kinds, facts, find)) = RULES.iter().find(|(rule, _)| *rule == name)?;
    Some(Box::new(Typed { message, kinds, facts, find: *find }))
}
