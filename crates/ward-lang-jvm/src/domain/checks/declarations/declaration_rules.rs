//! Java checks on declarations and the comments around them: a Javadoc tag that contradicts the
//! method, a suppression with no reason, a type parameter that hides a type, a `main` that the
//! launcher does not take, a lock on an unrelated class, and a format string kept in a constant.
use crate::domain::tree_shapes::BINARY_PARTS;
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::javadoc::comment_tags::{MODIFIER_KINDS, documented_by, is_javadoc, kinds_of, tags_of};
use crate::domain::checks::jnodes::{
    holder_modifiers, imported, kids, members_of, name, parameter_types, simple_name};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, text, visits};

/// How many levels up the class that owns a member stands.
const OWN_CLASS_DISTANCE: usize = 3;

const TYPE_KINDS: [&str; 5] = [
    "classDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "interfaceDeclaration",
    "annotationTypeDeclaration",
];
/// The nodes between a type and the types declared in its body.
const BODY_KINDS: [&str; 9] = [
    "classBody",
    "interfaceBody",
    "recordBody",
    "enumBodyDeclarations",
    "classBodyDeclaration",
    "interfaceBodyDeclaration",
    "memberDeclaration",
    "interfaceMemberDeclaration",
    "annotationTypeBody",
];

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

fn is_type(kind: &str) -> bool {
    TYPE_KINDS.contains(&kind)
}

// ---- a Javadoc @return on a method that returns nothing ----

/// A `@return` block tag in the Javadoc of a `void` method.
pub fn return_from_void() -> FindBoxed {
    Box::new(|root, _| {
        let modifier_kinds = kinds_of(&MODIFIER_KINDS);
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "methodDeclaration") {
            let returns_nothing = visit.node.child("typeTypeOrVoid").is_some_and(|t| text(t) == "void");
            let Some((_, comment)) = documented_by(&visit, &modifier_kinds).filter(|_| returns_nothing)
            else {
                continue;
            };
            hits.extend(
                tags_of(comment)
                    .into_iter()
                    .filter(|tag| tag.name == "@return")
                    .map(|tag| Hit::at(tag.span)),
            );
        }
        hits
    })
}

// ---- a suppression with no reason ----

