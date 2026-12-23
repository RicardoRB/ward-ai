//! The finders that read how the members of a class refer to each other: a property read before
//! its declaration has run, and an inner class that never reaches its outer class.
use super::{Options, child, has_modifier, has_token};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Certainty, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const POSTFIX: &str = "postfixUnaryExpression";
const OPERATION: &str = "postfixUnaryOperation";
/// The nodes whose code runs later than the declaration that holds them, or on its own names.
const DEFERRED: [&str; 5] = ["functionLiteral", "anonymousFunction", "objectLiteral", "classBody", "lambdaLiteral"];

/// The members of a class body, in order.
fn members(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    body.children
        .iter()
        .filter(|m| m.kind == "classMemberDeclaration")
        .filter_map(|m| m.children.first())
        .collect()
}

/// The name a property declares.
fn property_name(property: &SyntaxNode) -> Option<String> {
    child(property, "variableDeclaration").and_then(|v| child(v, "simpleIdentifier")).map(text)
}

/// Each name that `node` reads on its own, with its place: not a member of a receiver, not the name
/// of an argument, and not inside code that runs later. The names it declares go to `locals`.
fn plain_reads(node: &SyntaxNode, out: &mut Vec<(String, Span)>, locals: &mut BTreeSet<String>) {
    if DEFERRED.contains(&node.kind.as_str()) {
        return;
    }
    if node.kind == "variableDeclaration" {
        locals.extend(child(node, "simpleIdentifier").map(text));
    }
    for (index, part) in node.children.iter().enumerate() {
        let name_of_argument = node.kind == "valueArgument" && index == 0 && has_token(node, "=");
        if part.kind == "simpleIdentifier" {
            if !name_of_argument && node.kind != "variableDeclaration" {
                out.push((text(part), part.span));
            }
        } else if part.kind == POSTFIX && node.kind == OPERATION {
            // the name of a member is not a read of a property of the class
            part.children.iter().skip(1).for_each(|rest| plain_reads(rest, out, locals));
        } else {
            plain_reads(part, out, locals);
        }
    }
}

/// The reads of an initializer: what follows the `=` of a property, or an `init` block.
fn reads(member: &SyntaxNode) -> (Vec<(String, Span)>, BTreeSet<String>) {
    let mut out = Vec::new();
    let mut locals = BTreeSet::new();
    match member.kind.as_str() {
        "propertyDeclaration" if has_token(member, "=") && !has_token(member, "by") => {
            let start = member.children.iter().position(|c| text(c) == "=").unwrap_or(0);
            for part in &member.children[start + 1..] {
                plain_reads(part, &mut out, &mut locals);
            }
        }
        "anonymousInitializer" => plain_reads(member, &mut out, &mut locals),
        _ => {}
    }
    (out, locals)
}

fn later_names(list: &[&SyntaxNode], from: usize) -> BTreeSet<String> {
    list[from + 1..]
        .iter()
        .filter(|m| m.kind == "propertyDeclaration")
        .filter_map(|m| property_name(m))
        .collect()
}

/// The names of the primary constructor's parameters, which an initializer reads before any member.
fn constructor_parameters(class: &SyntaxNode) -> BTreeSet<String> {
    child(class, "primaryConstructor")
        .and_then(|constructor| child(constructor, "classParameters"))
        .into_iter()
        .flat_map(|list| list.children.iter())
        .filter(|p| p.kind == "classParameter")
        .filter_map(|p| child(p, "simpleIdentifier"))
        .map(text)
        .collect()
}

fn before_declaration(list: &[&SyntaxNode], shadowed: &BTreeSet<String>, options: &Options) -> Vec<RuleMatch> {
    let mut found = Vec::new();
    for (index, member) in list.iter().enumerate() {
        let later = later_names(list, index);
        let (names, locals) = reads(member);
        found.extend(
            names
                .into_iter()
                .filter(|(name, _)| later.contains(name) && !locals.contains(name) && !shadowed.contains(name))
                .map(|(name, at)| RuleMatch::at(at, options.say(&name))),
        );
    }
    found
}

