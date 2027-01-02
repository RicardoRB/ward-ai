//! A local variable of a closeable type that is given a value and then neither closed nor handed
//! on, as PMD's CloseResource does.
//!
//! A variable is handed on when its name is used other than as the receiver of a call, for
//! instance returned, passed or assigned; it is closed when `name.close()` appears after it in the
//! same block. A try-with-resources resource is not a local variable declaration, so it is never
//! reported, nor is a variable whose value wraps one, as closing the resource closes it, nor a
//! stream lent by an accessor such as `request.getInputStream()`, which its owner closes. A value
//! that opens nothing is no leak either: a stream over memory, or one an owner lends (see
//! `resource_value`). A `java.util.stream` stream holds nothing either, unless `Files` opened it
//! (see `file_streams`). PMD also follows the flow into the `finally` block; this check does not.
use crate::domain::checks::resources::file_streams::{STREAMS, leaks_files};
use crate::domain::checks::resources::resource_value::{in_memory, lent};
use crate::domain::checks::finder_checks::{Hit, TypedHitFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const TYPE_TYPE: &str = "typeType";
const BLOCK_STATEMENT: &str = "blockStatement";
const BLOCK: &str = "block";
const EXPRESSION: &str = "expression";
const DOT: &str = ".";
/// The calls that release a resource: an executor is released by `shutdown`, not `close`.
const CLOSING_CALLS: [&str; 3] = ["close", "shutdown", "shutdownNow"];
/// The accessors that lend a stream of their owner, such as a socket or a request, which closes it.
const STREAM_ACCESSORS: [&str; 4] = ["getInputStream", "getOutputStream", "getReader", "getWriter"];

/// What makes a local variable a resource, and which leaks are reported.
pub struct Resources {
    /// The types, as the type or one of its ancestors, that make a variable a resource.
    pub types: BTreeSet<String>,
    /// The exact types that are never reported.
    pub ignored: BTreeSet<String>,
    /// Whether only a value made by `new` counts.
    pub created_here: bool,
    /// Whether to report a resource closed only on the normal path.
    pub exception_path: bool,
}

/// What the check reads: the type and ancestors of each written type, and the type of each value.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[TYPE_TYPE, EXPRESSION], &[FactKind::Type, FactKind::Members, FactKind::Call])
}

/// The finder of the `close-resource` check; `{value}` is the variable.
pub fn close_resource(resources: Resources) -> TypedHitFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == "localVariableDeclaration")
            .into_iter()
            .filter_map(|visit| resource_kind(visit.node, types, &resources).map(|kind| (visit, kind)))
            .flat_map(|(visit, kind)| {
                let leaks = if resources.exception_path {
                    exception_leaks(&visit, &resources)
                } else {
                    never_closed(&visit, types, &resources)
                };
                leaks
                    .into_iter()
                    .filter(|(declarator, _)| !in_memory(declarator, &visit, types) && !mocked(declarator, &visit))
                    .filter(|(declarator, name)| kind == Kind::Resource || leaks_files(declarator, name, &visit, types))
                    .map(|(declarator, name)| Hit::with(declarator.span, name))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

/// Why the variables of a declaration are looked at.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The type is a resource.
    Resource,
    /// The type is a `java.util.stream` stream, which holds something only when `Files` opened it.
    Stream,
}

fn resource_kind(declaration: &SyntaxNode, facts: &UnitTypeFacts, resources: &Resources) -> Option<Kind> {
    let ty = child(declaration, TYPE_TYPE)?;
    let own = facts.type_of(&ty.span).map(|t| t.name.as_str());
    let above = facts
        .members_of(&ty.span)
        .into_iter()
        .flat_map(|m| m.ancestors.iter().map(|a| a.name.as_str()));
    let mut names = own.into_iter().chain(above);
    if !names.any(|n| resources.types.contains(n)) {
        return None;
    }
    match own {
        Some(name) if !resources.ignored.contains(name) => Some(Kind::Resource),
        None => Some(Kind::Resource),
        Some(name) => name.starts_with(STREAMS).then_some(Kind::Stream),
    }
}

/// Whether the value is `Mockito.mock(...)`, which holds nothing to close. A `spy` wraps a real
/// object and is not one.
fn mocked(declarator: &SyntaxNode, visit: &Visit<'_>) -> bool {
    let value = child(declarator, "variableInitializer").and_then(|v| child(v, EXPRESSION));
    let Some(call) = value.and_then(|v| child(v, "methodCall")) else {
        return false;
    };
    if child(call, "identifier").map(text).as_deref() != Some("mock") {
        return false;
    }
    match value.and_then(|v| child(v, EXPRESSION)) {
        Some(owner) => matches!(text(owner).as_str(), "Mockito" | "org.mockito.Mockito"),
        None => visit
            .ancestors
            .first()
            .is_some_and(|root| imports_mock(root) && !declares_mock(root)),
    }
}

/// Whether a method of the file is named `mock`, which an unqualified call would mean.
fn declares_mock(node: &SyntaxNode) -> bool {
    node.kind == "methodDeclaration" && child(node, "identifier").map(text).as_deref() == Some("mock")
        || node.children.iter().any(declares_mock)
}

/// Whether the file imports `org.mockito.Mockito.mock`, by name or with the others.
fn imports_mock(root: &SyntaxNode) -> bool {
    root.children.iter().filter(|c| c.kind == "importDeclaration").any(|import| {
        let written = text(import);
        matches!(
            written.as_str(),
            "importstaticorg.mockito.Mockito.mock;" | "importstaticorg.mockito.Mockito.*;"
        )
    })
}

fn made_here(declarator: &SyntaxNode, resources: &Resources) -> bool {
    !resources.created_here || text(declarator).contains("=new")
}

/// The name a declarator declares. The names declared below its value, such as the fields of an
/// anonymous class, are not names of this declaration.
fn declared_name(declarator: &SyntaxNode) -> Option<String> {
    child(declarator, "variableDeclaratorId")
        .and_then(|id| child(id, "identifier"))
        .map(text)
}

fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

/// The declarators of a declaration that `keep` accepts, each with the name it declares.
fn named(
    declaration: &SyntaxNode,
    keep: impl Fn(&SyntaxNode) -> bool,
) -> Vec<(&SyntaxNode, String)> {
    child(declaration, "variableDeclarators")
        .into_iter()
        .flat_map(|list| list.children.iter())
        .filter(|n| n.kind == "variableDeclarator" && keep(n))
        .filter_map(|d| declared_name(d).map(|name| (d, name)))
        .collect()
}

/// The statement holding the declaration and the block above it, when the declaration is one.
pub(super) fn statement_and_parent<'a>(visit: &Visit<'a>) -> Option<(&'a SyntaxNode, &'a SyntaxNode)> {
    let up = &visit.ancestors;
    let statement = *up.last()?;
    let parent = *up.get(up.len().checked_sub(2)?)?;
    (statement.kind == BLOCK_STATEMENT).then_some((statement, parent))
}

