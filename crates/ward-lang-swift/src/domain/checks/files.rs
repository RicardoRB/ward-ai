//! Checks of what a file declares and of how a statement or a call is laid out over its lines.
use super::trees::{attribute_name, child, compact, descendants, end_line, has_token, leaves};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const TYPE_KINDS: [&str; 4] = [
    "class_declaration",
    "struct_declaration",
    "enum_declaration",
    "protocol_declaration",
];

/// The declarations at the top level of the file, in source order.
fn top_declarations(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_top(root, &mut found);
    found
}

fn collect_top<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for part in &node.children {
        match part.kind.as_str() {
            "statement" => found.extend(child(part, "declaration").and_then(|d| d.children.first())),
            "statements" | "statements_impl" => collect_top(part, found),
            _ => {}
        }
    }
}

/// `swift-one-declaration-per-file`: each type after the first one declared at the top level.
#[must_use]
pub fn one_declaration_per_file(root: &SyntaxNode) -> Vec<Span> {
    top_declarations(root)
        .into_iter()
        .filter(|declaration| TYPE_KINDS.contains(&declaration.kind.as_str()))
        .skip(1)
        .map(|declaration| declaration.span)
        .collect()
}

/// `swift-single-test-class`: each test case class after the first one declared at the top level.
#[must_use]
pub fn single_test_class(root: &SyntaxNode) -> Vec<Span> {
    top_declarations(root)
        .into_iter()
        .filter(|declaration| declaration.kind == "class_declaration")
        .filter(|class| child(class, "type_inheritance_clause").is_some_and(|clause| has_token(clause, "XCTestCase")))
        .skip(1)
        .map(|class| class.span)
        .collect()
}

/// `swift-conditional-returns-on-newline`: an `if` or `guard` whose `return` sits on its line.
#[must_use]
pub fn conditional_returns_on_newline(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for kind in ["if_statement", "guard_statement"] {
        for statement in std::iter::once(root).filter(|node| node.kind == kind).chain(descendants(root, kind)) {
            let returns = child(statement, "code_block").map(|block| descendants(block, "return_statement"));
            found.extend(
                returns
                    .into_iter()
                    .flatten()
                    .filter(|returned| returned.span.start_line() == statement.span.start_line())
                    .map(|returned| returned.span),
            );
        }
    }
    found.sort_by_key(Span::start_offset);
    found.dedup();
    found
}

/// `swift-vertical-parameter-alignment-on-call`: an argument on a later line of a call that does
/// not start in the column of the first argument.
#[must_use]
pub fn vertical_parameter_alignment_on_call(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for clause in std::iter::once(root).filter(|node| node.kind == "function_call_argument_clause").chain(descendants(root, "function_call_argument_clause")) {
        let mut arguments = Vec::new();
        call_arguments(clause, &mut arguments);
        let Some(first) = arguments.first().map(|a| a.span.start_column()) else {
            continue;
        };
        for pair in arguments.windows(2) {
            let (previous, argument) = (end_line(pair[0]), pair[1].span);
            if argument.start_line() != previous && argument.start_column() != first {
                found.push(argument);
            }
        }
    }
    found.sort_by_key(Span::start_offset);
    found
}

/// `swift-multiline-call-arguments`: an argument that shares its line with the one before it in a
/// call whose arguments span several lines.
#[must_use]
pub fn multiline_call_arguments(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for clause in std::iter::once(root).filter(|node| node.kind == "function_call_argument_clause").chain(descendants(root, "function_call_argument_clause")) {
        let mut arguments = Vec::new();
        call_arguments(clause, &mut arguments);
        let Some(first) = arguments.first().map(|a| a.span.start_line()) else {
            continue;
        };
        if arguments.iter().all(|a| a.span.start_line() == first) {
            continue;
        }
        for pair in arguments.windows(2) {
            if pair[1].span.start_line() == pair[0].span.end_line() {
                found.push(pair[1].span);
            }
        }
    }
    found.sort_by_key(Span::start_offset);
    found
}

fn call_arguments<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for part in &node.children {
        match part.kind.as_str() {
            "function_call_argument" => out.push(part),
            "function_call_argument_list" => call_arguments(part, out),
            _ => {}
        }
    }
}

/// The name a top-level type declaration or an extension gives, from its name node.
fn declared_name(declaration: &SyntaxNode) -> Option<String> {
    let named = ["class_name", "struct_name", "enum_name", "protocol_name", "type_identifier"];
    let node = declaration
        .children
        .iter()
        .find(|part| named.contains(&part.kind.as_str()))
        .or_else(|| declaration.children.iter().find_map(|part| child(part, "enum_name")))?;
    Some(compact(node))
}

