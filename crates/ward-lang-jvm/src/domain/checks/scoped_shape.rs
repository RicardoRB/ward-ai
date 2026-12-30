//! Nodes of a shape, but for those where what a name means makes the shape harmless.
use super::jnodes::{kid, kids};
use super::scope::{assigned, referred, resolve};
use super::support::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Shape, Visit, text, visits};

const EXPRESSION: &str = "expression";

/// Why a node of the shape is harmless.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unless {
    /// The receiver of the call is a `String` constant with a literal value, which is never null.
    ConstantReceiver,
    /// The receiver of the call in the lambda is a field that the type assigns: a method
    /// reference would read it once, the lambda reads it at each call.
    ReassignedReceiver,
    /// The argument of `String.valueOf` is a `char[]`, which appended directly prints its identity.
    CharArrayArgument,
    /// The field `$x` that the shape names is volatile.
    VolatileField,
}

impl Unless {
    /// The reason a rule names.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "constant-receiver" => Some(Self::ConstantReceiver),
            "reassigned-receiver" => Some(Self::ReassignedReceiver),
            "char-array-argument" => Some(Self::CharArrayArgument),
            "volatile-field" => Some(Self::VolatileField),
            _ => None,
        }
    }
}

/// Each node of a kind that has one of the shapes and is not harmless.
pub fn scoped_shape(kind: String, shapes: Vec<Shape>, unless: Unless) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == kind)
            .into_iter()
            .filter(|visit| {
                shapes
                    .iter()
                    .find_map(|shape| shape.bindings(visit.node))
                    .is_some_and(|bound| !harmless(root, visit, unless, &bound))
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

fn harmless<'a>(root: &'a SyntaxNode, visit: &Visit<'a>, unless: Unless, bound: &[(String, String)]) -> bool {
    let mut chain = visit.ancestors.clone();
    chain.push(visit.node);
    match unless {
        Unless::ConstantReceiver => constant_receiver(root, &chain, visit.node),
        Unless::ReassignedReceiver => reassigned_receiver(root, chain, visit.node),
        Unless::CharArrayArgument => char_array_argument(root, chain, visit.node),
        Unless::VolatileField => bound.iter().filter(|(name, _)| name == "x").any(|(_, field)| {
            resolve(&visit.ancestors, visit.node, field)
                .is_some_and(|found| found.body.is_some() && found.has("volatile"))
        }),
    }
}

fn constant_receiver<'a>(root: &'a SyntaxNode, chain: &[&'a SyntaxNode], call: &'a SyntaxNode) -> bool {
    let Some(receiver) = call.children.first().filter(|c| c.kind == EXPRESSION) else {
        return false;
    };
    referred(root, chain, receiver).is_some_and(|found| {
        let constant = found.of_interface() || found.has("static") && found.has("final");
        let literal = found.value.is_some_and(|value| {
            let written = text(value);
            written.starts_with('"') && written.ends_with('"') && !written[1..written.len() - 1].contains("\"+")
        });
        found.body.is_some() && constant && literal && matches!(found.ty.as_str(), "String" | "java.lang.String")
    })
}

/// The nodes from the root down to the one expression that the lambda holds, and that expression.
fn lambda_value<'a>(mut chain: Vec<&'a SyntaxNode>, lambda: &'a SyntaxNode) -> Option<(Vec<&'a SyntaxNode>, &'a SyntaxNode)> {
    let body = kid(lambda, "lambdaBody")?;
    let value = kid(body, EXPRESSION)?;
    chain.push(body);
    Some((chain, value))
}

fn reassigned_receiver<'a>(root: &'a SyntaxNode, chain: Vec<&'a SyntaxNode>, lambda: &'a SyntaxNode) -> bool {
    let Some((mut chain, value)) = lambda_value(chain, lambda) else {
        return false;
    };
    let Some(receiver) = value.children.first().filter(|c| c.kind == EXPRESSION) else {
        return false;
    };
    chain.push(value);
    let written = text(receiver);
    let name = written.strip_prefix("this.").unwrap_or(&written);
    referred(root, &chain, receiver)
        .is_some_and(|found| !found.has("final") && assigned(root, &found, name))
}

/// The expression right of the `+`, and the single argument of the `String.valueOf` there.
fn char_array_argument<'a>(root: &'a SyntaxNode, mut chain: Vec<&'a SyntaxNode>, sum: &'a SyntaxNode) -> bool {
    let Some(value_of) = sum.children.last() else {
        return false;
    };
    let Some(call) = kid(value_of, "methodCall") else {
        return false;
    };
    let Some(arguments) = kid(call, "arguments") else {
        return false;
    };
    let list = kid(arguments, "expressionList").unwrap_or(arguments);
    let [argument] = kids(list, EXPRESSION)[..] else {
        return false;
    };
    chain.extend([value_of, call, arguments, list]);
    if let [creator] = kids(argument, "creator")[..] {
        return text(creator).starts_with("char[");
    }
    if let Some(inner) = kid(argument, "methodCall") {
        let name = kid(inner, "identifier").map(text).unwrap_or_default();
        let own = argument.children.first().is_some_and(|c| c.kind == "methodCall" || text(c) == "this");
        return name == "toCharArray" && text(inner).ends_with("toCharArray()") && !own
            || own && returns_chars(&chain, &name);
    }
    if let [primary] = argument.children.as_slice()
        && let Some(inner) = kid(primary, "methodCall")
    {
        let name = kid(inner, "identifier").map(text).unwrap_or_default();
        return returns_chars(&chain, &name);
    }
    referred(root, &chain, argument).is_some_and(|found| found.ty == "char[]")
}

/// Whether the methods named `name` of the nearest type that declares one all return `char[]`.
fn returns_chars(chain: &[&SyntaxNode], name: &str) -> bool {
    chain
        .iter()
        .rev()
        .filter(|a| a.kind.ends_with("Body"))
        .map(|body| {
            visits(body, &|k| k == "methodDeclaration")
                .into_iter()
                .filter(|v| v.ancestors.iter().filter(|a| a.kind == "classBody").count() <= usize::from(body.kind == "classBody"))
                .filter(|v| kid(v.node, "identifier").is_some_and(|id| text(id) == name))
                .map(|v| kid(v.node, "typeTypeOrVoid").map(text).unwrap_or_default())
                .collect::<Vec<_>>()
        })
        .find(|found| !found.is_empty())
        .is_some_and(|found| found.iter().all(|ty| ty == "char[]"))
}
