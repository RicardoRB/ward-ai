//! Checks on the fields a class declares: immutable, singular and uninitialized fields.
use ward_analysis_engine::domain::regex::Builtin;
use super::jnodes::{field_names, holder_modifiers, kid};
use super::jsyntax::{annotations_of, assignment_target, assignments};
use super::members::{self, FIELD};
use super::support::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, text, visits};

/// How many ancestors from the end the block of a constructor stands.
const BLOCK_FROM_END: usize = 3;

const CLASS: &str = "classDeclaration";
const EXPRESSION: &str = "expression";
const IDENTIFIER: &str = "identifier";
const DECLARATOR_ID: &str = "variableDeclaratorId";
const FIELD_ANNOTATIONS: [&str; 3] = ["Option", "Parameters", "Setter"];
const CLASS_ANNOTATIONS: [&str; 4] = ["Builder", "Data", "Setter", "Value"];
const FRAMEWORK_ANNOTATIONS: [&str; 6] = [
    "Option",
    "Parameters",
    "Spec",
    "Mixin",
    "ParentCommand",
    "ArgGroup",
];
const BEFORE: [&str; 5] = [
    "BeforeEach",
    "BeforeAll",
    "Before",
    "BeforeClass",
    "PostConstruct",
];
const SKIPPABLE: [&str; 6] = [
    "lambdaExpression",
    "switchLabeledRule",
    "switchBlockStatementGroup",
    "catchClause",
    "finallyBlock",
    "classBody",
];
const BRANCH_TOKENS: [&str; 6] = ["'if'", "'while'", "'for'", "'do'", "'switch'", "'try'"];
const THIS_PREFIX: usize = 5;
const CONSTRUCTOR_PATH: usize = 4;

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

fn quoted(name: &str) -> String {
    format!("\\Q{name}\\E")
}

fn has_any(set: &BTreeSet<String>, names: &[&str]) -> bool {
    names.iter().any(|n| set.contains(*n))
}

fn declaration_kind(member: &SyntaxNode) -> &str {
    members::declaration_of(member).kind.as_str()
}

fn field_declaration(member: &SyntaxNode) -> Option<&SyntaxNode> {
    members::declaration(member).filter(|d| d.kind == FIELD)
}

fn declarator_name(declarator: &SyntaxNode) -> Option<String> {
    all_descendants(declarator)
        .into_iter()
        .filter(|n| n.kind == DECLARATOR_ID)
        .flat_map(|id| id.children.iter())
        .find(|c| c.kind == IDENTIFIER)
        .map(text)
}

fn is_assigned_by(pattern: &Builtin, node: &SyntaxNode) -> bool {
    pattern.is_match(&text(node))
}

fn outside(node: &SyntaxNode, body: &SyntaxNode) -> bool {
    node.span.start_offset() < body.span.start_offset()
        || node.span.end_offset() > body.span.end_offset()
}

// ---- immutable-field ----

fn injected_class(visit: &Visit<'_>) -> bool {
    visit
        .ancestors
        .iter()
        .rev()
        .find(|a| a.kind == "classBodyDeclaration" || a.kind == "typeDeclaration")
        .is_some_and(|wrapper| has_any(&annotations_of(wrapper), &CLASS_ANNOTATIONS))
}

fn immutable_candidate(member: &SyntaxNode) -> bool {
    let modifiers = holder_modifiers(member);
    let has = |name: &str| modifiers.iter().any(|m| m == name);
    has("private")
        && !has("final")
        && !has("static")
        && !has("volatile")
        && !has_any(&annotations_of(member), &FIELD_ANNOTATIONS)
        && field_declaration(member).is_some()
}

fn top_level(up: &[&SyntaxNode]) -> bool {
    let size = up.len();
    size >= CONSTRUCTOR_PATH
        && up[size - 1].kind == "statement"
        && up[size - 2].kind == "blockStatement"
        && up[size - BLOCK_FROM_END].kind == "block"
        && up[size - CONSTRUCTOR_PATH].kind == members::CONSTRUCTOR
}

fn delegates(constructor: &SyntaxNode) -> bool {
    let written = text(constructor);
    written
        .split_once('{')
        .is_some_and(|(_, after)| after.trim_start().starts_with("this("))
}

