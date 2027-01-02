//! `redundant-lambda`: `x => F(x)` where passing `F` compiles and means the same.
//!
//! The delegate the lambda becomes is read from where it goes: the written type of a local or field,
//! the left side of an assignment, the parameter of a resolved method or of a constructor, or the
//! element type and the method of a LINQ call on a known sequence. A callee that is itself a delegate value must have
//! that same delegate type, because two delegate types do not convert to each other, and must not be
//! one that is assigned again. A callee that is a method must be the only one of its name, take one
//! plain parameter of the delegate's parameter type and return the delegate's return type, so that
//! the method group needs no conversion. Where any of this is unknown, nothing is reported.

use super::library::{call_parts, core, positional, type_of};
use super::redundant_lambda_callee::{Callee, Known, Written, method_fits, stable_delegate, written_as};
use super::redundant_lambda_constructor::{creation, creation_target, initializer_target};
use super::tree::{TypeDecl, type_declarations};
use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("redundant-lambda", (KINDS, &[FactKind::Type, FactKind::Call, FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["type_", "primary_expression", "simple_name", "class_declaration", "struct_declaration", "record_declaration", "delegate_declaration", "object_creation_expression"];

/// The library sequences whose `Select`, `Where` and the like are `Enumerable` methods.
const SEQUENCES: [&str; 8] = [
    "System.Collections.Generic.List",
    "System.Collections.Generic.IList",
    "System.Collections.Generic.IEnumerable",
    "System.Collections.Generic.ICollection",
    "System.Collections.Generic.IReadOnlyList",
    "System.Collections.Generic.IReadOnlyCollection",
    "System.Collections.Generic.HashSet",
    "System.Collections.Generic.Queue",
];

/// What the delegate gives back.
#[derive(Clone, PartialEq)]
pub(super) enum Output {
    Void,
    /// Any value: the type argument is inferred from the method.
    AnyValue,
    Exact(TypeRef),
}

/// The parameter and the result of a delegate with one parameter.
pub(super) struct Signature {
    pub input: TypeRef,
    pub output: Output,
}

/// The delegate a lambda becomes: its type, when it is written, and its signature, when it is known.
pub(super) struct Target {
    pub delegate: Option<TypeRef>,
    pub signature: Option<Signature>,
    /// The type as written where a constructor declares it, which a callee's written type can match.
    pub written: Option<Vec<String>>,
}

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let (written, known) = (Written::default(), Known::default());
    let declared = type_declarations(root);
    let mut targets = Vec::new();
    collect(root, &Ctx { types, declared: &declared }, &mut targets);
    targets
        .into_iter()
        .filter(|(lambda, target)| {
            let Some((callee_node, name)) = forwarded_call(lambda) else { return false };
            let callee = Callee { name: &name, lambda: lambda.span, declared: &declared, written: &written, known: &known };
            replaceable(&callee, callee_node, target, types)
        })
        .map(|(lambda, _)| lambda.span)
        .collect()
}

pub(super) struct Ctx<'c, 'a> {
    pub types: &'c UnitTypeFacts,
    pub declared: &'c [TypeDecl<'a>],
}

fn replaceable<'a>(callee: &Callee<'_, 'a>, callee_node: &SyntaxNode, target: &Target, types: &'a UnitTypeFacts) -> bool {
    let value = type_of(types, callee_node);
    let same = value.is_some_and(|value| same_delegate(value, target)) || target.written.as_ref().is_some_and(|written| written_as(callee, written));
    if same {
        return stable_delegate(callee);
    }
    value.is_none() && target.signature.as_ref().is_some_and(|signature| method_fits(callee, signature, types))
}

/// The callee and its name of `x => F(x)`: one untyped parameter handed on unchanged.
fn forwarded_call(lambda: &SyntaxNode) -> Option<(&SyntaxNode, String)> {
    let [signature, _, body] = lambda.children.as_slice() else { return None };
    let parameter = sole_parameter(signature)?;
    let (callee, args) = call_parts(core(body.children.first()?))?;
    let callee = core(callee);
    let name = name_text(callee);
    let [argument] = args.as_slice() else { return None };
    let argument = core(argument);
    let forwards = argument.kind == "simple_name" && text(argument) == parameter;
    (callee.kind == "simple_name" && text(callee) == name && name != parameter && forwards).then_some((callee, name))
}

fn sole_parameter(signature: &SyntaxNode) -> Option<String> {
    let implicit = child(signature, "implicit_anonymous_function_signature")?;
    let mut found = Vec::new();
    parameters(implicit, &mut found);
    match found.as_slice() {
        [only] => Some(name_text(only)),
        _ => None,
    }
}

