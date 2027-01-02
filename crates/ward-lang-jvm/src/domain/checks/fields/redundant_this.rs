//! `this.` that no local name asks for.
use crate::domain::checks::node_readers::declared_ids;
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";

const BLOCK_STATEMENT: &str = "blockStatement";

const VARIABLE_ID: &str = "variableDeclaratorId";

const METHOD_CALL: &str = "methodCall";

/// The fields and methods a class body declares, by name.
fn declared_members(body: &SyntaxNode) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut fields, mut methods) = (BTreeSet::new(), BTreeSet::new());
    for member in kids(body, "classBodyDeclaration").into_iter().filter_map(|h| h.child("memberDeclaration")) {
        for declaration in &member.children {
            match declaration.kind.as_str() {
                "fieldDeclaration" => fields.extend(declared_ids(declaration).into_iter().map(text)),
                "methodDeclaration" => methods.extend(declaration.child("identifier").map(text)),
                "genericMethodDeclaration" => {
                    let inner = declaration.child("methodDeclaration");
                    methods.extend(inner.and_then(|m| m.child("identifier")).map(text));
                }
                _ => {}
            }
        }
    }
    (fields, methods)
}

fn is_this(expression: &SyntaxNode) -> bool {
    expression.kind == EXPRESSION && text(expression) == "this"
}

/// The nodes of a member that belong to its own class: nested class bodies are left out.
fn own_nodes<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if child.kind == "classBody" {
            continue;
        }
        out.push(child);
        own_nodes(child, out);
    }
}

/// What `redundant-this` reports: the qualifier of methods too, and whether a redundant `this` that
/// sits next to a required one is allowed.
#[derive(Debug, Clone, Copy)]
pub struct RedundantThisOptions {
    /// Whether `this.method()` is reported besides `this.field`.
    pub check_methods: bool,
    /// Whether a redundant `this.` in the same statement as, or next to, a required one is allowed.
    pub allow_adjacent_to_required_this: bool,
}

/// A `this.name` field access, with whether a local name hides the field.
fn this_field<'a>(node: &'a SyntaxNode, fields: &BTreeSet<String>, locals: &BTreeSet<String>) -> Option<(&'a SyntaxNode, bool)> {
    match node.children.as_slice() {
        [receiver, dot, member_name] if node.kind == EXPRESSION && is_this(receiver) && dot.kind == "'.'" => {
            let name = text(member_name);
            (member_name.kind == "identifier" && fields.contains(&name)).then(|| (node, locals.contains(&name)))
        }
        _ => None,
    }
}

/// A statement of a block, the index of its block, whether it holds a required `this.field`, and its place.
type StatementFacts<'a> = (&'a SyntaxNode, usize, bool, usize);

fn required_statements<'a>(
    nodes: &[&'a SyntaxNode],
    fields: &BTreeSet<String>,
    locals: &BTreeSet<String>,
) -> Vec<StatementFacts<'a>> {
    let mut statements = Vec::new();
    for (block_index, block) in nodes.iter().filter(|n| n.kind == "block").enumerate() {
        for statement in kids(block, BLOCK_STATEMENT) {
            let required = all_descendants(statement)
                .into_iter()
                .any(|n| this_field(n, fields, locals).is_some_and(|(_, hidden)| hidden));
            statements.push((statement, block_index, required, statements.len()));
        }
    }
    statements
}

/// Whether the statement that holds `node`, or the one before or after it, holds a required `this`.
fn next_to_required(node: &SyntaxNode, statements: &[StatementFacts<'_>]) -> bool {
    let holding = statements
        .iter()
        .filter(|(s, ..)| s.span.start_offset() <= node.span.start_offset() && node.span.end_offset() <= s.span.end_offset())
        .min_by_key(|(s, ..)| s.span.end_offset() - s.span.start_offset());
    holding.is_some_and(|(_, block, _, at)| {
        let near = |i: usize| statements.get(i).is_some_and(|(_, b, required, _)| b == block && *required);
        near(*at) || (*at > 0 && near(*at - 1)) || near(*at + 1)
    })
}

fn redundant_in_member<'a>(
    member: &'a SyntaxNode,
    fields: &BTreeSet<String>,
    methods: &BTreeSet<String>,
    options: RedundantThisOptions,
) -> Vec<&'a SyntaxNode> {
    let mut nodes = Vec::new();
    own_nodes(member, &mut nodes);
    let locals: BTreeSet<String> = nodes
        .iter()
        .flat_map(|n| match n.kind.as_str() {
            VARIABLE_ID | "catchClause" => n.child("identifier").into_iter().collect(),
            "lambdaParameters" | "pattern" => all_descendants(n).into_iter().filter(|d| d.kind == "identifier").collect(),
            _ => Vec::new(),
        })
        .map(text)
        .collect();
    let statements = required_statements(&nodes, fields, &locals);
    nodes
        .into_iter()
        .filter(|n| n.kind == EXPRESSION)
        .filter(|n| match this_field(n, fields, &locals) {
            Some((_, hidden)) => !hidden && !(options.allow_adjacent_to_required_this && next_to_required(n, &statements)),
            None => options.check_methods && this_method(n, methods),
        })
        .collect()
}

fn this_method(node: &SyntaxNode, methods: &BTreeSet<String>) -> bool {
    matches!(node.children.as_slice(), [receiver, dot, call]
        if is_this(receiver) && dot.kind == "'.'" && call.kind == METHOD_CALL
        && call.child("identifier").is_some_and(|i| methods.contains(&text(i))))
}

/// A `this.` qualifier on a field, or on a method when asked, of the class that no local name hides.
pub fn redundant_this(options: RedundantThisOptions) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for body in visits(root, &|k| k == "classBody").into_iter().map(|v| v.node) {
            let (fields, methods) = declared_members(body);
            for holder in kids(body, "classBodyDeclaration") {
                let own = holder.children.iter().filter(|c| c.kind == "memberDeclaration" || c.kind == "block");
                for member in own {
                    let nested = member.child("classDeclaration").is_some();
                    if !nested {
                        hits.extend(
                            redundant_in_member(member, &fields, &methods, options).into_iter().map(|e| Hit::at(e.span)),
                        );
                    }
                }
            }
        }
        hits
    })
}