fn assigns_once(writes: &[Visit<'_>], constructor: &SyntaxNode) -> bool {
    let count = writes
        .iter()
        .filter(|w| {
            std::ptr::eq(
                w.ancestors[w.ancestors.len() - CONSTRUCTOR_PATH],
                constructor,
            )
        })
        .count();
    count == 1 || (count == 0 && delegates(constructor))
}

fn could_be_final(
    declarator: &SyntaxNode,
    body: &SyntaxNode,
    constructors: &[&SyntaxNode],
    root: &SyntaxNode,
) -> bool {
    let Some(name) = declarator_name(declarator) else {
        return false;
    };
    let q = quoted(&name);
    let pattern = regex(&format!(
        "^([\\w$]+\\.)?{q}(=(?!=)|[-+*/%&|^]=|>>>?=|<<=|\\+\\+|--)|^(\\+\\+|--)([\\w$]+\\.)?{q}$"
    ));
    let writes: Vec<Visit<'_>> = visits(body, &|k| k == EXPRESSION)
        .into_iter()
        .filter(|v| is_assigned_by(&pattern, v.node))
        .collect();
    let written_outside = visits(root, &|k| k == EXPRESSION)
        .into_iter()
        .map(|v| v.node)
        .filter(|n| outside(n, body))
        .any(|n| is_assigned_by(&pattern, n));
    if written_outside {
        return false;
    }
    if writes.is_empty() {
        return declarator.children.len() > 1;
    }
    writes.iter().all(|w| top_level(&w.ancestors))
        && !constructors.is_empty()
        && constructors.iter().all(|c| assigns_once(&writes, c))
}

fn immutable_in(body: &SyntaxNode, root: &SyntaxNode) -> Vec<Hit> {
    let all = members::members(body);
    let constructors: Vec<&SyntaxNode> = all
        .iter()
        .filter_map(|m| members::declaration(m))
        .filter(|d| d.kind == members::CONSTRUCTOR)
        .collect();
    all.iter()
        .filter(|m| immutable_candidate(m))
        .filter_map(|m| field_declaration(m))
        .filter(|field| {
            all_descendants(field)
                .into_iter()
                .filter(|n| n.kind == "variableDeclarator")
                .any(|d| could_be_final(d, body, &constructors, root))
        })
        .map(|field| Hit::at(field.span))
        .collect()
}

/// A private field that could be final.
pub fn immutable_field() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .filter(|v| !injected_class(v))
            .filter_map(|v| members::body(v.node))
            .flat_map(|body| immutable_in(body, root))
            .collect()
    })
}

// ---- singular-field ----

fn branches(node: &SyntaxNode) -> bool {
    if SKIPPABLE.contains(&node.kind.as_str()) {
        return true;
    }
    let first_is_branch = (node.kind == "statement" || node.kind == EXPRESSION)
        && node
            .children
            .first()
            .is_some_and(|c| BRANCH_TOKENS.contains(&c.kind.as_str()));
    first_is_branch || (node.kind == EXPRESSION && node.children.iter().any(|c| c.kind == "'?'"))
}

fn mentions<'a>(node: &'a SyntaxNode, name: &str) -> Vec<&'a SyntaxNode> {
    all_descendants(node)
        .into_iter()
        .filter(|n| n.kind == IDENTIFIER && text(n) == name)
        .collect()
}

fn assigns_first(method: &SyntaxNode, name: &str) -> bool {
    let pattern = regex(&format!("^(this\\.)?{}=(?!=)", quoted(name)));
    let first: Option<Span> = visits(method, &|k| k == EXPRESSION)
        .into_iter()
        .filter(|v| is_assigned_by(&pattern, v.node))
        .filter(|v| !v.ancestors.iter().any(|a| branches(a)))
        .map(|v| v.node.span)
        .min_by_key(Span::start_offset);
    let Some(target) = first else {
        return false;
    };
    let mut starts: Vec<usize> = mentions(method, name)
        .into_iter()
        .map(|n| n.span.start_offset())
        .collect();
    starts.sort_unstable();
    !starts.is_empty()
        // the first mention is the written target itself, so nothing reads the field before
        &&(target.start_offset()..=target.start_offset() + THIS_PREFIX).contains(&starts[0])
        && starts
            .iter()
            .filter(|&&at| at >= target.start_offset() && at < target.end_offset())
            .count()
            == 1
}

fn singular(name: &str, field: &SyntaxNode, all: &[&SyntaxNode]) -> bool {
    let users: Vec<&SyntaxNode> = all
        .iter()
        .filter_map(|m| members::declaration(m))
        .filter(|d| !std::ptr::eq(*d, field))
        .filter(|d| !mentions(d, name).is_empty())
        .collect();
    users.len() == 1 && users[0].kind == members::METHOD && assigns_first(users[0], name)
}

fn singular_in(body: &SyntaxNode, root: &SyntaxNode) -> Vec<Hit> {
    let all = members::members(body);
    all.iter()
        .filter(|m| {
            holder_modifiers(m).iter().any(|x| x == "private")
                && !has_any(&annotations_of(m), &FRAMEWORK_ANNOTATIONS)
        })
        .filter_map(|m| field_declaration(m))
        .filter(|field| {
            names_of(field).iter().any(|name| {
                singular(name, field, &all)
                    && !all_descendants(root)
                        .into_iter()
                        .any(|n| n.kind == IDENTIFIER && text(n) == *name && outside(n, body))
            })
        })
        .map(|field| Hit::at(field.span))
        .collect()
}