fn parameters<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == "implicit_anonymous_function_parameter" {
        found.push(node);
    }
    node.children.iter().for_each(|c| parameters(c, found));
}

/// Whether a delegate value of type `value` can be passed where the lambda is.
fn same_delegate(value: &TypeRef, target: &Target) -> bool {
    match (&target.delegate, &target.signature) {
        (Some(delegate), _) => value == delegate,
        (None, Some(signature)) => sequence_delegate(value, signature),
        (None, None) => false,
    }
}

/// Whether `value` is the `Func` or `Action` a LINQ method takes.
fn sequence_delegate(value: &TypeRef, signature: &Signature) -> bool {
    match (&signature.output, value.arguments.as_slice()) {
        (Output::Void, [input]) => value.name == "System.Action" && *input == signature.input,
        (Output::AnyValue, [input, _]) => value.name == "System.Func" && *input == signature.input,
        (Output::Exact(result), [input, output]) => value.name == "System.Func" && *input == signature.input && output == result,
        _ => false,
    }
}

/// Every lambda of the tree whose delegate the file tells.
fn collect<'a>(node: &'a SyntaxNode, ctx: &Ctx<'_, '_>, found: &mut Vec<(&'a SyntaxNode, Target)>) {
    declared_value(node, ctx, found);
    assigned_value(node, ctx, found);
    arguments(node, ctx, found);
    constructed(node, ctx, found);
    initialized(node, ctx, found);
    node.children.iter().for_each(|c| collect(c, ctx, found));
}

fn lambda_in(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = core(node);
    (inner.kind == "lambda_expression").then_some(inner)
}

/// `Func<int, int> f = x => F(x);` as a local or a field.
fn declared_value<'a>(node: &'a SyntaxNode, ctx: &Ctx<'_, '_>, found: &mut Vec<(&'a SyntaxNode, Target)>) {
    let Some((written, initializers)) = super::collection_expression::declared_initializers(node) else { return };
    let Some(delegate) = type_of(ctx.types, written) else { return };
    for lambda in initializers.into_iter().filter_map(|i| i.children.first()).filter_map(lambda_in) {
        found.push((lambda, written_target(delegate, ctx)));
    }
}

/// `f = x => F(x);`, with `+=` and `??=` too.
fn assigned_value<'a>(node: &'a SyntaxNode, ctx: &Ctx<'_, '_>, found: &mut Vec<(&'a SyntaxNode, Target)>) {
    let [left, operator, right] = node.children.as_slice() else { return };
    if operator.kind != "assignment_operator" || !matches!(text(operator).as_str(), "=" | "+=" | "??=") {
        return;
    }
    if let (Some(lambda), Some(delegate)) = (lambda_in(right), type_of(ctx.types, left)) {
        found.push((lambda, written_target(delegate, ctx)));
    }
}

/// The lambdas passed to a call.
fn arguments<'a>(node: &'a SyntaxNode, ctx: &Ctx<'_, '_>, found: &mut Vec<(&'a SyntaxNode, Target)>) {
    let Some((callee, args)) = call_parts(node) else { return };
    for (position, argument) in args.iter().enumerate() {
        let Some(lambda) = lambda_in(argument) else { continue };
        let linq = (args.len() == 1).then(|| sequence_target(core(callee), ctx.types)).flatten();
        if let Some(target) = linq.or_else(|| parameter_target(node, position, ctx)) {
            found.push((lambda, target));
        }
    }
}

/// The lambdas passed to `new C(..)`.
fn constructed<'a>(node: &'a SyntaxNode, ctx: &Ctx<'_, '_>, found: &mut Vec<(&'a SyntaxNode, Target)>) {
    let Some((created, args)) = creation(node) else { return };
    for (position, argument) in args.iter().enumerate() {
        if let Some(lambda) = lambda_in(argument)
            && let Some(target) = creation_target(created, position, args.len(), ctx)
        {
            found.push((lambda, target));
        }
    }
}

/// The lambdas passed to the `: base(..)` or `: this(..)` of a constructor.
fn initialized<'a>(node: &'a SyntaxNode, ctx: &Ctx<'_, '_>, found: &mut Vec<(&'a SyntaxNode, Target)>) {
    let Some(initializer) = child(node, "constructor_initializer") else { return };
    let Some(owner) = ctx.declared.iter().rev().find(|d| d.node.span.start_offset() <= node.span.start_offset() && node.span.end_offset() <= d.node.span.end_offset()) else { return };
    let Some(open) = initializer.children.iter().position(|c| text(c) == "(") else { return };
    let Some(args) = initializer.children.get(open..).and_then(positional) else { return };
    for (position, argument) in args.iter().enumerate() {
        if let Some(lambda) = lambda_in(argument)
            && let Some(target) = initializer_target(owner, initializer, position, args.len(), ctx)
        {
            found.push((lambda, target));
        }
    }
}