/// `swift-no-grouping-extension`: an extension of a type that the same file declares. An extension
/// that adds a conformance or has a `where` clause is not grouping, an extension of a protocol is
/// the only way to give it a default implementation, and an extension of a struct that holds only
/// initializers keeps the memberwise initializer of the struct.
#[must_use]
pub fn no_grouping_extension(root: &SyntaxNode) -> Vec<Span> {
    let declarations = top_declarations(root);
    let names = |kinds: &[&str]| -> BTreeSet<String> {
        declarations
            .iter()
            .filter(|declaration| kinds.contains(&declaration.kind.as_str()))
            .filter_map(|declaration| declared_name(declaration))
            .collect()
    };
    let grouped = names(&["class_declaration", "struct_declaration", "enum_declaration"]);
    let structs = names(&["struct_declaration"]);
    declarations
        .into_iter()
        .filter(|declaration| declaration.kind == "extension_declaration")
        .filter(|extension| child(extension, "type_inheritance_clause").is_none() && child(extension, "generic_where_clause").is_none())
        .filter(|extension| declared_name(extension).is_some_and(|name| grouped.contains(&name) && !(structs.contains(&name) && only_initializers(extension))))
        .map(|extension| extension.span)
        .collect()
}

/// Whether every member of the extension is an initializer.
fn only_initializers(extension: &SyntaxNode) -> bool {
    let Some(body) = child(extension, "extension_body") else {
        return false;
    };
    let members: Vec<&SyntaxNode> = body.children.iter().filter(|part| part.kind == "extension_member").collect();
    !members.is_empty()
        && members.iter().all(|member| member.children.iter().filter(|part| part.kind == "declaration").all(|declaration| child(declaration, "initializer_declaration").is_some()))
}

/// `swift-convenience-type`: a struct or class with no supertype whose members are all static.
#[must_use]
pub fn convenience_type(root: &SyntaxNode) -> Vec<Span> {
    ["struct_declaration", "class_declaration"]
        .iter()
        .flat_map(|kind| std::iter::once(root).filter(move |node| node.kind == *kind).chain(descendants(root, kind)))
        .filter(|declaration| child(declaration, "type_inheritance_clause").is_none())
        // An actor cannot be a caseless enum.
        .filter(|declaration| !declaration.children.iter().any(|part| part.kind == "'actor'"))
        // An enum cannot hold what Objective-C reads from a class.
        .filter(|declaration| !marked(declaration, &["objc", "objcMembers"]))
        .filter(|declaration| only_static_members(declaration))
        .map(|declaration| declaration.span)
        .collect()
}

/// Whether an attribute of the declaration itself, in it or in its head, has one of the names.
fn marked(declaration: &SyntaxNode, names: &[&str]) -> bool {
    let heads = declaration.children.iter().filter(|part| part.kind.ends_with("_head"));
    std::iter::once(declaration)
        .chain(heads)
        .filter_map(|owner| child(owner, "attributes"))
        .flat_map(|attributes| descendants(attributes, "attribute_name"))
        .any(|name| names.contains(&attribute_name(name).as_str()))
}

fn only_static_members(declaration: &SyntaxNode) -> bool {
    let Some(body) = declaration.children.iter().find(|part| part.kind.ends_with("_body")) else {
        return false;
    };
    let members: Vec<&SyntaxNode> = body.children.iter().filter(|part| part.kind.ends_with("_member")).collect();
    !members.is_empty() && members.iter().all(|member| is_static_member(member))
}

fn is_static_member(member: &SyntaxNode) -> bool {
    let Some(inner) = child(member, "declaration").and_then(|d| d.children.first()) else {
        return false;
    };
    let modifiers = child(inner, "declaration_modifiers")
        .or_else(|| inner.children.iter().find(|part| part.kind.ends_with("_head")).and_then(|head| child(head, "declaration_modifiers")));
    modifiers.is_some_and(|all| has_token(all, "static") || has_token(all, "class")) && !marked(inner, &["objc"])
}

/// `swift-operator-usage-whitespace`: a binary operator that is not set off by one space on each
/// side that shares its line with the operand.
#[must_use]
pub fn operator_usage_whitespace(root: &SyntaxNode) -> Vec<Span> {
    let all = leaves(root);
    let comments = descendants(root, "comment");
    descendants(root, "binary_operator")
        .into_iter()
        .filter_map(|operator| {
            let own = leaves(operator);
            let (first, last) = (own.first()?, own.last()?);
            let at = all.partition_point(|leaf| leaf.span.start_offset() < first.span.start_offset());
            let before = at.checked_sub(1).and_then(|index| all.get(index))?;
            let after = all.get(at + own.len())?;
            // A comment in the gap sets the operator off from its operand, so the gap is not a spacing fault.
            let spoiled = |(from, to): (usize, usize), same_line: bool| {
                same_line && to - from != 1 && !comments.iter().any(|c| c.span.start_offset() >= from && c.span.end_offset() <= to)
            };
            let uneven = spoiled((before.span.end_offset(), first.span.start_offset()), before.span.end_line() == first.span.start_line())
                || spoiled((last.span.end_offset(), after.span.start_offset()), last.span.end_line() == after.span.start_line());
            let range = compact(operator).starts_with('.');
            (uneven && !range).then_some(operator.span)
        })
        .collect()
}