fn names_of(field: &SyntaxNode) -> Vec<String> {
    all_descendants(field)
        .into_iter()
        .filter(|n| n.kind == DECLARATOR_ID)
        .flat_map(|id| id.children.iter())
        .filter(|c| c.kind == IDENTIFIER)
        .map(text)
        .collect()
}

/// A private field that only one method uses, and that method assigns before it reads.
pub fn singular_field() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .filter_map(|v| members::body(v.node))
            .flat_map(|body| singular_in(body, root))
            .collect()
    })
}

// ---- uninitialized-field ----

fn callable<'a>(class: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    let Some(body) = members::body(class) else {
        return Vec::new();
    };
    members::members(body)
        .into_iter()
        .filter(|m| declaration_kind(m) == kind)
        .collect()
}

fn initializers(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(body) = members::body(class) else {
        return Vec::new();
    };
    members::members(body)
        .into_iter()
        .filter(|m| kid(m, "block").is_some())
        .collect()
}

fn method_name(member: &SyntaxNode) -> String {
    kid(members::declaration_of(member), IDENTIFIER)
        .map(text)
        .unwrap_or_default()
}

fn calls(written: &str, method: &str) -> bool {
    regex(&format!(
        "(?:(?<![\\w.])|(?<=this\\.)){}\\(",
        quoted(method)
    ))
    .is_match(written)
}

fn set_up_members<'a>(class: &'a SyntaxNode, methods: &[&'a SyntaxNode]) -> Vec<&'a SyntaxNode> {
    let mut set_up = callable(class, members::CONSTRUCTOR);
    set_up.extend(initializers(class));
    set_up.extend(
        methods
            .iter()
            .copied()
            .filter(|m| has_any(&annotations_of(m), &BEFORE)),
    );
    loop {
        let joined: String = set_up.iter().map(|m| text(m)).collect();
        let called: Vec<&SyntaxNode> = methods
            .iter()
            .copied()
            .filter(|m| {
                !set_up.iter().any(|s| std::ptr::eq(*s, *m)) && calls(&joined, &method_name(m))
            })
            .collect();
        if called.is_empty() {
            return set_up;
        }
        set_up.extend(called);
    }
}

fn writes(target: &str, name: &str) -> bool {
    target == name || target.strip_prefix("this.") == Some(name)
}

fn member_assigns(member: &SyntaxNode, name: &str) -> bool {
    assignments(member)
        .into_iter()
        .any(|a| writes(&assignment_target(a), name))
}

fn dereferences(member: &SyntaxNode, name: &str) -> bool {
    all_descendants(member)
        .into_iter()
        .filter(|n| n.kind == EXPRESSION && n.children.len() > 1)
        .any(|n| n.children[1].kind == "'.'" && writes(&text(&n.children[0]), name))
}

fn uninitialized(class: &SyntaxNode, name: &str) -> bool {
    let null_test = regex(&format!(
        "(?:\\b|\\.){name}[!=]=null|null[!=]={name}\\b|requireNonNull\\({name}"
    ));
    let methods = callable(class, members::METHOD);
    let set_up = set_up_members(class, &methods);
    set_up.iter().all(|m| !member_assigns(m, name))
        && methods.iter().any(|m| member_assigns(m, name))
        && methods.iter().any(|m| dereferences(m, name))
        && !null_test.is_match(&text(class))
}

fn uninitialized_candidate(member: &SyntaxNode) -> bool {
    let Some(declaration) = field_declaration(member) else {
        return false;
    };
    let modifiers = holder_modifiers(member);
    let has = |name: &str| modifiers.iter().any(|m| m == name);
    has("private")
        && !has("static")
        && !has("final")
        && !member.children.iter().any(|c| c.kind == "annotation")
        && !member
            .children
            .iter()
            .any(|c| c.kind == "modifier" && text(c).starts_with('@'))
            && !text(declaration).contains('=')
            && !all_descendants(declaration)
            .into_iter()
            .any(|n| n.kind == "primitiveType")
}

/// A private reference field no constructor or initializer sets, that other methods assign and
/// dereference.
pub fn uninitialized_field() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            let Some(body) = members::body(visit.node) else {
                continue;
            };
            for member in members::members(body)
                .into_iter()
                .filter(|m| uninitialized_candidate(m))
            {
                let declaration = members::declaration_of(member);
                hits.extend(
                    field_names(declaration)
                        .into_iter()
                        .filter(|name| uninitialized(visit.node, name))
                        .map(|name| Hit::with(member.span, name)),
                );
            }
        }
        hits
    })
}
