//! The C# checks that the shape language cannot state: they compare a declaration with its
//! documentation or with the declarations before it. A rule body names one with
//! `check = "csharp-scan"` and `rule = "<name>"`.

use super::documentation::{Locator, locator};
use super::{design, modern, names, ordering, style};
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// A check made of one message and one locator.
struct Scan {
    message: String,
    certainty: Certainty,
    locate: Locator,
}

impl RuleCheck for Scan {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.locate)(root, unit.path()).into_iter().map(|span| RuleMatch::at(span, self.message.clone()).with_certainty(self.certainty)).collect()
    }
}

fn on_tree(scan: TreeScan) -> Option<Locator> {
    Some(Box::new(move |root, _| scan(root)))
}

/// A scan that reads the tree alone.
type TreeScan = fn(&SyntaxNode) -> Vec<Span>;

/// The rules that read the tree alone, by name.
const TREE_SCANS: &[(&str, TreeScan)] = &[
    ("member-access-order", ordering::member_access_order),
    ("static-member-order", ordering::static_member_order),
    ("readonly-field-order", ordering::readonly_field_order),
    ("system-using-first", ordering::system_using_after_other),
    ("using-namespace-alphabetical", ordering::using_namespace_order),
    ("using-alias-alphabetical", ordering::using_alias_order),
    ("using-static-alphabetical", ordering::using_static_order),
    ("alias-using-last", ordering::alias_using_before_others),
    ("static-using-before-namespace", ordering::static_using_before_namespace),
    ("block-header-comment", ordering::block_header_comment),
    ("multiline-trailing-comma", ordering::missing_trailing_comma),
    ("object-initializer", modern::object_initializer),
    ("inline-out-variable", modern::inline_out_variable),
    ("enum-without-zero-value", design::enum_without_zero_value),
    ("enum-flags-attribute-missing", design::enum_flags_attribute_missing),
    ("enum-flags-attribute-unjustified", design::enum_flags_attribute_unjustified),
    ("enum-member-prefixed-with-type-name", design::enum_member_prefixed_with_type_name),
    ("equality-operator-on-reference-type", design::equality_operator_on_reference_type),
    ("equality-operator-missing-on-value-type", design::equality_operator_missing_on_value_type),
    ("static-holder-type-not-static", design::static_holder_type_not_static),
    ("static-field-initialized-in-static-constructor", design::static_field_initialized_in_static_constructor),
    ("attribute-argument-without-accessor", design::attribute_argument_without_accessor),
    ("indexer-argument-type", design::indexer_argument_type),
    ("method-should-be-event", design::method_should_be_event),
    ("identifier-contains-type-name", names::identifier_contains_type_name),
    ("uri-typed-as-string", names::uri_typed_as_string),
    ("modifiers-out-of-order", style::modifiers_out_of_order),
    ("throw-expression-preferred", style::throw_expression_preferred),
    ("tuple-swap-preferred", style::tuple_swap_preferred),
    ("switch-expression-preferred", style::switch_expression_preferred),
    ("property-pattern-simplifiable", style::property_pattern_simplifiable),
    ("cref-prefix-in-documentation", style::cref_prefix_in_documentation),
    ("duplicate-indexed-element-initialization", style::duplicate_indexed_element_initialization),
    ("identifiers-differ-by-case-only", super::typed::identifiers_differ_by_case_only),
    ("global-suppress-message-invalid", super::typed::invalid_global_suppression),
    ("explicit-tuple-name", super::typed::explicit_name),
    ("deconstructed-variable-declaration", super::typed::deconstructed),
    ("cancellation-token-not-last", super::typed::cancellation_token_not_last),
    ("private-field-never-used", super::typed::private_field_never_used),
    ("serialization-attribute-missing", super::typed::serializable_interface_without_attribute),
    ("excessive-class-coupling", super::typed::excessive_coupling),
    ("unmaintainable-code", super::typed::unmaintainable),
    ("identifier-matches-keyword", super::idioms::identifier_matches_keyword),
    ("string-builder-parameter-in-native-call", super::idioms::string_builder_parameter_in_native_call),
    ("async-method-without-await", super::idioms::async_method_without_await),
    ("coalesce-null-check-statement", super::idioms::coalesce_null_check_statement),
    ("pattern-matching-over-as-or-is-check", super::idioms::pattern_matching_over_as_or_is_check),
    ("primary-constructor-preferred", super::idioms::primary_constructor_preferred),
    ("local-function-instead-of-lambda", super::idioms::local_function_instead_of_lambda),
    ("top-level-statements-preferred", super::idioms::top_level_statements_preferred),
    ("field-could-be-readonly", super::idioms::field_could_be_readonly),
    ("auto-property-preferred", super::idioms::auto_property_preferred),
    ("flag-parameter-only-selects-branch", super::smells::flag_parameter_only_selects_branch),
];

/// The locator of the rule called `name`, or `None` when the module has no such rule.
fn named(name: &str) -> Option<Locator> {
    if let Some((_, scan)) = TREE_SCANS.iter().find(|(rule, _)| *rule == name) {
        return on_tree(*scan);
    }
    // The header rule of another category reuses the documentation locator.
    locator(if name == "file-header-missing" { "file-header-required" } else { name })
}

/// The check of the rule called `name`, reporting `message`.
#[must_use]
pub fn scan(name: &str, message: String, certainty: Certainty) -> Option<Box<dyn RuleCheck>> {
    named(name).map(|locate| Box::new(Scan { message, certainty, locate }) as Box<dyn RuleCheck>)
}
