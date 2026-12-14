//! The C# checks that the shape language cannot state: they compare a declaration with its
//! documentation or with the declarations before it. A rule body names one with
//! `check = "csharp-scan"` and `rule = "<name>"`.

use super::documentation::{Locator, locator};
use super::{modern, ordering};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// A check made of one message and one locator.
struct Scan {
    message: String,
    locate: Locator,
}

impl RuleCheck for Scan {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.locate)(root, unit.path()).into_iter().map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
}

fn on_tree(scan: fn(&SyntaxNode) -> Vec<Span>) -> Option<Locator> {
    Some(Box::new(move |root, _| scan(root)))
}

/// The locator of the rule called `name`, or `None` when the module has no such rule.
fn named(name: &str) -> Option<Locator> {
    match name {
        "member-access-order" => on_tree(ordering::member_access_order),
        "static-member-order" => on_tree(ordering::static_member_order),
        "readonly-field-order" => on_tree(ordering::readonly_field_order),
        "system-using-first" => on_tree(ordering::system_using_after_other),
        "using-namespace-alphabetical" => on_tree(ordering::using_namespace_order),
        "using-alias-alphabetical" => on_tree(ordering::using_alias_order),
        "using-static-alphabetical" => on_tree(ordering::using_static_order),
        "alias-using-last" => on_tree(ordering::alias_using_before_others),
        "static-using-before-namespace" => on_tree(ordering::static_using_before_namespace),
        "block-header-comment" => on_tree(ordering::block_header_comment),
        "multiline-trailing-comma" => on_tree(ordering::missing_trailing_comma),
        "object-initializer" => on_tree(modern::object_initializer),
        "inline-out-variable" => on_tree(modern::inline_out_variable),
        "identifiers-differ-by-case-only" => on_tree(super::typed::identifiers_differ_by_case_only),
        "private-field-never-used" => on_tree(super::typed::private_field_never_used),
        "identifier-matches-keyword" => on_tree(super::idioms::identifier_matches_keyword),
        "string-builder-parameter-in-native-call" => on_tree(super::idioms::string_builder_parameter_in_native_call),
        "async-method-without-await" => on_tree(super::idioms::async_method_without_await),
        "coalesce-null-check-statement" => on_tree(super::idioms::coalesce_null_check_statement),
        "pattern-matching-over-as-or-is-check" => on_tree(super::idioms::pattern_matching_over_as_or_is_check),
        "primary-constructor-preferred" => on_tree(super::idioms::primary_constructor_preferred),
        "local-function-instead-of-lambda" => on_tree(super::idioms::local_function_instead_of_lambda),
        "top-level-statements-preferred" => on_tree(super::idioms::top_level_statements_preferred),
        "field-could-be-readonly" => on_tree(super::idioms::field_could_be_readonly),
        "auto-property-preferred" => on_tree(super::idioms::auto_property_preferred),
        other => locator(other),
    }
}

/// The check of the rule called `name`, reporting `message`.
#[must_use]
pub fn scan(name: &str, message: String) -> Option<Box<dyn RuleCheck>> {
    named(name).map(|locate| Box::new(Scan { message, locate }) as Box<dyn RuleCheck>)
}
