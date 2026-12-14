//! The C# checks that decide on the type facts of the project: the declared types, their members
//! and the calls that resolve to one method. A fact that is unknown makes the check report
//! nothing. A rule body names one with `check = "csharp-typed"` and `rule = "<name>"`.

mod case_only;
mod could_be_static;
mod equatable;
mod explicit_interface;
mod incorrect_suffix;
mod operator_alternate;
mod overridable_call;
mod property_get_method;
mod root_store_add;
mod should_be_property;
mod tree;
mod unused_field;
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

/// The check of the rule called `name`, reporting `message`.
#[must_use]
pub fn typed(name: &str, message: String) -> Option<Box<dyn RuleCheck>> {
    let (kinds, facts, find): (&'static [&'static str], &'static [FactKind], Find) = match name {
        "overridable-call-in-constructor" => (&["class_declaration", "primary_expression"], &[FactKind::Members, FactKind::Call], overridable_call::find),
        "explicit-interface-without-visible-alternative" => (&["class_declaration"], &[FactKind::Members], explicit_interface::find),
        "equatable-and-equals-mismatch" => (&["class_declaration", "struct_declaration"], &[FactKind::Shape, FactKind::Members], equatable::find),
        "operator-overload-without-named-alternate" => (&["class_declaration", "struct_declaration"], &[FactKind::Members], operator_alternate::find),
        "property-name-matches-get-method" => (&["class_declaration", "struct_declaration"], &[FactKind::Members], property_get_method::find),
        "member-could-be-static" => (&["class_declaration"], &[FactKind::Members], could_be_static::find),
        "method-should-be-property" => (&["class_declaration", "struct_declaration"], &[FactKind::Members], should_be_property::find),
        "identifier-incorrect-suffix" => (&["class_declaration", "struct_declaration", "interface_declaration", "enum_declaration", "record_declaration", "delegate_declaration"], &[FactKind::Members], incorrect_suffix::find),
        "xml-schema-added-by-url" => (&["primary_expression", "argument_value"], &[FactKind::Type], xml_schema_by_url::find),
        "certificate-added-to-root-store" => (&["primary_expression", "simple_name", "object_creation_expression"], &[FactKind::Type], root_store_add::find),
        _ => return None,
    };
    Some(Box::new(Typed { message, kinds, facts, find }))
}
