//! The values of a binding, as 0.12.x's `NodeProgramBindings`, `NodeProgramImports`,
//! `NodeProgramFunctions` and `NodeProgramParameters` read them: the initializer of a constant,
//! the array a loop walks, the arguments every known call passes to a parameter, and the exported
//! constant an import names.

use super::super::syntax::first_identifier;
use super::files::{FileId, Files};
use super::shapes::{self, Call};
use super::values::Values;
use super::Terms;
use crate::domain::syntax::{first_of, parts, text};
use std::ptr;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingFlag, BindingKind};

const DECLARATION: &str = "variableDeclaration";
const FUNCTION: &str = "functionDeclaration";
const NAME_LEVELS: usize = 4;
const CALL_LEVELS: usize = 3;
const OTHER_FUNCTIONS: [&str; 7] = [
    "arrowFunctionDeclaration",
    "anonymousFunction",
    "methodDefinition",
    "constructorDeclaration",
    "getAccessor",
    "setAccessor",
    "propertyMemberDeclaration",
];

/// The values of a variable: its initializer when it is a constant, or the elements of the array
/// a `for … of` loop that declares it walks.
pub(super) fn variable<'x, 'a: 'x>(values: &Values<'_, 'a>, file: FileId, binding: &Binding, depth: usize) -> Terms<'x> {
    let files = &values.program.files;
    let declaration = declaration_of(files, file, binding)?;
    let inner = parts(declaration);
    if inner.first()?.kind != "identifierOrKeyWord" {
        return None;
    }
    let last = inner.len() - 1;
    if last >= 2 && text(inner[last - 1]) == "=" {
        return if binding.has(BindingFlag::Const) {
            values.of(file, inner[last], depth + 1)
        } else {
            None
        };
    }
    let looping = files
        .parent(file, declaration)
        .filter(|node| node.kind == "singleVariableDeclaration")
        .and_then(|node| files.parent(file, node))
        .filter(|node| node.kind == "iterationStatement")?;
    let parts_of_loop = parts(looping);
    let of = shapes::index_of_token(&parts_of_loop, "of")?;
    let iterable = parts_of_loop.get(of + 1)?;
    values.elements(file, iterable, depth + 1)
}

/// The declaration that declares a binding, up to four levels above its name.
pub(super) fn declaration_of<'a>(files: &Files<'a>, file: FileId, binding: &Binding) -> Option<&'a SyntaxNode> {
    let mut node = files.name_at(file, binding.declaration);
    for _ in 0..NAME_LEVELS {
        node = node.and_then(|current| files.parent(file, current));
        if let Some(found) = node.filter(|current| current.kind == DECLARATION) {
            return Some(found);
        }
    }
    None
}

/// The values every call of the function passes to the parameter.
pub(super) fn parameter<'x, 'a: 'x>(values: &Values<'_, 'a>, file: FileId, binding: &Binding, depth: usize) -> Terms<'x> {
    let files = &values.program.files;
    let (index, sites) = calls(files, file, binding)?;
    let mut found = Vec::new();
    for call in sites {
        if call.arguments.iter().take(index + 1).any(|argument| shapes::is_spread(argument)) {
            return None;
        }
        let Some(argument) = call.arguments.get(index) else {
            continue;
        };
        found.extend(values.of(file, shapes::value_of(argument), depth + 1)?);
    }
    Some(found)
}

/// Whether a call reaches an import of a package whose export only formats text.
pub(super) fn pure(files: &Files<'_>, file: FileId, call: &Call<'_>) -> bool {
    shapes::name(call.callee)
        .and_then(|token| files.binding_of(file, token))
        .filter(|binding| binding.kind == BindingKind::Import)
        .and_then(|binding| binding.origin)
        .is_some_and(|origin| origin.specifier == "snarkdown" && origin.member == "default")
}

/// The values of the exported constant that an import names, in the file it imports.
pub(super) fn imported<'x, 'a: 'x>(values: &Values<'_, 'a>, file: FileId, binding: &Binding, depth: usize) -> Terms<'x> {
    let origin = binding.origin.as_ref().filter(|origin| !origin.member.is_empty())?;
    let files = &values.program.files;
    let other = files.imported(file, &origin.specifier)?;
    let exported = exported_constant(files, other, &origin.member)?;
    if !values.program.sealed(other, &exported) {
        return None;
    }
    variable(values, other, &exported, depth)
}

fn exported_constant(files: &Files<'_>, file: FileId, name: &str) -> Option<Binding> {
    let index = files.index(file);
    index
        .scopes
        .module()
        .bindings
        .iter()
        .filter(|binding| binding.name == name)
        .filter(|binding| matches!(binding.kind, BindingKind::Constant | BindingKind::Variable))
        .filter(|binding| binding.has(BindingFlag::Const))
        .find(|binding| declaration_of(files, file, binding).is_some_and(|declaration| files.exported(file, declaration)))
        .cloned()
}