/// The delegate of a LINQ method, or of `List.ForEach`, on a known sequence.
fn sequence_target(callee: &SyntaxNode, types: &UnitTypeFacts) -> Option<Target> {
    let [receiver, dot, method] = callee.children.as_slice() else { return None };
    if text(dot) != "." {
        return None;
    }
    let sequence = type_of(types, receiver)?;
    let input = element(sequence)?;
    let output = match text(method).as_str() {
        "Select" | "OrderBy" | "OrderByDescending" | "ThenBy" | "ThenByDescending" => Output::AnyValue,
        "Where" | "Any" | "All" | "First" | "FirstOrDefault" | "Last" | "LastOrDefault" | "Single" | "SingleOrDefault" | "Count" | "LongCount" | "TakeWhile" | "SkipWhile" => Output::Exact(boolean()),
        "ForEach" if sequence.name == "System.Collections.Generic.List" && sequence.array_depth == 0 => Output::Void,
        _ => return None,
    };
    Some(Target { delegate: None, signature: Some(Signature { input, output }), written: None })
}

fn boolean() -> TypeRef {
    TypeRef { name: "System.Boolean".to_owned(), arguments: Vec::new(), array_depth: 0, primitive: true }
}

fn element(sequence: &TypeRef) -> Option<TypeRef> {
    if sequence.array_depth > 0 {
        return Some(TypeRef { array_depth: sequence.array_depth - 1, ..sequence.clone() });
    }
    match sequence.arguments.as_slice() {
        [only] if SEQUENCES.contains(&sequence.name.as_str()) => Some(only.clone()),
        _ => None,
    }
}

/// The delegate of the parameter at `position` of the one method the call resolves to.
fn parameter_target(call: &SyntaxNode, position: usize, ctx: &Ctx<'_, '_>) -> Option<Target> {
    let method = ctx.types.call_target(&call.span)?;
    let parameter = method.parameters.get(position)?;
    // A type parameter of the method is inferred from the lambda, and a method group may not.
    let generic = |t: &TypeRef| method.type_parameters.contains(&t.name);
    if generic(parameter) || parameter.arguments.iter().any(generic) {
        return None;
    }
    Some(written_target(parameter, ctx))
}

/// The target of a delegate type that is written: the `System` ones by their arguments, a delegate
/// this file declares by its declaration, another with no known signature.
pub(super) fn written_target(delegate: &TypeRef, ctx: &Ctx<'_, '_>) -> Target {
    let signature = match (delegate.name.as_str(), delegate.arguments.as_slice()) {
        ("System.Func", [input, output]) => Some(Signature { input: input.clone(), output: Output::Exact(output.clone()) }),
        ("System.Action", [input]) => Some(Signature { input: input.clone(), output: Output::Void }),
        ("System.Predicate", [input]) => Some(Signature { input: input.clone(), output: Output::Exact(boolean()) }),
        ("System.Converter", [input, output]) => Some(Signature { input: input.clone(), output: Output::Exact(output.clone()) }),
        _ => declared_signature(delegate, ctx),
    };
    Target { delegate: Some(delegate.clone()), signature, written: None }
}

fn declared_signature(delegate: &TypeRef, ctx: &Ctx<'_, '_>) -> Option<Signature> {
    let simple = delegate.name.rsplit('.').next()?;
    let found = ctx.declared.iter().find(|d| d.node.kind == "delegate_declaration" && d.name == simple)?.node;
    let type_parameters = child(found, "type_parameter_list").map(|list| children(list, "type_parameter_declaration").map(|p| child(p, "type_parameter").map(text).unwrap_or_default()).collect::<Vec<_>>()).unwrap_or_default();
    let read = |written: &SyntaxNode| match type_parameters.iter().position(|name| *name == text(written)) {
        Some(at) => delegate.arguments.get(at).cloned(),
        None => type_of(ctx.types, written).cloned(),
    };
    let parameters: Vec<&SyntaxNode> = child(found, "parameter_list").map(|list| children(list, "parameter").collect()).unwrap_or_default();
    let [parameter] = parameters.as_slice() else { return None };
    let input = read(child(parameter, "type_")?)?;
    let result = child(found, "return_type")?;
    let output = if text(result) == "void" { Output::Void } else { Output::Exact(read(child(result, "type_")?)?) };
    (parameter.children.len() == 2).then_some(Signature { input, output })
}
