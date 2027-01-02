//! Code-style rules of the .NET analyzers that the syntax tree decides: the order of modifiers, a
//! switch statement that is a switch expression, a throw expression, a tuple swap, a nested property
//! pattern, a prefixed `cref` and a duplicated indexed initializer. Each function lists the spans to
//! report.

use crate::domain::declared::modifiers;
use crate::domain::modern::{mentions, pairs, single_variable, statement};
use crate::domain::syntax::{child, children, contains, has_token, is_assignment, sole_descendant, text, tokens};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("modifiers-out-of-order", modifiers_out_of_order),
    ("throw-expression-preferred", throw_expression_preferred),
    ("tuple-swap-preferred", tuple_swap_preferred),
    ("switch-expression-preferred", switch_expression_preferred),
    ("property-pattern-simplifiable", property_pattern_simplifiable),
    ("cref-prefix-in-documentation", cref_prefix_in_documentation),
    ("duplicate-indexed-element-initialization", duplicate_indexed_element_initialization),
];

/// The statements of a swap through a temporary: save, overwrite, restore.
const SWAP_STATEMENTS: usize = 3;

/// The children of `return value;`.
const RETURN_VALUE_PARTS: usize = 3;

/// The fewest sections of a `switch` statement worth a switch expression.
const MIN_SWITCH_SECTIONS: usize = 3;

const MODIFIER_ORDER: [&str; 17] = [
    "public", "private", "protected", "internal", "file", "static", "extern", "new", "virtual", "abstract", "sealed",
    "override", "readonly", "unsafe", "required", "volatile", "async",
];

fn all_nodes<'a>(node: &'a SyntaxNode, kinds: &[&str], found: &mut Vec<&'a SyntaxNode>) {
    if kinds.contains(&node.kind.as_str()) {
        found.push(node);
    }
    node.children.iter().for_each(|c| all_nodes(c, kinds, found));
}

fn nodes<'a>(root: &'a SyntaxNode, kinds: &[&str]) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    all_nodes(root, kinds, &mut found);
    found
}

/// IDE0036: the modifiers of a declaration are not in the order `public private protected internal
/// file static extern new virtual abstract sealed override readonly unsafe required volatile async`;
/// modifiers outside the list may stand anywhere.
#[must_use]
pub fn modifiers_out_of_order(root: &SyntaxNode) -> Vec<Span> {
    nodes(root, &["type_declaration", "member_declaration"])
        .into_iter()
        .filter(|holder| {
            let ranks: Vec<usize> = modifiers(holder).iter().filter_map(|m| MODIFIER_ORDER.iter().position(|o| o == m)).collect();
            ranks.windows(2).any(|w| w[0] > w[1])
        })
        .filter_map(|holder| child(holder, "modifier").map(|m| m.span))
        .collect()
}

fn embedded(node: &SyntaxNode) -> Option<&SyntaxNode> {
    node.children.iter().rev().find(|c| c.kind == "embedded_statement")
}

/// Whether the body of an `if` is a single `throw` statement, with or without braces.
fn is_single_throw(body: &SyntaxNode) -> bool {
    let toks = tokens(body);
    let Some(block) = child(body, "block") else {
        return toks.first().is_some_and(|t| t == "throw") && toks.iter().filter(|t| *t == ";").count() == 1;
    };
    child(block, "statement_list").is_some_and(|l| l.children.len() == 1)
        && toks.get(1).is_some_and(|t| t == "throw")
}

/// The variable a condition compares with `null`: `v == null`, `null == v` or `v is null`.
fn null_checked(condition: &SyntaxNode) -> Option<String> {
    let toks = tokens(condition);
    match toks.as_slice() {
        [v, op, null] if (op == "==" || op == "is") && null == "null" && is_name(v) => Some(v.clone()),
        [null, op, v] if op == "==" && null == "null" && is_name(v) => Some(v.clone()),
        _ => None,
    }
}

fn is_name(token: &str) -> bool {
    token.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && token.chars().all(|c| c.is_alphanumeric() || c == '_')
}

fn assignment_of(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    child(statement, "statement_expression")
        .and_then(|e| sole_descendant(e, "expression"))
        .filter(|e| is_assignment(e) && text(&e.children[1]) == "=")
}

/// IDE0016: `if (v == null) throw ...;` followed by an assignment of `v`.
#[must_use]
pub fn throw_expression_preferred(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    pairs(root, &mut found);
    found
        .into_iter()
        .filter(|(first, next)| {
            first.kind == "if_statement"
                && !has_token(first, "else")
                && child(first, "boolean_expression").and_then(null_checked).is_some_and(|v| {
                    embedded(first).is_some_and(is_single_throw)
                        && assignment_of(next).is_some_and(|a| {
                            tokens(&a.children[2]) == [v.clone()] && tokens(&a.children[0]) != [v.clone()]
                        })
                })
        })
        .map(|(first, _)| first.span)
        .collect()
}

