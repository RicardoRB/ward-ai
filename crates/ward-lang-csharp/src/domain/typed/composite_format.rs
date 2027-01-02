//! `composite-format-preferred`: `string.Format` or `StringBuilder.AppendFormat` given a
//! `static readonly string` field of the enclosing types as its format string, in a project that
//! targets .NET 8 or later. Such a format is parsed on every call; a `CompositeFormat` parses it
//! once. The call is `string.Format` named by the type or `AppendFormat` on a known `StringBuilder`,
//! with the format first or after a format provider and at least one value after it. The field
//! must be declared in the same file, as a `string`.

use super::project::NET_8;
use super::framework::targets_net;
use super::library::{FACT_KINDS, MemberCall, core, is_type, member_calls, type_of};
use super::tree::{TypeDecl, type_declarations};
use crate::domain::syntax::{child, children, contains, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("composite-format-preferred", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const BUILDER: &str = "System.Text.StringBuilder";
const PROVIDERS: [&str; 4] = ["System.IFormatProvider", "System.Globalization.CultureInfo", "System.Globalization.NumberFormatInfo", "System.Globalization.DateTimeFormatInfo"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    if !targets_net(types, NET_8) {
        return Vec::new();
    }
    let declarations = type_declarations(root);
    member_calls(root).into_iter().filter(|call| formats_with_cached_string(call, types, &declarations)).map(|call| call.node.span).collect()
}

fn formats_with_cached_string(call: &MemberCall<'_>, types: &UnitTypeFacts, declarations: &[TypeDecl<'_>]) -> bool {
    if !formats(call, types) {
        return false;
    }
    let at = usize::from(call.args.first().is_some_and(|first| provider(first, types)));
    call.args.len() > at + 1 && call.args.get(at).and_then(|format| static_field_name(format)).is_some_and(|field| declares_static_readonly(declarations, call.node, &field))
}

/// Whether the call is `string.Format` named by the type, or `AppendFormat` on a known `StringBuilder`.
fn formats(call: &MemberCall<'_>, types: &UnitTypeFacts) -> bool {
    match call.name.as_str() {
        "Format" => matches!(text(call.receiver).as_str(), "string" | "String" | "System.String"),
        "AppendFormat" => is_type(type_of(types, call.receiver), BUILDER),
        _ => false,
    }
}

/// Whether the first argument is a format provider, by its type or by how it is written.
fn provider(arg: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    if let Some(ty) = type_of(types, arg) {
        return PROVIDERS.contains(&ty.name.as_str());
    }
    let written = text(core(arg));
    ["InvariantCulture", "CurrentCulture", "provider", "formatProvider", "culture"].iter().any(|word| written.ends_with(word))
}

fn static_field_name(arg: &SyntaxNode) -> Option<String> {
    let inner = core(arg);
    (inner.kind == "simple_name").then(|| name_text(inner))
}

/// Whether a type that holds `call` declares `static readonly string <field>`.
fn declares_static_readonly(declarations: &[TypeDecl<'_>], call: &SyntaxNode, field: &str) -> bool {
    declarations.iter().filter(|d| contains(&d.node.span, &call.span)).any(|d| {
        d.members.iter().filter(|m| m.mods.contains("static") && m.mods.contains("readonly") && m.body.kind == "field_declaration").any(|m| is_string_field(m.body, field))
    })
}

fn is_string_field(body: &SyntaxNode, field: &str) -> bool {
    let named = child(body, "variable_declarators").is_some_and(|list| children(list, "variable_declarator").any(|d| name_text(d) == field));
    named && child(body, "type_").is_some_and(|ty| matches!(text(ty).as_str(), "string" | "String" | "System.String"))
}