/// A `@SuppressWarnings` annotation with no comment on its line or on the line above it. A
/// Javadoc comment documents the declaration and gives no reason.
pub fn suppress_warnings_without_explanation() -> FindBoxed {
    Box::new(|root, _| {
        let comments: Vec<(usize, usize)> = all_descendants(root)
            .into_iter()
            .filter(|n| n.kind == "comment" && !is_javadoc(n))
            .map(|n| (n.span.start_line(), n.span.end_line()))
            .collect();
        visits(root, &|k| k == "annotation")
            .into_iter()
            .filter(|visit| suppresses_warnings(visit.node))
            .filter(|visit| {
                let (first, last) = (visit.node.span.start_line(), visit.node.span.end_line());
                !comments
                    .iter()
                    .any(|&(from, to)| to + 1 == first || from == last || to == first)
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

fn suppresses_warnings(annotation: &SyntaxNode) -> bool {
    annotation.child("qualifiedName")
        .map(text)
        .is_some_and(|written| written == "SuppressWarnings" || written == "java.lang.SuppressWarnings")
}

// ---- a type parameter that hides a type ----

fn declared_types(node: &SyntaxNode, names: &mut BTreeSet<String>) {
    for child in &node.children {
        if is_type(&child.kind) {
            names.insert(name(child));
        } else if BODY_KINDS.contains(&child.kind.as_str()) {
            declared_types(child, names);
        }
    }
}

fn member_types(type_node: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for body in type_node.children.iter().filter(|c| BODY_KINDS.contains(&c.kind.as_str())) {
        declared_types(body, &mut names);
    }
    names
}

/// The simple names of the types a file declares at its top level or imports one by one.
fn file_types(root: &SyntaxNode) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = imported(root)
        .iter()
        .filter(|written| !written.ends_with(".*"))
        .map(|written| simple_name(written).to_owned())
        .collect();
    for declaration in kids(root, "typeDeclaration") {
        names.extend(declaration.children.iter().filter(|c| is_type(&c.kind)).map(name));
    }
    names
}

/// A type parameter named like a type that is in scope where it is declared: a type of the file,
/// an imported one, or a member type of an enclosing class. The type parameters of a class do not
/// see the member types of that class, whose scope starts at its body.
pub fn type_name_shadowing() -> FindBoxed {
    Box::new(|root, _| {
        let file = file_types(root);
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "typeParameter") {
            let chain = visit.chain();
            let own_class = chain
                .len()
                .checked_sub(OWN_CLASS_DISTANCE)
                .map(|at| chain[at])
                .filter(|n| is_type(&n.kind))
                .map(|n| n.span.start_offset());
            let parameter = name(visit.node);
            let hides = file.contains(&parameter)
                || visit
                    .ancestors
                    .iter()
                    .filter(|a| is_type(&a.kind) && Some(a.span.start_offset()) != own_class)
                    .any(|a| member_types(a).contains(&parameter));
            if hides {
                hits.push(Hit::with(visit.node.child("identifier").unwrap_or(visit.node).span, parameter));
            }
        }
        hits
    })
}

// ---- a main method the launcher does not take ----

fn takes_string_array(method: &SyntaxNode) -> bool {
    let types = parameter_types(method);
    matches!(types.as_slice(), [only] if matches!(only.as_str(), "String[]" | "String..." | "java.lang.String[]" | "java.lang.String..."))
}

/// The first release whose launcher runs a `main` that is not `public static`; 21 to 24 do so only
/// with preview features, so nothing is said of them.
const PREVIEW_MAIN: usize = 21;

/// A `main(String[])` that returns something or is private is no launch method under any release.
/// One that is only not `public static` is one for a project known to run on a release before 21.
pub fn incorrect_main_method(release: usize) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classDeclaration") {
            for member in members_of(visit.node) {
                let method = member.node;
                if method.kind != "methodDeclaration" || name(method) != "main" || !takes_string_array(method) {
                    continue;
                }
                let returns = method.child("typeTypeOrVoid").map(text).unwrap_or_default();
                let modifiers = holder_modifiers(member.holder);
                let has = |word: &str| modifiers.iter().any(|x| x == word);
                let never = returns != "void" || has("private");
                let too_early = release > 0 && release < PREVIEW_MAIN && !(has("public") && has("static"));
                if never || too_early {
                    hits.push(Hit::at(method.child("identifier").unwrap_or(method).span));
                }
            }
        }
        hits
    })
}

// ---- a lock on the class literal of another class ----

fn class_literal(expression: &SyntaxNode) -> Option<String> {
    let written = text(expression);
    let named = written.strip_suffix(".class")?;
    named
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'))
        .then(|| simple_name(named).to_owned())
}

/// `synchronized (Other.class)` in a class that neither is nor lies inside `Other`.
pub fn lock_on_non_enclosing_class_literal() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "statement") {
            let statement = visit.node;
            if statement.child("'synchronized'").is_none() {
                continue;
            }
            let Some(locked) = statement.child("expression") else {
                continue;
            };
            let Some(literal) = class_literal(locked) else {
                continue;
            };
            let enclosing: Vec<String> =
                visit.ancestors.iter().filter(|a| is_type(&a.kind)).map(|a| name(a)).collect();
            if !enclosing.is_empty() && !enclosing.contains(&literal) {
                hits.push(Hit::with(locked.span, literal));
            }
        }
        hits
    })
}

// ---- a format string kept in a constant used once ----

const FORMATTERS: [&str; 2] = ["format", "printf"];

static FORMAT_SPECIFIER: LazyLock<Builtin> =
    LazyLock::new(|| regex("%(?:\\d+\\$)?[-#+ 0,(]*\\d*(?:\\.\\d+)?[a-zA-Z]"));

