//! Names that always hold one fixed collection or constant.

use super::super::syntax::{children, first_of_kind, is_identifier, leaves, text, tokens, words};
use super::guards::fixed_value;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;

const BINDERS: [&str; 7] = ["for", "as", "def", "class", "import", "global", "nonlocal"];
const COMPARISONS: [&str; 4] = ["==", "!=", "<=", ">="];
const WORDS: [&str; 7] = ["frozenset", "set", "tuple", "list", "True", "False", "None"];
const PUNCTUATION: [&str; 9] = ["[", "]", "(", ")", "{", "}", ",", ":", "-"];
const REQUEST_WORDS: [&str; 4] = ["request", "args", "form", "json"];

static CONSTANT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r#"^(?:[rRbBuU]{0,2}(?:'[^{]*'|"[^{]*")|[0-9][A-Za-z0-9_.]*)$"#).ok()
});

/// Whether `token` is a string or number literal with no `{`.
#[must_use]
pub fn is_constant(token: &str) -> bool {
    CONSTANT
        .as_ref()
        .is_some_and(|pattern| pattern.is_match(token))
}

/// The names bound once, to a fixed collection.
#[must_use]
pub fn of(tree: &SyntaxNode) -> HashSet<String> {
    let mut bound = HashMap::new();
    let mut fixed = HashSet::new();
    let definitions = definitions_of(tree);
    walk(tree, &mut bound, &mut fixed, &definitions);
    count_rebinds(tree, &mut bound);
    fixed.retain(|name| bound.get(name).copied().unwrap_or(0) == 1);
    fixed
}

/// How many times each name is bound; two means more than once.
#[must_use]
pub fn bindings(tree: &SyntaxNode) -> HashMap<String, i32> {
    let mut bound = HashMap::new();
    let definitions = definitions_of(tree);
    walk(tree, &mut bound, &mut HashSet::new(), &definitions);
    count_rebinds(tree, &mut bound);
    bound
}

/// Whether `tokens` spell a fixed literal collection.
#[must_use]
pub fn is_fixed(tokens: &[String]) -> bool {
    fixed_tokens(tokens, &HashSet::new())
}

fn merge(bound: &mut HashMap<String, i32>, name: &str, count: i32) {
    *bound.entry(name.to_owned()).or_insert(0) += count;
}

fn definitions_of(tree: &SyntaxNode) -> HashSet<String> {
    let mut out = HashSet::new();
    collect_definitions(tree, &mut out);
    out
}

fn collect_definitions(node: &SyntaxNode, out: &mut HashSet<String>) {
    for child in &node.children {
        if child.kind == "funcdef" || child.kind == "classdef" {
            if let Some(name) = first_of_kind(child, "name")
                && let Some(first) = tokens(name).first()
            {
                out.insert(text(first).to_owned());
            }
        } else {
            collect_definitions(child, out);
        }
    }
}

fn count_rebinds(tree: &SyntaxNode, bound: &mut HashMap<String, i32>) {
    let all = words(tree);
    for (index, token) in all.iter().enumerate() {
        if is_identifier(token) && rebinds(&all, index) {
            merge(bound, token, 2);
        }
    }
}

fn walk(
    node: &SyntaxNode,
    bound: &mut HashMap<String, i32>,
    fixed: &mut HashSet<String>,
    definitions: &HashSet<String>,
) {
    if node.kind == "expr_stmt" {
        assignment(node, bound, fixed, definitions);
    } else if node.kind == "for_stmt" || node.kind == "with_item" {
        for word in words(node).iter().filter(|word| is_identifier(word)) {
            merge(bound, word, 2);
        }
    }
    for child in &node.children {
        walk(child, bound, fixed, definitions);
    }
}

fn assignment(
    node: &SyntaxNode,
    bound: &mut HashMap<String, i32>,
    fixed: &mut HashSet<String>,
    definitions: &HashSet<String>,
) {
    let parts = &node.children;
    for index in 1..parts.len().saturating_sub(1) {
        if text(&parts[index]) != "=" {
            continue;
        }
        let target = words(&parts[index - 1]);
        let single = target.len() == 1 && is_identifier(&target[0]);
        for name in target.iter().filter(|name| is_identifier(name)) {
            merge(bound, name, if single { 1 } else { 2 });
        }
        let last = &parts[parts.len() - 1];
        if single && index == parts.len() - 2 && fixed_tokens(&words(last), definitions) {
            fixed.insert(target[0].clone());
        }
    }
}

