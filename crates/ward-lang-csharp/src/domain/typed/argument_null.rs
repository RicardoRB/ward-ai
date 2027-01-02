//! `public-argument-not-validated`: a parameter of reference type of a public or protected method
//! of a visible type that the body dereferences (`p.Member`, `p[i]`, `foreach (... in p)`) before
//! anything else mentions it. A null check, a guard call or any other use first makes the rule
//! silent, and so does an assignment to the parameter. The rule needs a project that does not use
//! nullable annotations, since there the compiler tracks nulls instead: the project writes no
//! nullable context or disables it, and the file has no `#nullable` line. The type of the
//! parameter must be known and be a class, an interface, a delegate or an array.

use super::body_locals::{Owner, Role, Use, scopes_of, variables};
use super::tree::{TypeDecl, type_declarations};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::UnitScopes;
use ward_analysis_api::domain::types::{FactKind, TypeKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};
use super::Own;

/// The rules of this module that build their own check, by name.
pub(super) const OWN_RULES: &[(&str, Own)] = &[
    ("public-argument-not-validated", |message| Box::new(ArgumentNull { message })),
];

const KINDS: &[&str] = &["type_", "parameter"];

/// The check, reporting `message` at the first dereference of each parameter.
pub(super) struct ArgumentNull {
    pub message: String,
}

impl RuleCheck for ArgumentNull {
    /// Without type facts nothing is decided.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(KINDS, &[FactKind::Type, FactKind::Shape])
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let annotated = !types.project().is_some_and(|p| matches!(p.nullable.as_deref(), None | Some("disable"))) || unit.text().contains("#nullable");
        if annotated {
            return Vec::new();
        }
        let scopes = scopes_of(root);
        let mut spans: Vec<Span> = type_declarations(root).iter().filter(|d| d.externally_visible).flat_map(|d| unvalidated(d, &scopes, types)).collect();
        spans.sort_by_key(|s| (s.start_line(), s.start_column()));
        spans.into_iter().map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
}

fn unvalidated(decl: &TypeDecl<'_>, scopes: &UnitScopes, types: &UnitTypeFacts) -> Vec<Span> {
    let visible = matches!(decl.node.kind.as_str(), "class_declaration" | "struct_declaration" | "record_declaration");
    let methods = decl.members.iter().filter(|m| matches!(m.body.kind.as_str(), "method_declaration" | "constructor_declaration") && (m.mods.contains("public") || m.mods.contains("protected")));
    let bodies = methods.filter(|m| visible && !m.mods.contains("abstract") && !m.mods.contains("extern"));
    bodies.flat_map(|m| first_dereferences(m.body, scopes, types)).collect()
}

fn first_dereferences(method: &SyntaxNode, scopes: &UnitScopes, types: &UnitTypeFacts) -> Vec<Span> {
    let parameters = variables(method, scopes).into_iter().filter(|v| v.owner == Owner::Parameter);
    let checked = parameters.filter(|v| !v.writes() && v.written.is_some_and(|w| reference_type(w, types)));
    checked.filter_map(|v| v.uses.first().filter(|u| dereferences(u)).map(|u| u.top.span)).collect()
}

/// Whether the type written in `node` is known to be a reference type.
fn reference_type(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.type_of(&node.span).is_some_and(|t| t.array_depth > 0 || (!t.primitive && types.shape_of(&node.span).is_some_and(|s| matches!(s.kind, TypeKind::Class | TypeKind::Interface | TypeKind::Delegate))))
}

/// Whether the use reads a member or an element of the value, outside a lambda.
fn dereferences(use_: &Use<'_>) -> bool {
    let accessed = use_.parent.children.get(1).map(text);
    !use_.captured && (use_.role == Role::Foreach || (use_.role == Role::Receiver && matches!(accessed.as_deref(), Some("." | "["))))
}
