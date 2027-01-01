//! The delegate of a lambda that `redundant-lambda` finds passed to a constructor: `new C(..)`,
//! `: base(..)` and `: this(..)`.
//!
//! A class this file declares is read from its declaration: one constructor must take that number of
//! arguments, with only plain parameters, and its parameter type is compared as written, with the
//! type parameters of the class replaced by the type arguments written at the call. For a class
//! declared elsewhere the facts list its constructors, so it must have exactly one and no member the
//! facts leave out; a parameter that names a type parameter of such a class is not listed. The base
//! class of `: base(..)` is read only from this file.

use super::library::{positional, type_of};
use super::redundant_lambda::{Ctx, Target, written_target};
use super::tree::TypeDecl;
use crate::domain::syntax::{child, children, has_token, text};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::TypeRef;

/// The `System` delegates with one parameter, which a written name stands for unless the file
/// declares a delegate of that name.
const DELEGATES: [&str; 4] = ["Func", "Action", "Predicate", "Converter"];

/// A class as a call names it: its simple name, the type arguments written for it, and the types
/// the facts give those arguments, when they do.
struct Created<'n> {
    name: String,
    written: Vec<Vec<String>>,
    types: Option<&'n TypeRef>,
}

/// The arguments of `new C(..)` and the node of the type they construct.
pub(super) fn creation(node: &SyntaxNode) -> Option<(&SyntaxNode, Vec<&SyntaxNode>)> {
    if node.kind != "object_creation_expression" {
        return None;
    }
    let created = child(node, "type_")?;
    let open = node.children.iter().position(|c| text(c) == "(")?;
    let close = node.children.iter().position(|c| text(c) == ")")?;
    Some((created, positional(node.children.get(open..=close)?)?))
}

/// The delegate of the argument at `position` of `new C(..)`.
pub(super) fn creation_target(created: &SyntaxNode, position: usize, count: usize, ctx: &Ctx<'_, '_>) -> Option<Target> {
    let (name, written) = named(&tokens(created))?;
    let class = Created { name, written, types: type_of(ctx.types, created) };
    match same_file_class(&class, ctx) {
        Some(declared) => declared_target(declared, &class, position, count, ctx),
        None => listed_target(created, position, count, ctx),
    }
}

/// The delegate of the argument at `position` of the `: base(..)` or `: this(..)` of a constructor of `owner`.
pub(super) fn initializer_target(owner: &TypeDecl<'_>, initializer: &SyntaxNode, position: usize, count: usize, ctx: &Ctx<'_, '_>) -> Option<Target> {
    let class = if has_token(initializer, "this") {
        let written = type_parameters(owner.node).into_iter().map(|name| vec![name]).collect();
        Created { name: owner.name.clone(), written, types: None }
    } else {
        let base = child(owner.node, "class_base")?.children.iter().find(|c| c.kind != ":" && text(c) != ":")?;
        let (name, written) = named(&tokens(base))?;
        Created { name, written, types: None }
    };
    declared_target(same_file_class(&class, ctx)?, &class, position, count, ctx)
}

pub(super) fn tokens(node: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    leaves(node, &mut found);
    found
}

fn leaves(node: &SyntaxNode, found: &mut Vec<String>) {
    if node.children.is_empty() {
        let token = text(node);
        // `>>` closes two lists of type arguments.
        match token.as_str() {
            ">>" => found.extend([">".to_owned(), ">".to_owned()]),
            _ => found.push(token),
        }
    }
    node.children.iter().for_each(|c| leaves(c, found));
}

/// The simple name and the type arguments of a written type such as `A.B<C, D<E>>`.
fn named(tokens: &[String]) -> Option<(String, Vec<Vec<String>>)> {
    let Some(open) = tokens.iter().position(|t| t == "<") else { return Some((tokens.last()?.clone(), Vec::new())) };
    let name = tokens.get(open.checked_sub(1)?)?.clone();
    let inner = tokens.get(open + 1..tokens.len() - 1).filter(|_| tokens.last().is_some_and(|t| t == ">"))?;
    let mut arguments = vec![Vec::new()];
    let mut depth = 0_i32;
    for token in inner {
        match token.as_str() {
            "<" | "(" | "[" => depth += 1,
            ">" | ")" | "]" => depth -= 1,
            "," if depth == 0 => {
                arguments.push(Vec::new());
                continue;
            }
            _ => {}
        }
        arguments.last_mut()?.push(token.clone());
    }
    (depth == 0).then_some((name, arguments))
}

fn type_parameters(declaration: &SyntaxNode) -> Vec<String> {
    let Some(list) = child(declaration, "type_parameter_list") else { return Vec::new() };
    list.children.iter().filter(|c| !matches!(text(c).as_str(), "<" | "," | ">")).filter_map(|c| tokens(c).pop()).collect()
}

/// The one declaration of this file that is all of the class: not `partial` and not another arity.
fn same_file_class<'d, 'a>(class: &Created<'_>, ctx: &Ctx<'d, 'a>) -> Option<&'d TypeDecl<'a>> {
    let mut found = ctx.declared.iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "record_declaration") && d.name == class.name && type_parameters(d.node).len() == class.written.len());
    let only = found.next()?;
    (found.next().is_none() && !only.mods.contains("partial")).then_some(only)
}

