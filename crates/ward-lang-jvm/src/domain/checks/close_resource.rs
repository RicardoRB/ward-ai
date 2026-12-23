//! A local variable of a closeable type that is given a value and then neither closed nor handed
//! on, as PMD's CloseResource does.
//!
//! A variable is handed on when its name is used other than as the receiver of a call, for
//! instance returned, passed or assigned; it is closed when `name.close()` appears after it in the
//! same block. A try-with-resources resource is not a local variable declaration, so it is never
//! reported, nor is a variable whose value wraps one, as closing the resource closes it, nor a
//! stream lent by an accessor such as `request.getInputStream()`, which its owner closes. PMD
//! also follows the flow into the `finally` block; this check does not.
use super::support::{Hit, TypedHitFind, all_descendants};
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

/// How many wrappers of one expression are followed.
const NESTING: usize = 8;
/// The JDK streams that live in memory and hold nothing to release.
const MEMORY: [&str; 6] = [
    "java.io.ByteArrayInputStream",
    "java.io.ByteArrayOutputStream",
    "java.io.CharArrayReader",
    "java.io.CharArrayWriter",
    "java.io.StringReader",
    "java.io.StringWriter",
];

/// What the check reads: the type and ancestors of each written type, and the type of each value.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[TYPE_TYPE, EXPRESSION], &[FactKind::Type, FactKind::Members])
}

/// The finder of the `close-resource` check; `{value}` is the variable.
pub fn close_resource(resources: Resources) -> TypedHitFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == "localVariableDeclaration")
            .into_iter()
            .filter(|visit| is_resource(visit.node, types, &resources))
            .flat_map(|visit| {
                let leaks = if resources.exception_path {
                    exception_leaks(&visit, &resources)
                } else {
                    never_closed(&visit, &resources)
                };
                leaks
                    .into_iter()
                    .filter(|(declarator, _)| !in_memory(declarator, &visit, types))
                    .map(|(declarator, name)| Hit::with(declarator.span, name))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

fn is_resource(declaration: &SyntaxNode, facts: &UnitTypeFacts, resources: &Resources) -> bool {
    let Some(ty) = declaration.children.iter().find(|c| c.kind == TYPE_TYPE) else {
        return false;
    };
    let own = facts.type_of(&ty.span).map(|t| t.name.as_str());
    let above = facts
        .members_of(&ty.span)
        .into_iter()
        .flat_map(|m| m.ancestors.iter().map(|a| a.name.as_str()));
    let mut names = own.into_iter().chain(above);
    names.any(|n| resources.types.contains(n))
        && !own.is_some_and(|n| resources.ignored.contains(n))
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

/// The variable declarators of a method, those of the classes declared inside it left out: their
/// names are not in scope.
fn own_declarators(method: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    let mut pending = vec![method];
    while let Some(node) = pending.pop() {
        if node.kind == "variableDeclarator" {
            found.push(node);
        }
        pending.extend(node.children.iter().rev().filter(|c| c.kind != "classBody"));
    }
    found
}

/// The statement holding the declaration and the block above it, when the declaration is one.
fn statement_and_parent<'a>(visit: &Visit<'a>) -> Option<(&'a SyntaxNode, &'a SyntaxNode)> {
    let up = &visit.ancestors;
    let statement = *up.last()?;
    let parent = *up.get(up.len().checked_sub(2)?)?;
    (statement.kind == BLOCK_STATEMENT).then_some((statement, parent))
}

fn following<'a>(block: &'a SyntaxNode, statement: &SyntaxNode) -> &'a [SyntaxNode] {
    let index = block
        .children
        .iter()
        .position(|c| std::ptr::eq(c, statement))
        .map_or(block.children.len(), |i| i + 1);
    &block.children[index..]
}

/// Whether the declarator's value is a `new` stream or writer over memory only.
fn in_memory(declarator: &SyntaxNode, visit: &Visit<'_>, types: &UnitTypeFacts) -> bool {
    let method = visit
        .ancestors
        .iter()
        .rev()
        .find(|a| matches!(a.kind.as_str(), "methodDeclaration" | "constructorDeclaration"));
    let value = declarator
        .children
        .last()
        .and_then(|init| init.children.first());
    let locals = method.map_or_else(Vec::new, |method| own_declarators(method));
    value.is_some_and(|value| memory_backed(value, &locals, types, locals.len() + NESTING))
}

/// Whether `value` is one of the memory streams, or wraps one: `new Wrapper(memory, ...)` or a
/// local that was given such a value. The `java.util.zip` and `jar` streams hold native memory of
/// their own, so they are no wrapper here.
fn memory_backed(
    value: &SyntaxNode,
    locals: &[&SyntaxNode],
    types: &UnitTypeFacts,
    depth: usize,
) -> bool {
    let own = types.type_of(&value.span).map(|t| t.name.as_str());
    if own.is_some_and(|name| MEMORY.contains(&name)) {
        return true;
    }
    if own.is_some_and(|name| name.starts_with("java.util.zip.") || name.starts_with("java.util.jar."))
    {
        return false;
    }
    let inner = match value.children.as_slice() {
        [new, creator] if text(new) == "new" => first_argument(creator),
        _ => locals
            .iter()
            .find(|local| local.children.first().is_some_and(|id| text(id) == text(value)))
            .and_then(|local| local.children.last())
            .and_then(|init| init.children.first()),
    };
    // `depth` bounds locals that are given each other.
    depth > 0 && inner.is_some_and(|inner| memory_backed(inner, locals, types, depth - 1))
}

fn first_argument(creator: &SyntaxNode) -> Option<&SyntaxNode> {
    let rest = creator.children.iter().find(|c| c.kind == "classCreatorRest")?;
    let arguments = rest.children.iter().find(|c| c.kind == "arguments")?;
    let list = arguments.children.iter().find(|c| c.kind == "expressionList")?;
    list.children.iter().find(|c| c.kind == EXPRESSION)
}

/// Each declarator that leaks, with the name it declares.
type Leak<'a> = (&'a SyntaxNode, String);

fn never_closed<'a>(visit: &Visit<'a>, resources: &Resources) -> Vec<Leak<'a>> {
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