pub(super) fn following<'a>(block: &'a SyntaxNode, statement: &SyntaxNode) -> &'a [SyntaxNode] {
    let index = block
        .children
        .iter()
        .position(|c| std::ptr::eq(c, statement))
        .map_or(block.children.len(), |i| i + 1);
    &block.children[index..]
}

/// Each declarator that leaks, with the name it declares.
type Leak<'a> = (&'a SyntaxNode, String);

fn never_closed<'a>(
    visit: &Visit<'a>,
    types: &UnitTypeFacts,
    resources: &Resources,
) -> Vec<Leak<'a>> {
    let Some((statement, parent)) = statement_and_parent(visit) else {
        return Vec::new();
    };
    let rest: Vec<String> = if parent.kind == BLOCK {
        following(parent, statement)
            .iter()
            .flat_map(leaves)
            .map(|leaf| leaf_text(leaf).to_owned())
            .collect()
    } else {
        Vec::new()
    };
    let outer = try_resources(visit);
    named(visit.node, |d| {
        let written = text(d);
        !written.ends_with("=null")
            && written.contains('=')
            && made_here(d, resources)
            && !wraps(d, &outer)
            && !borrowed(d)
            && !registered(d, &visit.ancestors)
            && !lent(d, visit, types)
    })
    .into_iter()
    .filter(|(_, name)| !closed_or_handed_on(name, &rest))
    .collect()
}

/// The names of the try-with-resources resources of the try statements around the visit.
fn try_resources(visit: &Visit<'_>) -> Vec<String> {
    visit
        .ancestors
        .iter()
        .flat_map(|a| a.children.iter())
        .filter(|c| c.kind == "resourceSpecification")
        .flat_map(all_descendants)
        .filter(|n| n.kind == "resource")
        .filter_map(|resource| {
            let tokens: Vec<&str> = leaves(resource).into_iter().map(leaf_text).collect();
            let at = tokens.iter().position(|t| *t == "=").unwrap_or(tokens.len());
            at.checked_sub(1).map(|i| tokens[i].to_owned())
        })
        .collect()
}

/// Whether the value of the declarator uses a resource, which closes the wrapper with it.
fn wraps(declarator: &SyntaxNode, resources: &[String]) -> bool {
    let tokens: Vec<&str> = leaves(declarator).into_iter().map(leaf_text).collect();
    let start = tokens.iter().position(|t| *t == "=").unwrap_or(tokens.len());
    (start + 1..tokens.len())
        .any(|i| tokens[i - 1] != DOT && resources.iter().any(|r| r == tokens[i]))
}

