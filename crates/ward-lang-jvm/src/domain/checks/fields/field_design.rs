//! Checks on the fields a class declares: immutable, singular and uninitialized fields.
use crate::domain::checks::jnodes::{annotation_simple_name, annotation_texts, field_names, holder_modifiers, kid};
use crate::domain::checks::scope::foreign_annotation;
use crate::domain::checks::jsyntax::{annotations_of, assignment_target, assignments};
use crate::domain::checks::members::{self, FIELD};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use crate::domain::checks::written_names::{assigns_own, calls_own, writes};
use std::collections::{BTreeSet, HashSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::regex::Builtin;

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

fn outside(node: &SyntaxNode, body: &SyntaxNode) -> bool {
    node.span.start_offset() < body.span.start_offset()
        || node.span.end_offset() > body.span.end_offset()
}

// ---- immutable-field ----

fn injected_class(visit: &Visit<'_>) -> bool {
    let root = visit.ancestors.first().copied().unwrap_or(visit.node);
    visit
        .ancestors
        .iter()
        .rev()
        .find(|a| a.kind == "classBodyDeclaration" || a.kind == "typeDeclaration")
        .is_some_and(|wrapper| {
            annotation_texts(wrapper)
                .iter()
                .filter(|written| !foreign_annotation(root, written))
                .any(|written| CLASS_ANNOTATIONS.contains(&annotation_simple_name(written)))
        })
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

/// The expressions of a file and their text, read once for all the fields of a class.
struct Expressions<'a> {
    inside: Vec<(Visit<'a>, String)>,
    outside: Vec<String>,
}

impl<'a> Expressions<'a> {
    fn of(body: &'a SyntaxNode, root: &SyntaxNode) -> Self {
        Self {
            inside: visits(body, &|k| k == EXPRESSION)
                .into_iter()
                .map(|visit| {
                    let written = text(visit.node);
                    (visit, written)
                })
                .collect(),
            outside: visits(root, &|k| k == EXPRESSION)
                .into_iter()
                .filter(|visit| outside(visit.node, body))
                .map(|visit| text(visit.node))
                .collect(),
        }
    }
}

fn assigns_once(writes: &[&Visit<'_>], constructor: &SyntaxNode) -> bool {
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
    expressions: &Expressions<'_>,
    constructors: &[&SyntaxNode],
) -> bool {
    let Some(name) = declarator_name(declarator) else {
        return false;
    };
    if expressions.outside.iter().any(|written| writes(written, &name)) {
        return false;
    }
    let writes: Vec<&Visit<'_>> = expressions
        .inside
        .iter()
        .filter(|(_, written)| writes(written, &name))
        .map(|(visit, _)| visit)
        .collect();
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
    let candidates: Vec<&SyntaxNode> = all
        .iter()
        .filter(|m| immutable_candidate(m))
        .filter_map(|m| field_declaration(m))
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let expressions = Expressions::of(body, root);
    candidates
        .into_iter()
        .filter(|field| {
            all_descendants(field)
                .into_iter()
                .filter(|n| n.kind == "variableDeclarator")
                .any(|d| could_be_final(d, &expressions, &constructors))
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
    let first: Option<Span> = visits(method, &|k| k == EXPRESSION)
        .into_iter()
        .filter(|v| assigns_own(&text(v.node), name))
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
        && (target.start_offset()..=target.start_offset() + THIS_PREFIX).contains(&starts[0])
        && starts
            .iter()
            .filter(|&&at| at >= target.start_offset() && at < target.end_offset())
            .count()
            == 1
}

/// The identifiers that the declarations of a class and the code around it name, read once for all
/// the fields of the class.
struct Mentions<'a> {
    declarations: Vec<(&'a SyntaxNode, HashSet<String>)>,
    outside: HashSet<String>,
}

impl<'a> Mentions<'a> {
    fn of(members: &[&'a SyntaxNode], body: &SyntaxNode, root: &SyntaxNode) -> Self {
        Self {
            declarations: members
                .iter()
                .filter_map(|m| members::declaration(m))
                .map(|d| (d, identifiers(d, |_| true)))
                .collect(),
            outside: identifiers(root, |n| outside(n, body)),
        }
    }

    /// Whether only one method names the field, and assigns it before it reads it.
    fn singular(&self, name: &str, field: &SyntaxNode) -> bool {
        let users: Vec<&SyntaxNode> = self
            .declarations
            .iter()
            .filter(|(d, named)| !std::ptr::eq(*d, field) && named.contains(name))
            .map(|(d, _)| *d)
            .collect();
        users.len() == 1
            && users[0].kind == members::METHOD
            && !self.outside.contains(name)
            && assigns_first(users[0], name)
    }
}

fn identifiers(node: &SyntaxNode, wanted: impl Fn(&SyntaxNode) -> bool) -> HashSet<String> {
    all_descendants(node)
        .into_iter()
        .filter(|n| n.kind == IDENTIFIER && wanted(n))
        .map(text)
        .collect()
}

fn singular_in(body: &SyntaxNode, root: &SyntaxNode) -> Vec<Hit> {
    let all = members::members(body);
    let candidates: Vec<&SyntaxNode> = all
        .iter()
        .filter(|m| {
            holder_modifiers(m).iter().any(|x| x == "private")
                && !has_any(&annotations_of(m), &FRAMEWORK_ANNOTATIONS)
        })
        .filter_map(|m| field_declaration(m))
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let mentions = Mentions::of(&all, body, root);
    candidates
        .into_iter()
        .filter(|field| names_of(field).iter().any(|name| mentions.singular(name, field)))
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
                !set_up.iter().any(|s| std::ptr::eq(*s, *m)) && calls_own(&joined, &method_name(m))
            })
            .collect();
        if called.is_empty() {
            return set_up;
        }
        set_up.extend(called);
    }
}

/// `written`, and what it names of `this` when it starts with `this.`.
fn own_names(written: String) -> impl Iterator<Item = String> {
    let own = written.strip_prefix("this.").map(str::to_owned);
    std::iter::once(written).chain(own)
}

/// The names that the members assign.
fn assigned_by(members: &[&SyntaxNode]) -> HashSet<String> {
    members
        .iter()
        .flat_map(|member| assignments(member))
        .flat_map(|assignment| own_names(assignment_target(assignment)))
        .collect()
}

/// The names that the members read a member of.
fn dereferenced_by(members: &[&SyntaxNode]) -> HashSet<String> {
    members
        .iter()
        .flat_map(|member| all_descendants(member))
        .filter(|n| n.kind == EXPRESSION && n.children.len() > 1 && n.children[1].kind == "'.'")
        .flat_map(|n| own_names(text(&n.children[0])))
        .collect()
}

/// What the members of a class do with its fields, read once for all the fields.
struct FieldUses {
    set_up: HashSet<String>,
    assigned: HashSet<String>,
    dereferenced: HashSet<String>,
    written: String,
}

impl FieldUses {
    fn of(class: &SyntaxNode) -> Self {
        let methods = callable(class, members::METHOD);
        Self {
            set_up: assigned_by(&set_up_members(class, &methods)),
            assigned: assigned_by(&methods),
            dereferenced: dereferenced_by(&methods),
            written: text(class),
        }
    }

    fn uninitialized(&self, name: &str) -> bool {
        !self.set_up.contains(name)
            && self.assigned.contains(name)
            && self.dereferenced.contains(name)
            && !tests_null(&self.written, name)
    }
}

/// Whether the class tests the field for null. The pattern is made only for a field that every
/// other condition holds for.
fn tests_null(written: &str, name: &str) -> bool {
    regex(&format!(
        "(?:\\b|\\.){name}[!=]=null|null[!=]={name}\\b|requireNonNull\\({name}"
    ))
    .is_match(written)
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
            let candidates: Vec<&SyntaxNode> = members::members(body)
                .into_iter()
                .filter(|m| uninitialized_candidate(m))
                .collect();
            if candidates.is_empty() {
                continue;
            }
            let uses = FieldUses::of(visit.node);
            for member in candidates {
                let declaration = members::declaration_of(member);
                hits.extend(
                    field_names(declaration)
                        .into_iter()
                        .filter(|name| uses.uninitialized(name))
                        .map(|name| Hit::with(member.span, name)),
                );
            }
        }
        hits
    })
}