fn names_constant(expression: &SyntaxNode, constant: &str) -> bool {
    text(expression) == constant
}

/// Whether `call` is a format method that takes `constant` as its format string.
fn formats_with(call: &SyntaxNode, constant: &str) -> bool {
    let name_of = name(call);
    if !FORMATTERS.contains(&name_of.as_str()) {
        return false;
    }
    let Some(arguments) = call.child("arguments").and_then(|a| a.child("expressionList")) else {
        return false;
    };
    kids(arguments, "expression")
        .into_iter()
        .take(2)
        .any(|argument| names_constant(argument, constant))
}

fn used_as_receiver(root: &SyntaxNode, constant: &str) -> usize {
    all_descendants(root)
        .into_iter()
        .filter(|n| n.kind == "expression" && n.children.len() == BINARY_PARTS)
        .filter(|n| {
            text(&n.children[0]) == constant
                && n.children[1].kind == "'.'"
                && n.children[2].kind == "methodCall"
                && name(&n.children[2]) == "formatted"
        })
        .count()
}

fn identifier_count(root: &SyntaxNode, constant: &str) -> usize {
    all_descendants(root)
        .into_iter()
        .filter(|n| n.kind == "IDENTIFIER" && leaf_text(n) == constant)
        .count()
}

/// A `private static final String` set from one format string literal whose only use is the format
/// string of a `format`, `printf` or `formatted` call.
pub fn inline_format_string() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &is_type) {
            for member in members_of(visit.node) {
                let field = member.node;
                if field.kind != "fieldDeclaration" {
                    continue;
                }
                let modifiers = holder_modifiers(member.holder);
                if !["private", "static", "final"].iter().all(|m| modifiers.iter().any(|x| x == m)) {
                    continue;
                }
                let Some(declarator) = all_descendants(field).into_iter().find(|n| n.kind == "variableDeclarator")
                else {
                    continue;
                };
                let id = all_descendants(declarator).into_iter().find(|n| n.kind == "identifier");
                let literal = declarator.child("variableInitializer").map(text).unwrap_or_default();
                let Some(id) = id.filter(|_| literal.starts_with('"') && FORMAT_SPECIFIER.is_match(&literal)) else {
                    continue;
                };
                let constant = text(id);
                let calls = visits(root, &|k| k == "methodCall")
                    .into_iter()
                    .filter(|call| formats_with(call.node, &constant))
                    .count()
                    + used_as_receiver(root, &constant);
                if calls == 1 && identifier_count(root, &constant) == 2 {
                    hits.push(Hit::with(id.span, constant));
                }
            }
        }
        hits
    })
}

// ---- a break or continue that leaves a finally block ----

fn jumps_out(node: &SyntaxNode, loops: bool, switches: bool, hits: &mut Vec<Hit>) {
    for child in &node.children {
        if is_type(&child.kind) || matches!(child.kind.as_str(), "classCreatorRest" | "lambdaExpression") {
            continue;
        }
        let first = child.children.first().map_or("", |c| c.kind.as_str());
        let unlabeled = child.children.len() == 2;
        if child.kind == "statement" && unlabeled {
            let jump = (first == "'break'" && !loops && !switches) || (first == "'continue'" && !loops);
            if jump {
                hits.push(Hit::with(child.span, first.trim_matches('\'')));
            }
        }
        let in_loop = child.kind == "statement" && matches!(first, "'for'" | "'while'" | "'do'");
        let in_switch = child.kind == "statement" && first == "'switch'" || child.kind == "switchExpression";
        jumps_out(child, loops || in_loop, switches || in_switch, hits);
    }
}

/// An unlabeled `break` or `continue` in a `finally` block whose loop or switch lies outside it.
pub fn finally_jump() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "finallyBlock") {
            jumps_out(visit.node, false, false, &mut hits);
        }
        hits
    })
}
