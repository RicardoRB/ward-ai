//! `rust-too-many-methods`: an inherent `impl` block with more functions than the limit, not counting simple accessors.
//!
//! A simple accessor is a getter whose body is one field of `self`, directly or through nested fields (`self.x`,
//! `&self.x`, `&mut self.x`, `self.a.b`, `self.x.as_ref()`, `self.a.x.as_deref()`), a setter whose body only assigns one
//! such field from a parameter (`self.x = v;`, `self.a.x = v;`), or a builder setter that does that and returns `self`.
//! A call in the chain (`self.io.local_addr()`) makes the function a real method. Trait impls are never counted, and neither
//! are consts, types and macro calls of the impl. Each `impl` block is counted on its own.
use crate::domain::trees::{child, children, text};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The checks of this module, by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([(
        "rust-too-many-methods".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            Ok(BuiltCheck::Unit(Box::new(TooManyMethods { max: body.integer("max")?, message: body.required("message")? })))
        }),
    )])
}

struct TooManyMethods {
    max: usize,
    message: String,
}

impl RuleCheck for TooManyMethods {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        self.visit(root, &mut found);
        found
    }
}

impl TooManyMethods {
    fn visit(&self, node: &SyntaxNode, found: &mut Vec<RuleMatch>) {
        if node.kind == "inherentImpl" {
            let count = children(node, "associatedItem").filter_map(|item| child(item, "function_")).filter(|function| !is_accessor(function)).count();
            if count > self.max {
                let message = self.message.replace("{value}", &count.to_string()).replace("{max}", &self.max.to_string());
                found.push(RuleMatch::at(node.span, message));
            }
        }
        node.children.iter().for_each(|part| self.visit(part, found));
    }
}

fn is_accessor(function: &SyntaxNode) -> bool {
    let Some(body) = child(function, "blockExpression") else { return false };
    let mut tokens = Vec::new();
    for part in body.children.iter().filter(|part| part.kind != "'{'" && part.kind != "'}'") {
        leaves(part, &mut tokens);
    }
    let tokens: Vec<&str> = tokens.iter().map(String::as_str).collect();
    is_getter(&tokens) || is_setter(&tokens, &parameters(function))
}

fn leaves(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.children.is_empty() {
        out.push(text(node));
    } else {
        node.children.iter().for_each(|part| leaves(part, out));
    }
}

/// The names the parameters of `function` bind.
fn parameters(function: &SyntaxNode) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(list) = child(function, "functionParameters") {
        children(list, "functionParam").for_each(|param| bound_names(param, &mut names));
    }
    names
}

fn bound_names(node: &SyntaxNode, names: &mut Vec<String>) {
    if node.kind == "identifierPattern" {
        names.push(text(node));
    } else if node.kind != "type_" {
        node.children.iter().for_each(|part| bound_names(part, names));
    }
}

fn is_getter(tokens: &[&str]) -> bool {
    let mut rest = tokens;
    if let ["&", tail @ ..] = rest {
        rest = tail;
        if let ["mut", tail @ ..] = rest {
            rest = tail;
        }
    }
    let Some((fields, tail)) = self_fields(rest) else { return false };
    matches!((fields.as_slice(), tail.as_slice()), (_, []) | ([_, .., "as_ref" | "as_deref"], ["(", ")"]))
}

fn is_setter(tokens: &[&str], parameters: &[String]) -> bool {
    let Some((_, tail)) = self_fields(tokens) else { return false };
    match tail.as_slice() {
        ["=", value, ";", tail @ ..] => parameters.iter().any(|name| name == value) && matches!(tail, [] | ["self"]),
        _ => false,
    }
}

/// The names of `self . a . b ...` at the start of `tokens` and the tokens after the chain; `None` without `self . name`.
/// A method call in the chain leaves its name among the names and `(` first in the rest.
fn self_fields<'a>(tokens: &[&'a str]) -> Option<(Vec<&'a str>, Vec<&'a str>)> {
    let ["self", rest @ ..] = tokens else { return None };
    let mut names = Vec::new();
    let mut at = 0;
    while let [".", name, ..] = &rest[at..] {
        if !is_field(name) {
            break;
        }
        names.push(*name);
        at += 2;
    }
    (!names.is_empty()).then(|| (names, rest[at..].to_vec()))
}

fn is_field(token: &str) -> bool {
    token.chars().all(|c| c.is_alphanumeric() || c == '_') && !token.is_empty() && token != "self"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(text: &str) -> Vec<&str> {
        text.split(' ').collect()
    }

    #[test]
    fn a_getter_is_one_field_of_self_possibly_borrowed() {
        for body in ["self . x", "& self . x", "& mut self . x", "self . 0", "self . x . as_ref ( )", "self . x . as_deref ( )", "self . a . b", "& self . a . b . c", "& mut self . a . b", "self . a . b . as_ref ( )"] {
            assert!(is_getter(&tokens(body)), "{body}");
        }
        for body in ["self . x + 1", "self . x . len ( )", "x", "self . x . clone ( )", "self . io . local_addr ( )", "self . a . b . len ( )"] {
            assert!(!is_getter(&tokens(body)), "{body}");
        }
    }

    #[test]
    fn a_setter_assigns_one_field_from_a_parameter_and_may_return_self() {
        let parameters = vec!["v".to_owned()];
        assert!(is_setter(&tokens("self . x = v ;"), &parameters));
        assert!(is_setter(&tokens("self . x = v ; self"), &parameters));
        assert!(!is_setter(&tokens("self . x = w ;"), &parameters));
        assert!(!is_setter(&tokens("self . x = v ; self . y = v ;"), &parameters));
        assert!(!is_setter(&tokens("self . x = v ; other"), &parameters));
        assert!(is_setter(&tokens("self . a . x = v ; self"), &parameters));
        assert!(is_setter(&tokens("self . a . b . x = v ;"), &parameters));
        assert!(!is_setter(&tokens("self . a . x = Arc :: new ( v ) ;"), &parameters));
        assert!(!is_setter(&tokens("self . a . set ( v ) ;"), &parameters));
    }

    #[test]
    fn a_field_is_one_name_of_letters_digits_and_underscores_other_than_self() {
        for token in ["x", "_y", "0", "x1", "Ünï"] {
            assert!(is_field(token), "{token}");
        }
        for token in ["", "self", "x.y", "x-y", "(", "&", "a b"] {
            assert!(!is_field(token), "{token}");
        }
    }
}