/// A side of a swap: names, members and indexers by a constant, without calls or side effects.
fn is_plain_place(tokens: &[String]) -> bool {
    !tokens.is_empty() && tokens.iter().all(|t| !matches!(t.as_str(), "(" | ")" | "++" | "--" | "=" | "new" | "?"))
}

/// IDE0180: `var t = a; a = b; b = t;` with `t` unused afterwards.
#[must_use]
pub fn tuple_swap_preferred(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    swaps(root, &mut found);
    found
}

fn swaps(node: &SyntaxNode, found: &mut Vec<Span>) {
    for index in 0..node.children.len().saturating_sub(2) {
        let [first, second, third] = [0, 1, 2].map(|k| statement(&node.children[index + k]));
        if is_swap(first, second, third) && !is_used_after(node, index + SWAP_STATEMENTS, first) {
            found.push(first.span);
        }
    }
    node.children.iter().for_each(|c| swaps(c, found));
}

fn is_swap(first: &SyntaxNode, second: &SyntaxNode, third: &SyntaxNode) -> bool {
    let Some((temporary, declarator)) = single_variable(first).filter(|_| first.kind == "declaration_statement") else {
        return false;
    };
    let Some(initializer) = child(declarator, "local_variable_initializer") else {
        return false;
    };
    let (Some(one), Some(two)) = (assignment_of(second), assignment_of(third)) else {
        return false;
    };
    let a = tokens(initializer);
    let b = tokens(&one.children[2]);
    is_plain_place(&a)
        && is_plain_place(&b)
        && a != b
        && tokens(&one.children[0]) == a
        && tokens(&two.children[0]) == b
        && tokens(&two.children[2]) == [temporary]
}

fn is_used_after(parent: &SyntaxNode, from: usize, declaration: &SyntaxNode) -> bool {
    let Some((temporary, _)) = single_variable(declaration) else {
        return true;
    };
    parent.children.iter().skip(from).any(|c| mentions(c, &temporary))
}

fn switch_sections(switch: &SyntaxNode) -> Vec<&SyntaxNode> {
    child(switch, "switch_block").map(|b| children(b, "switch_section").collect()).unwrap_or_default()
}

/// The statements of a switch section, without the wrappers.
fn section_statements(section: &SyntaxNode) -> Vec<&SyntaxNode> {
    child(section, "statement_list").map(|l| l.children.iter().map(statement).collect()).unwrap_or_default()
}

fn is_throw(statement: &SyntaxNode) -> bool {
    tokens(statement).first().is_some_and(|t| t == "throw")
}

fn is_default(section: &SyntaxNode) -> bool {
    children(section, "switch_label").any(|l| has_token(l, "default"))
}

/// What a section yields.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Yield {
    /// A return.
    Return,
    /// An assignment to a target, followed by `break`.
    Assign(Vec<String>),
}

/// What a section yields, or `None` when it is neither a return nor an assignment and `break`.
fn arm(section: &SyntaxNode) -> Option<Yield> {
    let body = section_statements(section);
    match body.as_slice() {
        [only] if only.kind == "return_statement" && only.children.len() == RETURN_VALUE_PARTS => Some(Yield::Return),
        [assign, brk] if brk.kind == "break_statement" => {
            let target = tokens(&assignment_of(assign)?.children[0]);
            is_plain_place(&target).then_some(Yield::Assign(target))
        }
        _ => None,
    }
}

/// IDE0066: every section of a switch statement with a `default` returns a value, or assigns the same
/// variable and breaks, or throws.
#[must_use]
pub fn switch_expression_preferred(root: &SyntaxNode) -> Vec<Span> {
    nodes(root, &["switch_statement"])
        .into_iter()
        .filter(|switch| {
            let sections = switch_sections(switch);
            let arms: Vec<_> = sections.iter().filter(|s| !section_statements(s).iter().all(|st| is_throw(st)) || section_statements(s).is_empty()).map(|s| arm(s)).collect();
            let kinds: BTreeSet<Yield> = arms.iter().flatten().cloned().collect();
            sections.len() >= MIN_SWITCH_SECTIONS && sections.iter().any(|s| is_default(s)) && arms.len() >= 2 && arms.iter().all(Option::is_some) && kinds.len() == 1
        })
        .map(|switch| switch.span)
        .collect()
}