/// The parameters of a constructor, when it can take `count` arguments.
fn taking(constructor: &SyntaxNode, count: usize) -> Option<Vec<&SyntaxNode>> {
    let parameters: Vec<&SyntaxNode> = child(constructor, "parameter_list").map(|list| children(list, "parameter").collect()).unwrap_or_default();
    let optional = parameters.iter().filter(|p| child(p, "default_argument").is_some()).count();
    let open_ended = parameters.iter().any(|p| has_token(p, "params"));
    let fits = count + optional + usize::from(open_ended) >= parameters.len() && (count <= parameters.len() || open_ended);
    fits.then_some(parameters)
}

fn declared_target(declared: &TypeDecl<'_>, class: &Created<'_>, position: usize, count: usize, ctx: &Ctx<'_, '_>) -> Option<Target> {
    // The written types alone would decide without any fact of the file, which the rule does not do.
    // A primary constructor is one more constructor, which this does not read.
    if ctx.types.is_empty() || child(declared.node, "parameter_list").is_some() {
        return None;
    }
    let mut candidates = declared.members.iter().filter(|m| m.body.kind == "constructor_declaration").filter_map(|m| taking(m.body, count));
    let parameters = candidates.next()?;
    if candidates.next().is_some() || parameters.len() != count || parameters.iter().any(|p| p.children.len() != 2) {
        return None;
    }
    let parameter = child(parameters.get(position)?, "type_")?;
    let names = type_parameters(declared.node);
    let written = substituted(&tokens(parameter), &names, &class.written);
    let delegate = type_of(ctx.types, parameter).cloned().or_else(|| system_delegate(parameter, &names, class, ctx));
    let target = delegate.map_or(Target { delegate: None, signature: None, written: None }, |d| written_target(&d, ctx));
    Some(Target { written: Some(written), ..target })
}

/// `tokens` with each type parameter of the class replaced by the argument written for it.
fn substituted(tokens: &[String], names: &[String], arguments: &[Vec<String>]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for token in tokens {
        let qualified = found.last().is_some_and(|previous| previous == ".");
        match names.iter().position(|name| name == token).filter(|_| !qualified).and_then(|at| arguments.get(at)) {
            Some(argument) => found.extend(argument.iter().cloned()),
            None => found.push(token.clone()),
        }
    }
    found
}

/// The type of a `System` delegate whose arguments name type parameters of the class, when the facts
/// give every type the call writes for them.
fn system_delegate(parameter: &SyntaxNode, names: &[String], class: &Created<'_>, ctx: &Ctx<'_, '_>) -> Option<TypeRef> {
    let (head, _) = named(&tokens(parameter))?;
    let own = ctx.declared.iter().any(|d| d.node.kind == "delegate_declaration" && d.name == head);
    if own || !DELEGATES.contains(&head.as_str()) {
        return None;
    }
    let list = descendant(parameter, "type_argument_list")?;
    let arguments = list.children.iter().filter(|c| !matches!(text(c).as_str(), "<" | "," | ">"));
    let types = arguments.map(|argument| match names.iter().position(|name| *name == text(argument)) {
        Some(at) => class.types?.arguments.get(at).cloned(),
        None => type_of(ctx.types, argument).cloned(),
    });
    Some(TypeRef { name: format!("System.{head}"), arguments: types.collect::<Option<Vec<_>>>()?, array_depth: 0, primitive: false })
}

fn descendant<'n>(node: &'n SyntaxNode, kind: &str) -> Option<&'n SyntaxNode> {
    if node.kind == kind {
        return Some(node);
    }
    node.children.iter().find_map(|c| descendant(c, kind))
}

/// The one constructor the facts list for a class that another file declares.
fn listed_target(created: &SyntaxNode, position: usize, count: usize, ctx: &Ctx<'_, '_>) -> Option<Target> {
    let members = ctx.types.members_of(&created.span).filter(|m| m.unresolved_methods == 0)?;
    let mut constructors = members.methods.iter().filter(|m| m.name == ".ctor");
    let only = constructors.next()?;
    let plain = only.parameters.len() == count && only.parameter_modifiers.iter().all(Option::is_none) && !only.is_varargs;
    if constructors.next().is_some() || !plain {
        return None;
    }
    Some(written_target(only.parameters.get(position)?, ctx))
}

#[cfg(test)]
mod tests {
    use super::{named, substituted};

    fn words(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn the_type_arguments_of_a_written_type_are_split_at_the_commas_outside_brackets() {
        let (name, arguments) = named(&words("A . Rule < Func < int , int > , string >")).expect("generic");
        assert_eq!(name, "Rule");
        assert_eq!(arguments, [words("Func < int , int >"), words("string")]);
        assert_eq!(named(&words("A . Rule")).expect("plain"), ("Rule".to_owned(), Vec::new()));
    }

    #[test]
    fn a_type_parameter_is_replaced_by_its_argument_unless_it_is_qualified() {
        let found = substituted(&words("Func < TIn , N . TIn >"), &words("TIn"), &[words("T")]);
        assert_eq!(found, words("Func < T , N . TIn >"));
    }
}