/// The position of a parameter and the calls of its function, when the function is a private
/// declaration whose every use is a call.
fn calls<'a>(files: &Files<'a>, file: FileId, parameter: &Binding) -> Option<(usize, Vec<Call<'a>>)> {
    if parameter.kind != BindingKind::Parameter || parameter.has(BindingFlag::Destructured) {
        return None;
    }
    let name = files.name_at(file, parameter.declaration)?;
    let function = enclosing(files, file, name)?;
    let binding = function_binding(files, file, function)?;
    let index = index_of(&parameters(function)?, parameter.declaration)?;
    if binding.has(BindingFlag::Exported) || files.exported(file, function) || reads(function, "arguments") {
        return None;
    }
    let mut sites = Vec::new();
    let scopes = files.index(file).scopes.clone();
    for use_site in scopes.uses_of(&binding) {
        if use_site.span.start_offset() == binding.declaration.start_offset() {
            continue;
        }
        sites.push(call_of(files, file, use_site.span)?);
    }
    (!sites.is_empty()).then_some((index, sites))
}

fn reads(node: &SyntaxNode, name: &str) -> bool {
    if node.children.is_empty() {
        return text(node) == name;
    }
    node.children.iter().any(|child| reads(child, name))
}

/// The call whose callee is the name at `span`.
fn call_of<'a>(files: &Files<'a>, file: FileId, span: Span) -> Option<Call<'a>> {
    let mut node = files.name_at(file, span);
    for _ in 0..CALL_LEVELS {
        node = node.and_then(|current| files.parent(file, current));
    }
    let expression = node.filter(|candidate| shapes::name(candidate).is_some())?;
    let parent = files.parent(file, expression)?;
    shapes::call(parent).filter(|call| ptr::eq(call.callee, expression))
}

fn enclosing<'a>(files: &Files<'a>, file: FileId, token: &SyntaxNode) -> Option<&'a SyntaxNode> {
    let mut node = files.parent(file, token);
    while let Some(current) = node {
        if current.kind == FUNCTION {
            return Some(current);
        }
        if OTHER_FUNCTIONS.contains(&current.kind.as_str()) {
            return None;
        }
        node = files.parent(file, current);
    }
    None
}

fn function_binding(files: &Files<'_>, file: FileId, function: &SyntaxNode) -> Option<Binding> {
    let name = first_of(&parts(function), "identifier")?;
    let token = first_identifier(name)?;
    files
        .bindings(file)
        .into_iter()
        .find(|binding| binding.kind == BindingKind::Function && binding.declaration.start_offset() == token.span.start_offset())
}

/// The parameter binding at `index` of the function declaration that `callee` names.
pub(super) fn parameter_for(files: &Files<'_>, file: FileId, callee: &SyntaxNode, index: usize) -> Option<Binding> {
    let function = shapes::name(callee)
        .and_then(|token| files.binding_of(file, token))
        .filter(|binding| binding.kind == BindingKind::Function)?;
    let declaration = files
        .name_at(file, function.declaration)
        .and_then(|name| files.parent(file, name))
        .and_then(|node| files.parent(file, node))
        .filter(|node| node.kind == FUNCTION)?;
    let token = first_identifier(*parameters(declaration)?.get(index)?)?;
    files
        .bindings(file)
        .into_iter()
        .find(|binding| binding.kind == BindingKind::Parameter && binding.declaration.start_offset() == token.span.start_offset())
}

/// The parameters of a function, none when one has a default, a rest or a pattern.
fn parameters(function: &SyntaxNode) -> Option<Vec<&SyntaxNode>> {
    let mut found = Vec::new();
    collect(function, &mut found);
    found
        .iter()
        .all(|parameter| ["=", "...", "{", "["].iter().all(|token| !has_token(parameter, token)))
        .then_some(found)
}

fn collect<'x>(node: &'x SyntaxNode, found: &mut Vec<&'x SyntaxNode>) {
    for child in &node.children {
        if matches!(child.kind.as_str(), "parameter" | "formalParameterArg") {
            found.push(child);
        } else if matches!(child.kind.as_str(), "parameterList" | "formalParameterList" | "callSignature") {
            collect(child, found);
        }
    }
}

fn has_token(node: &SyntaxNode, token: &str) -> bool {
    if node.kind == "typeAnnotation" {
        return false;
    }
    if node.children.is_empty() {
        return text(node) == token;
    }
    node.children.iter().any(|child| has_token(child, token))
}

fn index_of(parameters: &[&SyntaxNode], declaration: Span) -> Option<usize> {
    parameters.iter().position(|parameter| {
        parameter.span.start_offset() <= declaration.start_offset() && declaration.end_offset() <= parameter.span.end_offset()
    })
}