/// Whether the value is `owner.getInputStream()` or another stream accessor of its owner.
fn borrowed(declarator: &SyntaxNode) -> bool {
    let tokens: Vec<&str> = leaves(declarator).into_iter().map(leaf_text).collect();
    let start = tokens.iter().position(|t| *t == "=").map_or(tokens.len(), |i| i + 1);
    matches!(&tokens[start..], [_, ".", accessor, "(", ")"] if STREAM_ACCESSORS.contains(accessor))
}

/// Whether the value is a call of a method of the same class that hands its parameter on, stores
/// it or passes it to another call, and returns it: that method's owner then owns the resource.
fn registered(declarator: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let tokens: Vec<&str> = leaves(declarator).into_iter().map(leaf_text).collect();
    let start = tokens.iter().position(|t| *t == "=").map_or(tokens.len(), |i| i + 1);
    let call = match &tokens[start..] {
        ["this", ".", name, "(", ..] | [name, "(", ..] => *name,
        _ => return false,
    };
    ancestors
        .iter()
        .filter(|a| a.kind == "classBody")
        .flat_map(|body| visits(body, &|kind| kind == "methodDeclaration"))
        .map(|visit| visit.node)
        .filter(|method| method.children.iter().any(|c| c.kind == "identifier" && text(c) == call))
        .any(hands_parameter_on)
}

/// Whether the method returns a parameter that it also stores or passes on.
fn hands_parameter_on(method: &SyntaxNode) -> bool {
    let parameters: Vec<String> = visits(method, &|kind| matches!(kind, "formalParameter" | "lastFormalParameter"))
        .into_iter()
        .filter_map(|v| leaves(v.node).last().map(|l| leaf_text(l).to_owned()))
        .collect();
    let Some(body) = method.children.iter().find(|c| c.kind == "methodBody") else {
        return false;
    };
    let tokens: Vec<&str> = leaves(body).into_iter().map(leaf_text).collect();
    parameters.iter().any(|name| {
        let returned = tokens.windows(2).any(|w| w[0] == "return" && w[1] == name);
        let passed = tokens.iter().enumerate().any(|(i, t)| {
            *t == name
                && i > 0
                && matches!(tokens[i - 1], "(" | "," | "=")
                && tokens.get(i + 1).is_some_and(|n| matches!(*n, ")" | "," | ";"))
        });
        returned && passed
    })
}

/// A resource whose only close is a statement of the same block after other calls.
fn exception_leaks<'a>(visit: &Visit<'a>, resources: &Resources) -> Vec<Leak<'a>> {
    let Some((statement, parent)) = statement_and_parent(visit) else {
        return Vec::new();
    };
    if parent.kind != BLOCK {
        return Vec::new();
    }
    let rest = following(parent, statement);
    named(visit.node, |d| made_here(d, resources))
        .into_iter()
        .filter(|(_, name)| closed_after_calls(name, rest))
        .collect()
}

/// Whether the tokens close the variable, or use its name other than as a call receiver.
fn closed_or_handed_on(name: &str, tokens: &[String]) -> bool {
    tokens.iter().enumerate().any(|(index, token)| {
        if token != name || (index > 0 && tokens[index - 1] == DOT) {
            return false;
        }
        let receiver = tokens.get(index + 1).is_some_and(|t| t == DOT);
        !receiver || tokens.get(index + 2).is_some_and(|t| CLOSING_CALLS.contains(&t.as_str()))
    })
}

/// Whether a later statement of the block closes the resource after other calls, and nothing
/// else in the block tries, closes or hands it on.
fn closed_after_calls(name: &str, rest: &[SyntaxNode]) -> bool {
    let closing = format!("{name}.close();");
    let texts: Vec<String> = rest.iter().map(text).collect();
    let Some(close) = texts.iter().position(|t| *t == closing) else {
        return false;
    };
    if close < 1 || !texts[..close].iter().any(|t| t.contains('(')) {
        return false;
    }
    rest.iter()
        .zip(&texts)
        .filter(|(_, t)| **t != closing)
        .all(|(node, _)| untouched(name, node))
}

/// A statement that is no try and does not use the name other than as a call receiver.
fn untouched(name: &str, statement: &SyntaxNode) -> bool {
    let tokens: Vec<String> = leaves(statement)
        .into_iter()
        .map(|leaf| leaf_text(leaf).to_owned())
        .collect();
    !tokens.iter().any(|t| t == "try") && !closed_or_handed_on(name, &tokens)
}
