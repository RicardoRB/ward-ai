//! `collection-expression-builder`: a collection that is built by a builder or by a chained call
//! that a collection expression (`[...]`) says shorter. Two shapes are found. A local that starts
//! as `ImmutableArray.CreateBuilder<T>()` (or the same of `ImmutableList`, `ImmutableHashSet`,
//! `ImmutableSortedSet`) and is only ever used by plain `Add` and `AddRange` statements that
//! follow its declaration directly and then by one `ToImmutable()` in the next statement. And a
//! variable with an explicit array or collection type whose initializer is `ToList()` or
//! `ToArray()` of an array creation with elements. The project must compile with C# 12 or later;
//! the builder shape also needs .NET 8, whose immutable collections take part in collection
//! expressions. An unknown version, runtime or type gives no finding.

use super::body_locals::{Owner, Role, Variable, methods, scopes_of, variables};
use super::collection_expression::{collection_type, declared_initializers, is_one_dimensional};
use super::library::{as_call, call_of, core, type_of};
use super::project::{CSHARP_12, NET_8, lang_major, runtime_at_least};
use crate::domain::syntax::{child, contains, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("collection-expression-builder", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = &["type_", "primary_expression"];
const NAMESPACE: &str = "System.Collections.Immutable";
const BUILDERS: [&str; 4] = ["ImmutableArray", "ImmutableList", "ImmutableHashSet", "ImmutableSortedSet"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    if lang_major(types) >= Some(CSHARP_12) {
        fluent(root, types, &mut found);
        if runtime_at_least(types, NET_8) {
            let scopes = scopes_of(root);
            for method in methods(root) {
                found.extend(variables(method, &scopes).iter().filter(|v| builder_only(v, root)).filter_map(|v| v.init).map(|init| init.span));
            }
        }
    }
    found
}

fn fluent(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if let Some((ty, initializers)) = declared_initializers(node)
        && type_of(types, ty).is_some()
        && collection_type(ty, types)
    {
        let values = initializers.into_iter().filter_map(|i| i.children.first()).map(core);
        found.extend(values.filter(|v| chained(v, types)).map(|v| v.span));
    }
    node.children.iter().for_each(|c| fluent(c, types, found));
}

/// `new[] { ... }.ToList()` or `.ToArray()` of the library, with nothing between the two.
fn chained(value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(call) = as_call(value) else { return false };
    let source = core(call.receiver);
    let literal = source.kind == "array_creation_expression" && child(source, "array_initializer").is_some() && is_one_dimensional(source);
    literal && call.args.is_empty() && matches!(call.name.as_str(), "ToList" | "ToArray") && call_of_or_unknown(types, value)
}

/// The facts do not resolve a call on an array literal, so a call they do resolve must be the library's.
/// shortcut: an extension method of the project named `ToList` on arrays would be taken for the library's; read it once the typer resolves calls on arrays.
fn call_of_or_unknown(types: &UnitTypeFacts, call: &SyntaxNode) -> bool {
    types.call_target(&call.span).is_none() || call_of(types, call, "System.Linq.Enumerable").is_some()
}

/// Whether the local is a builder of an immutable collection that is only filled and then turned into the collection.
fn builder_only(variable: &Variable<'_>, root: &SyntaxNode) -> bool {
    let Some(init) = variable.init.filter(|_| variable.owner == Owner::Local) else { return false };
    if !builder_call(init, root) || variable.uses.iter().any(|u| u.captured || u.writes() || u.role != Role::Receiver) {
        return false;
    }
    let Some(siblings) = following_statements(root, variable.ident) else { return false };
    let mut uses = variable.uses.len();
    for statement in siblings {
        match statement_use(statement, variable) {
            Some("Add" | "AddRange") => uses -= 1,
            Some("ToImmutable") => return uses == 1,
            _ => return false,
        }
    }
    false
}

/// `ImmutableArray.CreateBuilder<T>(...)` and its siblings, named by the type, with the namespace imported or written.
/// shortcut: the typer does not resolve calls with explicit type arguments, so the type is read from its name; a project type
/// of the same name in another namespace would be taken for the library's.
fn builder_call(init: &SyntaxNode, root: &SyntaxNode) -> bool {
    let Some(callee) = init.children.first().filter(|_| init.children.get(1).is_some_and(|open| text(open) == "(")) else { return false };
    let [receiver, dot, name, arguments] = callee.children.as_slice() else { return false };
    if text(dot) != "." || text(name) != "CreateBuilder" || arguments.kind != "type_argument_list" {
        return false;
    }
    let written = text(receiver);
    BUILDERS.contains(&written.as_str()) && imports_namespace(root) || BUILDERS.iter().any(|b| written == format!("{NAMESPACE}.{b}"))
}

fn imports_namespace(node: &SyntaxNode) -> bool {
    (node.kind == "using_directive" && text(node).trim_end_matches(';').ends_with(&format!("using{NAMESPACE}"))) || node.children.iter().any(imports_namespace)
}

/// The statements after the one that declares `ident`, in the list that holds it.
fn following_statements<'a>(root: &'a SyntaxNode, ident: &SyntaxNode) -> Option<Vec<&'a SyntaxNode>> {
    if root.kind == "statement_list" {
        let declares = |s: &SyntaxNode| contains(&s.span, &ident.span) && s.children.first().is_some_and(|d| d.kind == "declaration_statement");
        if let Some(at) = root.children.iter().position(declares) {
            return Some(root.children[at + 1..].iter().collect());
        }
    }
    root.children.iter().find_map(|c| following_statements(c, ident))
}

/// The method the statement calls on the builder, when the statement is exactly that one call, or holds one use of the
/// builder that is `ToImmutable`.
fn statement_use(statement: &SyntaxNode, variable: &Variable<'_>) -> Option<&'static str> {
    let mut inside = variable.uses.iter().filter(|u| contains(&statement.span, &u.ident.span));
    let (only, rest) = (inside.next()?, inside.next());
    let method = only.member().filter(|_| rest.is_none())?;
    let call = only.call()?;
    match method.as_str() {
        "ToImmutable" => Some("ToImmutable"),
        "Add" | "AddRange" if text(statement) == format!("{};", text(call)) => Some(if method == "Add" { "Add" } else { "AddRange" }),
        _ => None,
    }
}