fn rebinds(all: &[String], index: usize) -> bool {
    let next = all.get(index + 1).map_or("", String::as_str);
    let previous = if index > 0 {
        all[index - 1].as_str()
    } else {
        ""
    };
    BINDERS.contains(&previous)
        || next == ":="
        || next.chars().count() > 1 && next.ends_with('=') && !COMPARISONS.contains(&next)
}

/// Whether `tokens` are one literal collection or the names of a directory listing.
#[must_use]
pub fn fixed_tokens(tokens: &[String], definitions: &HashSet<String>) -> bool {
    !tokens.is_empty() && (is_literal(tokens, definitions) || is_directory_names(tokens))
}

fn is_literal(tokens: &[String], definitions: &HashSet<String>) -> bool {
    let first = tokens[0].as_str();
    (0..tokens.len()).all(|index| is_constant_at(tokens, index, definitions))
        && (matches!(first, "[" | "(" | "{") || WORDS.contains(&first))
}

fn is_constant_at(tokens: &[String], index: usize, definitions: &HashSet<String>) -> bool {
    let token = tokens[index].as_str();
    PUNCTUATION.contains(&token)
        || WORDS.contains(&token)
        || definitions.contains(token)
        || is_constant(token)
        || token == "lambda"
        || is_lambda_keyword(tokens, index)
}

fn is_lambda_keyword(tokens: &[String], index: usize) -> bool {
    let token = tokens[index].as_str();
    let keyword = tokens.get(index + 1).is_some_and(|next| next == "=");
    (token == "=" || keyword && is_identifier(token)) && lambda_before(tokens, index)
}

fn lambda_before(tokens: &[String], index: usize) -> bool {
    for back in (0..index).rev() {
        match tokens[back].as_str() {
            "lambda" => return true,
            "," | "{" => return false,
            _ => {}
        }
    }
    false
}

fn is_directory_names(tokens: &[String]) -> bool {
    tokens[0] == "["
        && tokens.iter().any(|token| token == "listdir")
        && !tokens
            .iter()
            .any(|token| REQUEST_WORDS.contains(&token.as_str()))
}

/// The `name()` calls of top-level functions that return only fixed values: a literal, a fixed
/// collection or a name of the program's configuration (a dotted name, or one indexed by a
/// literal key) that no parameter or local of the function can change.
#[must_use]
pub fn fixed_calls(tree: &SyntaxNode, fixed: &HashSet<String>) -> HashSet<String> {
    let mut calls = HashSet::new();
    for statement in leaves(tree) {
        let definition = if statement.kind == "decorated" {
            first_of_kind(statement, "funcdef").unwrap_or(statement)
        } else {
            statement
        };
        if definition.kind != "funcdef" {
            continue;
        }
        let name = first_of_kind(definition, "name").and_then(|n| tokens(n).first().map(|t| text(t).to_owned()));
        if let (Some(name), Some(block)) = (name, children(definition, "block").first().copied())
            && returns_fixed(definition, block, fixed)
        {
            calls.insert(format!("{name}()"));
        }
    }
    calls
}

fn returns_fixed(definition: &SyntaxNode, block: &SyntaxNode, fixed: &HashSet<String>) -> bool {
    let mut bound: HashSet<String> = bindings(block).into_keys().collect();
    for parameters in children(definition, "parameters") {
        bound.extend(words(parameters).into_iter().filter(|word| is_identifier(word)));
    }
    let mut returned = Vec::new();
    collect_returns(block, &mut returned);
    !returned.is_empty()
        && returned.iter().all(|statement| {
            let all = words(statement);
            let value = &all[1.min(all.len())..];
            is_fixed_value(value, &bound, fixed)
        })
}

fn collect_returns<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    for child in &node.children {
        match child.kind.as_str() {
            "return_stmt" => found.push(child),
            "funcdef" | "classdef" | "lambdef" | "lambdef_nocond" => {}
            _ => collect_returns(child, found),
        }
    }
}

