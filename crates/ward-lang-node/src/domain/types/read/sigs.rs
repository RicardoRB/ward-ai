//! Signatures, parameters and simple initializers, as 0.12.x `SigReader`, `ParamReader` and
//! `SimpleInit` read them.

use crate::domain::types::literals;
use crate::domain::types::model::{Guard, Param, Sig, TsType};
use crate::domain::types::parse::parse;
use crate::domain::types::tree::{child, children, has_token, leaves, parts, text};
use ward_analysis_api::domain::ir::SyntaxNode;

const TYPE_ANNOTATION: &str = "typeAnnotation";

/// The signature that `holder` declares.
pub fn of(holder: &SyntaxNode) -> Sig {
    let guard = predicate(holder);
    let returns = if guard.is_some() { TsType::named(literals::BOOLEAN) } else { returns(holder) };
    Sig { type_params: type_params(child(holder, "typeParameters")), params: params(holder), returns, guard }
}

/// The `param is T` a return type writes.
fn predicate(holder: &SyntaxNode) -> Option<Box<Guard>> {
    let written = child(child(holder, TYPE_ANNOTATION)?, "type_").map(leaves)?;
    let [param, is, rest @ ..] = written.as_slice() else { return None };
    (is == "is" && param != "asserts").then(|| Box::new(Guard { param: param.clone(), ty: parse(rest.to_vec()) }))
}

/// The type of an annotation, unknown without one.
pub fn annotated(annotation: Option<&SyntaxNode>) -> TsType {
    annotation.and_then(|annotation| child(annotation, "type_")).map_or(TsType::Unknown, |ty| parse(leaves(ty)))
}

/// The annotated return type of `holder`.
pub fn returns(holder: &SyntaxNode) -> TsType {
    annotated(child(holder, TYPE_ANNOTATION))
}

/// The names of the type parameters of `node`.
pub fn type_params(node: Option<&SyntaxNode>) -> Vec<String> {
    let Some(list) = node.and_then(|node| child(node, "typeParameterList")) else {
        return Vec::new();
    };
    children(list, "typeParameter").into_iter().filter_map(|parameter| child(parameter, "identifier")).map(text).collect()
}

/// Whether the written parameter is `this: T`, which types the receiver and takes no argument.
pub fn is_this_parameter(node: &SyntaxNode) -> bool {
    leaves(node).first().is_some_and(|token| token == "this")
}

/// The parameters of `holder` that take an argument.
pub fn params(holder: &SyntaxNode) -> Vec<Param> {
    let Some(list) = child(holder, "parameterList").or_else(|| child(holder, "formalParameterList")) else {
        return child(holder, "arrowFunctionParameters").map(arrow_params).unwrap_or_default();
    };
    parts(list)
        .into_iter()
        .filter_map(|part| if part.kind == "parameter" { parts(part).into_iter().next() } else { Some(part) })
        .filter(|parameter| is_parameter(parameter) && !is_this_parameter(parameter))
        .map(param)
        .collect()
}

fn arrow_params(arrow: &SyntaxNode) -> Vec<Param> {
    if child(arrow, "formalParameterList").is_some() {
        return params(arrow);
    }
    child(arrow, "propertyName")
        .map(|single| vec![Param { name: text(single), ty: TsType::Unknown, optional: false, rest: false }])
        .unwrap_or_default()
}

fn is_parameter(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "requiredParameter" | "optionalParameter" | "restParameter" | "formalParameterArg" | "lastFormalParameterArg")
}

fn param(node: &SyntaxNode) -> Param {
    let rest = matches!(node.kind.as_str(), "restParameter" | "lastFormalParameterArg");
    let name = parameter_name(node);
    let initializer = child(node, "initializer");
    let has_default = initializer.is_some() || has_token(node, "=");
    let optional = matches!(node.kind.as_str(), "optionalParameter" | "formalParameterArg") && (has_token(node, "?") || has_default);
    let mut ty = annotated(child(node, TYPE_ANNOTATION));
    if !ty.is_known() && child(node, TYPE_ANNOTATION).is_none() {
        ty = default_type(node, initializer);
    }
    Param { name, ty, optional, rest }
}

fn default_type(node: &SyntaxNode, initializer: Option<&SyntaxNode>) -> TsType {
    let value = match initializer {
        Some(initializer) => child(initializer, "singleExpression"),
        None => last_expression(node),
    };
    value.and_then(|value| child(value, "literal")).and_then(literals::of).map_or(TsType::Unknown, literals::widen)
}

fn last_expression(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let expressions = children(node, "singleExpression");
    if has_token(node, "=") { expressions.last().copied() } else { None }
}

fn parameter_name(node: &SyntaxNode) -> String {
    for part in parts(node) {
        if matches!(part.kind.as_str(), "identifierOrPattern" | "assignable" | "identifier" | "singleExpression") {
            let written = text(part);
            return if is_identifier(&written) { written } else { "arg".to_owned() };
        }
    }
    "arg".to_owned()
}

/// Whether `text` is a Java identifier, as 0.12.x checks a parameter name.
pub fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|first| first.is_alphabetic() || first == '_' || first == '$') && text.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// The type of a variable or field initialized with `expression`: a literal, kept or widened, or a
/// `new` of a plain name.
pub fn simple_init(expression: Option<&SyntaxNode>, keep_literal: bool) -> TsType {
    let Some(expression) = expression else {
        return TsType::Unknown;
    };
    if let Some(literal) = child(expression, "literal") {
        let ty = literals::of(literal).unwrap_or(TsType::Unknown);
        return if keep_literal { ty } else { literals::widen(ty) };
    }
    let found = parts(expression);
    if found.len() >= 2 && text(found[0]) == "new" { newed(found[1]) } else { TsType::Unknown }
}

fn newed(target: &SyntaxNode) -> TsType {
    let found = parts(target);
    if found.len() != 1 {
        return TsType::Unknown;
    }
    match found[0].kind.as_str() {
        "identifierName" => TsType::named(text(found[0])),
        "singleExpression" => newed(found[0]),
        _ => TsType::Unknown,
    }
}