/// A property whose initializer, or an `init` block, reads a property that the class declares
/// further down: it still holds its default value, and the read is a mistake.
#[must_use]
pub fn property_used_before_declaration(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "classBody") {
        let shadowed = visit.ancestors.last().map(|class| constructor_parameters(class)).unwrap_or_default();
        found.extend(before_declaration(&members(visit.node), &shadowed, options));
    }
    let top: Vec<&SyntaxNode> = root
        .children
        .iter()
        .filter(|c| c.kind == "topLevelObject")
        .filter_map(|c| c.children.first())
        .collect();
    found.extend(before_declaration(&top, &BTreeSet::new(), options));
    found
}

/// The names an inner class can reach in its outer class without saying `this@Outer`: its
/// properties, functions, companion members, and type parameters.
fn outer_names(outer: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for parameter in child(outer, "typeParameters").into_iter().flat_map(|l| l.children.iter()) {
        names.extend(child(parameter, "simpleIdentifier").map(text));
    }
    names.extend(constructor_parameters(outer));
    if let Some(body) = child(outer, "classBody") {
        collect_members(body, &mut names);
    }
    names
}

fn collect_members(body: &SyntaxNode, names: &mut BTreeSet<String>) {
    for member in members(body) {
        match member.kind.as_str() {
            "propertyDeclaration" => names.extend(property_name(member)),
            "functionDeclaration" => names.extend(child(member, "identifier").map(text)),
            "companionObject" => {
                if let Some(inner) = child(member, "classBody") {
                    collect_members(inner, names);
                }
            }
            _ => {}
        }
    }
}

/// Whether the class states the `inner` keyword; the text of an annotation on it does not count.
fn is_inner(class: &SyntaxNode) -> bool {
    child(class, "modifierList").is_some_and(|list| has_keyword(list, "inner"))
}

fn has_keyword(node: &SyntaxNode, word: &str) -> bool {
    match node.kind.as_str() {
        "annotation" => false,
        _ if node.children.is_empty() => leaf_text(node) == word,
        _ => node.children.iter().any(|c| has_keyword(c, word)),
    }
}

/// Whether a supertype of `class` is an `inner` class of the same `outer`: a class that extends it
/// needs the outer instance to build its supertype, so it cannot lose the keyword.
fn extends_inner_sibling(class: &SyntaxNode, outer: &SyntaxNode) -> bool {
    let Some(supers) = child(class, "delegationSpecifiers") else { return false };
    let inner_siblings: BTreeSet<String> = child(outer, "classBody")
        .map(members)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.kind == "classDeclaration" && is_inner(m))
        .filter_map(|m| child(m, "simpleIdentifier").map(text))
        .collect();
    leaves(supers).into_iter().any(|leaf| leaf.kind == "Identifier" && inner_siblings.contains(leaf_text(leaf)))
}

/// An `inner` class that never reads anything of its outer class. It is certain when the outer
/// class has no supertype that could give the inner class a member to read; a class of a hierarchy
/// is reported low.
#[must_use]
pub fn unnecessary_inner_class(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == "classDeclaration")
        .into_iter()
        .filter(|visit| is_inner(visit.node))
        .filter_map(|visit| {
            let outer = visit.ancestors.iter().rev().find(|a| a.kind == "classDeclaration")?;
            if extends_inner_sibling(visit.node, outer) {
                return None;
            }
            let own = child(visit.node, "simpleIdentifier").map(text).unwrap_or_default();
            let reaches = outer_names(outer);
            let outer_name = child(outer, "simpleIdentifier").map(text).unwrap_or_default();
            let used = leaves(visit.node)
                .into_iter()
                .any(|leaf| leaf.kind == "Identifier" && (reaches.contains(leaf_text(leaf)) || leaf_text(leaf) == outer_name));
            if used || has_modifier(outer, "inner") {
                return None;
            }
            let certainty = if child(outer, "delegationSpecifiers").is_some() { Certainty::Low } else { Certainty::High };
            Some(RuleMatch::at(visit.node.span, options.say(&own)).with_certainty(certainty))
        })
        .collect()
}