fn subpatterns(property_pattern: &SyntaxNode) -> Vec<&SyntaxNode> {
    child(property_pattern, "property_subpattern")
        .and_then(|s| child(s, "subpatterns"))
        .map(|l| children(l, "subpattern").collect())
        .unwrap_or_default()
}

/// The property pattern a `pattern` is, when it is nothing but `{ ... }`.
fn bare_property_pattern(pattern: &SyntaxNode) -> Option<&SyntaxNode> {
    let found = sole_descendant(pattern, "property_pattern")?;
    (found.children.len() == 1).then_some(found)
}

/// IDE0170: `{ A: { B: 1 } }`, a subpattern whose pattern is a property pattern with one subpattern.
#[must_use]
pub fn property_pattern_simplifiable(root: &SyntaxNode) -> Vec<Span> {
    let candidates: Vec<&SyntaxNode> = nodes(root, &["subpattern"])
        .into_iter()
        .filter(|s| {
            child(s, "pattern")
                .and_then(bare_property_pattern)
                .is_some_and(|inner| subpatterns(inner).len() == 1)
        })
        .collect();
    candidates
        .iter()
        .filter(|c| !candidates.iter().any(|o| !std::ptr::eq(*o, **c) && contains(&o.span, &c.span)))
        .map(|c| c.span)
        .collect()
}

/// CA1200: a `cref` of a documentation comment starts with a prefix such as `T:` or `M:`.
#[must_use]
pub fn cref_prefix_in_documentation(root: &SyntaxNode) -> Vec<Span> {
    nodes(root, &["comment"])
        .into_iter()
        .filter(|c| {
            let body = text(c);
            (body.starts_with("///") || body.starts_with("/**")) && has_prefixed_cref(&body)
        })
        .map(|c| c.span)
        .collect()
}

fn has_prefixed_cref(body: &str) -> bool {
    body.match_indices("cref=").any(|(at, key)| {
        let mut rest = body[at + key.len()..].chars();
        let quote = rest.next();
        let prefix = rest.next();
        matches!(quote, Some('"' | '\'')) && prefix.is_some_and(|c| c.is_ascii_uppercase() || c == '!') && rest.next() == Some(':')
    })
}

/// CA2244: an initializer sets the same constant index twice; each earlier set is reported.
#[must_use]
pub fn duplicate_indexed_element_initialization(root: &SyntaxNode) -> Vec<Span> {
    nodes(root, &["array_initializer", "object_initializer"])
        .into_iter()
        .flat_map(|initializer| {
            let keyed: Vec<(String, Span)> = own_elements(initializer)
                .into_iter()
                .filter_map(|element| indexed_key(element).map(|k| (k, element.span)))
                .collect();
            keyed
                .iter()
                .enumerate()
                .filter(|(i, (key, _))| keyed[i + 1..].iter().any(|(later, _)| later == key))
                .map(|(_, (_, span))| *span)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The elements that belong to `initializer` itself: the search stops at a nested initializer, whose
/// elements are compared among themselves.
fn own_elements(initializer: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    initializer.children.iter().for_each(|node| collect_own(node, &mut found));
    found
}

fn collect_own<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if matches!(node.kind.as_str(), "array_initializer" | "object_initializer") {
        return;
    }
    if matches!(node.kind.as_str(), "variable_initializer" | "member_initializer") {
        found.push(node);
    }
    node.children.iter().for_each(|c| collect_own(c, found));
}

/// The text of the constant index of `[index] = value`, when it is a literal.
fn indexed_key(element: &SyntaxNode) -> Option<String> {
    if element.kind == "member_initializer" {
        return member_initializer_key(element);
    }
    let assignment = child(element, "expression").filter(|e| is_assignment(e))?;
    let collection = sole_descendant(&assignment.children[0], "collection_expression")?;
    let mut elements = children(collection, "collection_element");
    let only = elements.next().filter(|_| elements.next().is_none())?;
    let literal = child(only, "expression").and_then(|e| sole_descendant(e, "literal"))?;
    Some(text(literal))
}

/// The index of `[index] = value` in an object initializer, when it is one literal.
fn member_initializer_key(element: &SyntaxNode) -> Option<String> {
    let list = child(child(element, "initializer_target").filter(|t| has_token(t, "["))?, "argument_list")?;
    let mut arguments = children(list, "argument");
    let only = arguments.next().filter(|_| arguments.next().is_none())?;
    let literal = child(only, "argument_value")
        .and_then(|v| child(v, "expression"))
        .and_then(|e| sole_descendant(e, "literal"))?;
    Some(text(literal))
}