fn is_fixed_value(value: &[String], bound: &HashSet<String>, fixed: &HashSet<String>) -> bool {
    if value.is_empty() {
        return false;
    }
    let named = value.len() == 1 && fixed.contains(&value[0]) && !bound.contains(&value[0]);
    named || fixed_tokens(value, &HashSet::new()) || fixed_value(value, bound) || is_configured_key(value, bound)
}

/// `a.b["KEY"]` or `a.b.get("KEY")`: one key of a configuration object, named by a literal.
fn is_configured_key(value: &[String], bound: &HashSet<String>) -> bool {
    let open = value.iter().position(|token| token == "[");
    let Some(at) = open else { return false };
    let closed = value.last().is_some_and(|last| last == "]");
    let key = value[at + 1..value.len().saturating_sub(1)].iter().all(|token| is_constant(token));
    closed && key && at + 2 < value.len() && fixed_value(&value[..at], bound)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens_of(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_owned).collect()
    }

    fn names(list: &[&str]) -> HashSet<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    fn fixed_value_of(text: &str, bound: &[&str], fixed: &[&str]) -> bool {
        is_fixed_value(&tokens_of(text), &names(bound), &names(fixed))
    }

    #[test]
    fn a_value_with_no_tokens_is_not_fixed() {
        assert!(!is_fixed_value(&[], &names(&[]), &names(&[])));
    }

    #[test]
    fn a_literal_a_collection_or_a_dotted_name_is_fixed() {
        assert!(fixed_value_of("\"text\"", &[], &[]));
        assert!(fixed_value_of("( \"a\" , \"b\" )", &[], &[]));
        assert!(fixed_value_of("settings . ROOT", &[], &[]));
    }

    #[test]
    fn a_name_that_holds_a_fixed_collection_is_fixed_even_when_it_is_named_like_a_request_part() {
        assert!(fixed_value_of("args", &[], &["args"]));
        assert!(!fixed_value_of("args", &["args"], &["args"]));
        assert!(!fixed_value_of("args", &[], &[]));
    }

    #[test]
    fn a_sum_of_names_is_not_fixed_whatever_its_first_name_is() {
        assert!(!fixed_value_of("x + y", &[], &["x"]));
        assert!(!fixed_value_of("x + y", &[], &[]));
        assert!(!fixed_value_of("request . args", &[], &[]));
    }

    #[test]
    fn a_key_of_the_configuration_given_by_a_literal_is_fixed() {
        assert!(fixed_value_of("settings . files [ \"ROOT\" ]", &[], &[]));
        assert!(!fixed_value_of("settings . files [ name ]", &[], &[]));
        assert!(!fixed_value_of("settings . files [ \"ROOT\" ]", &["settings"], &[]));
    }

    fn configured(text: &str, bound: &[&str]) -> bool {
        is_configured_key(&tokens_of(text), &names(bound))
    }

    #[test]
    fn an_index_with_a_literal_key_on_a_dotted_name_is_a_configured_key() {
        assert!(configured("a . b [ \"KEY\" ]", &[]));
        assert!(configured("a . b [ 3 ]", &[]));
    }

    #[test]
    fn a_value_with_no_index_is_no_configured_key() {
        assert!(!configured("a . b", &[]));
        assert!(!configured("a . b ( \"KEY\" )", &[]));
    }

    #[test]
    fn an_index_that_is_not_closed_at_the_end_is_no_configured_key() {
        assert!(!configured("a . b [ \"KEY\" )", &[]));
        assert!(!configured("a . b [ \"KEY\" ] . c", &[]));
    }

    #[test]
    fn an_index_with_a_name_or_no_key_is_no_configured_key() {
        assert!(!configured("a . b [ key ]", &[]));
        assert!(!configured("a . b [ ]", &[]));
        assert!(!configured("a . b [ \"KEY\" , key ]", &[]));
    }

    #[test]
    fn an_index_on_a_name_the_function_binds_is_no_configured_key() {
        assert!(!configured("a . b [ \"KEY\" ]", &["a"]));
        assert!(!configured("a . b ( ) [ \"KEY\" ]", &[]));
    }
}
