//! Java checks on declarations and statements that the syntax tree decides: stray semicolons, a
//! `return` or `continue` that ends nothing, types that implement two contracts that exclude each
//! other, constants that are not constant, and type parameters that no signature uses.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, text, visits};

/// How many ancestors up the declaration of a method holder stands.
const HOLDER_DISTANCE: usize = 3;

const BLOCK_STATEMENT: &str = "blockStatement";
const STATEMENT: &str = "statement";
const CLASS_BODY: &str = "classBody";
const EXPRESSION: &str = "expression";
const IDENTIFIER: &str = "IDENTIFIER";
const TYPE_KINDS: [&str; 4] = ["classDeclaration", "interfaceDeclaration", "enumDeclaration", "recordDeclaration"];

fn has(node: &SyntaxNode, kind: &str) -> bool {
    node.children.iter().any(|c| c.kind == kind)
}

fn last_statement(block: &SyntaxNode) -> Option<&SyntaxNode> {
    kids(block, BLOCK_STATEMENT).last().copied()?.child(STATEMENT)
}

/// A statement that is a keyword and a semicolon: `return;` or `continue;`.
fn bare_jump<'a>(statement: &'a SyntaxNode, keyword: &str) -> Option<&'a SyntaxNode> {
    (statement.children.len() == 2 && has(statement, keyword)).then_some(statement)
}

/// A `return;` that is the last statement of a method returning `void`.
pub fn return_at_the_end_of_void_function() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| matches!(k, "methodDeclaration" | "interfaceCommonBodyDeclaration"))
            .into_iter()
            .map(|v| v.node)
            .filter(|m| m.child("typeTypeOrVoid").is_some_and(|t| has(t, "'void'")))
            .filter_map(|m| m.child("methodBody")?.child("block"))
            .filter_map(last_statement)
            .filter_map(|s| bare_jump(s, "'return'"))
            .map(|s| Hit::at(s.span))
            .collect()
    })
}

fn loop_body(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let looping = ["'for'", "'while'", "'do'"].iter().any(|k| has(statement, k));
    if !looping {
        return None;
    }
    let body = if has(statement, "'do'") { statement.child(STATEMENT) } else { kids(statement, STATEMENT).last().copied() };
    body?.child("block")
}

/// A `continue;` that is the last statement of the block of a loop.
pub fn redundant_control_flow() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .filter_map(|v| loop_body(v.node))
            .filter_map(last_statement)
            .filter_map(|s| bare_jump(s, "'continue'"))
            .map(|s| Hit::at(s.span))
            .collect()
    })
}

/// A semicolon between the declarations of a file.
pub fn empty_top_level_declaration() -> FindBoxed {
    Box::new(|root, _| {
        if root.kind != "compilationunit" {
            return Vec::new();
        }
        root.children.iter().filter(|c| c.kind == "';'").map(|c| Hit::at(c.span)).collect()
    })
}

/// A semicolon that stands as a member of a class or an interface.
pub fn unnecessary_semicolon() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| matches!(k, "classBodyDeclaration" | "interfaceBodyDeclaration"))
            .into_iter()
            .map(|v| v.node)
            .filter(|m| m.children.len() == 1 && has(m, "';'"))
            .map(|m| Hit::at(m.span))
            .collect()
    })
}

fn implemented_names(declaration: &SyntaxNode) -> Vec<String> {
    let Some(list) = declaration.child("typeList") else {
        return Vec::new();
    };
    kids(list, "typeType")
        .into_iter()
        .map(|t| {
            let spelled = text(t);
            let bare = spelled.split('<').next().unwrap_or_default();
            bare.rsplit('.').next().unwrap_or_default().to_owned()
        })
        .collect()
}

fn implements_both(first: &'static str, second: &'static str) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| matches!(k, "classDeclaration" | "enumDeclaration" | "recordDeclaration"))
            .into_iter()
            .map(|v| v.node)
            .filter(|d| {
                let names = implemented_names(d);
                names.iter().any(|n| n == first) && names.iter().any(|n| n == second)
            })
            .filter_map(|d| d.child("identifier"))
            .map(|name| Hit::at(name.span))
            .collect()
    })
}

/// A class that is both a `Comparable` and a `Comparator`.
pub fn comparable_and_comparator() -> FindBoxed {
    implements_both("Comparable", "Comparator")
}

/// A class that is both an `Iterable` and an `Iterator`.
pub fn iterable_and_iterator() -> FindBoxed {
    implements_both("Iterable", "Iterator")
}

fn modifiers_of(holder: &SyntaxNode) -> BTreeSet<String> {
    holder.children.iter().filter(|c| c.kind == "modifier").map(text).collect()
}

fn field_members(body: &SyntaxNode) -> Vec<(&SyntaxNode, &SyntaxNode)> {
    kids(body, "classBodyDeclaration")
        .into_iter()
        .filter_map(|holder| Some((holder, holder.child("memberDeclaration")?.child("fieldDeclaration")?)))
        .collect()
}

fn declarator_ids(field: &SyntaxNode) -> Vec<&SyntaxNode> {
    field.child("variableDeclarators")
        .map(|list| kids(list, "variableDeclarator").into_iter().filter_map(|d| d.child("variableDeclaratorId")).collect())
        .unwrap_or_default()
}

fn declarator_initializers(field: &SyntaxNode) -> Vec<&SyntaxNode> {
    field.child("variableDeclarators")
        .map(|list| kids(list, "variableDeclarator").into_iter().filter_map(|d| d.child("variableInitializer")).collect())
        .unwrap_or_default()
}

fn is_array_type(field: &SyntaxNode) -> bool {
    field.child("typeType").is_some_and(|t| has(t, "'['"))
}

fn holds_elements(initializer: &SyntaxNode) -> bool {
    initializer.child("arrayInitializer").is_some_and(|a| has(a, "variableInitializer"))
        || initializer.child(EXPRESSION).is_some_and(|e| {
            let spelled = text(e);
            spelled.starts_with("new") && !spelled.contains("[0]") && !spelled.contains("{}")
        })
}

/// A public static final array field with elements: anyone can change them.
pub fn mutable_public_array() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for body in visits(root, &|k| k == CLASS_BODY).into_iter().map(|v| v.node) {
            for (holder, field) in field_members(body) {
                let modifiers = modifiers_of(holder);
                let exposed = ["public", "static", "final"].iter().all(|m| modifiers.contains(*m));
                if exposed && is_array_type(field) && declarator_initializers(field).into_iter().any(holds_elements) {
                    hits.extend(declarator_ids(field).into_iter().map(|id| Hit::at(id.span)));
                }
            }
        }
        hits
    })
}

const DATE_FORMATS: [&str; 4] = ["DateFormat", "SimpleDateFormat", "java.text.DateFormat", "java.text.SimpleDateFormat"];

/// A static final field that holds a `DateFormat`, which is not safe to share between threads.
pub fn date_format_constant() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for body in visits(root, &|k| k == CLASS_BODY).into_iter().map(|v| v.node) {
            for (holder, field) in field_members(body) {
                let modifiers = modifiers_of(holder);
                let shared = modifiers.contains("static") && modifiers.contains("final");
                let format = field.child("typeType").is_some_and(|t| DATE_FORMATS.contains(&text(t).as_str()));
                if shared && format {
                    hits.extend(declarator_ids(field).into_iter().map(|id| Hit::at(id.span)));
                }
            }
        }
        hits
    })
}

fn constant_case(name: &str) -> bool {
    name.len() > 1
        && name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// A field named in constant case that is not both static and final.
pub fn constant_field() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for body in visits(root, &|k| k == CLASS_BODY).into_iter().map(|v| v.node) {
            for (holder, field) in field_members(body) {
                let modifiers = modifiers_of(holder);
                if modifiers.contains("static") && modifiers.contains("final") {
                    continue;
                }
                let names = declarator_ids(field).into_iter().filter(|id| id.child("identifier").is_some_and(|n| constant_case(&text(n))));
                hits.extend(names.map(|id| Hit::at(id.span)));
            }
        }
        hits
    })
}

/// The parameters of the members of a class, nested classes left out.
fn own_parameters<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if child.kind == CLASS_BODY {
            continue;
        }
        if child.kind == "formalParameter" {
            out.push(child);
        }
        own_parameters(child, out);
    }
}

/// The names of the fields that are not constants; a constant is spelled in capitals by convention.
fn field_names(body: &SyntaxNode) -> BTreeSet<String> {
    field_members(body)
        .into_iter()
        .filter(|(holder, _)| {
            let held = modifiers_of(holder);
            !(held.contains("static") && held.contains("final"))
        })
        .flat_map(|(_, field)| declarator_ids(field))
        .filter_map(|id| id.child("identifier").map(text))
        .collect()
}

/// A parameter whose name differs from the name of a field of its class only in capitals.
pub fn inconsistent_capitalization() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for body in visits(root, &|k| k == CLASS_BODY).into_iter().map(|v| v.node) {
            let fields = field_names(body);
            let mut parameters = Vec::new();
            for member in &body.children {
                own_parameters(member, &mut parameters);
            }
            for id in parameters.into_iter().filter_map(|p| p.child("variableDeclaratorId")) {
                let name = id.child("identifier").map(text).unwrap_or_default();
                let clash = fields.iter().any(|f| *f != name && f.eq_ignore_ascii_case(&name));
                if clash && !fields.contains(&name) {
                    hits.push(Hit::at(id.span));
                }
            }
        }
        hits
    })
}

const ASSIGNMENTS: [&str; 5] = ["'='", "'+='", "'-='", "'*='", "'/='"];

fn simple_name(expression: &SyntaxNode) -> Option<String> {
    let spelled = text(expression);
    spelled.chars().all(|c| c.is_alphanumeric() || c == '_').then_some(spelled)
}

/// The name a statement-level update changes: `i++`, `--i`, `i += 2` or `i = 3`.
fn updated_name(expression: &SyntaxNode) -> Option<String> {
    match expression.children.as_slice() {
        [target, op] if op.kind == "'++'" || op.kind == "'--'" => simple_name(target),
        [op, target] if op.kind == "'++'" || op.kind == "'--'" => simple_name(target),
        [target, op, _] if ASSIGNMENTS.contains(&op.kind.as_str()) => simple_name(target),
        _ => None,
    }
}

/// A variable that the update of a `for` header changes and the body of the loop changes too.
pub fn increment_in_for_loop_and_header() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for looped in visits(root, &|k| k == STATEMENT).into_iter().map(|v| v.node).filter(|s| has(s, "'for'")) {
            let (Some(control), Some(body)) = (looped.child("forControl"), kids(looped, STATEMENT).last().copied()) else {
                continue;
            };
            let header: BTreeSet<String> = control.child("expressionList")
                .map(|list| kids(list, EXPRESSION).into_iter().filter_map(updated_name).collect())
                .unwrap_or_default();
            if header.is_empty() {
                continue;
            }
            hits.extend(
                all_descendants(body)
                    .into_iter()
                    .chain([body])
                    .filter(|n| n.kind == EXPRESSION)
                    .filter(|n| updated_name(n).is_some_and(|name| header.contains(&name)))
                    .map(|n| Hit::at(n.span)),
            );
        }
        hits
    })
}

fn occurrences(node: &SyntaxNode, name: &str) -> usize {
    all_descendants(node).into_iter().filter(|n| n.kind == IDENTIFIER && leaf_text(n) == name).count()
}

fn parameter_names(list: &SyntaxNode) -> Vec<(String, &SyntaxNode)> {
    kids(list, "typeParameter")
        .into_iter()
        .filter_map(|p| p.child("identifier").map(|i| (text(i), i)))
        .collect()
}

/// A generic method that returns a bare type parameter no formal parameter mentions.
pub fn type_parameter_unused_in_formals() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for method in visits(root, &|k| k == "genericMethodDeclaration").into_iter().map(|v| v.node) {
            let (Some(parameters), Some(inner)) = (method.child("typeParameters"), method.child("methodDeclaration")) else {
                continue;
            };
            let returned = inner.child("typeTypeOrVoid").map(text).unwrap_or_default();
            let formals = inner.child("formalParameters");
            for (name, id) in parameter_names(parameters) {
                let bare = returned == name || returned == format!("{name}[]");
                let in_formals = formals.is_some_and(|f| occurrences(f, &name) > 0);
                if bare && !in_formals && occurrences(parameters, &name) == 1 {
                    hits.push(Hit::with(id.span, name));
                }
            }
        }
        hits
    })
}

fn overrides(holder: Option<&&SyntaxNode>) -> bool {
    holder.is_some_and(|h| h.children.iter().any(|c| c.kind == "modifier" && text(c) == "@Override"))
}

/// A type parameter that its class or method never mentions again.
pub fn unused_type_parameter() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "typeParameters") {
            let [.., owner] = visit.ancestors.as_slice() else {
                continue;
            };
            let generic_method = owner.kind == "genericMethodDeclaration";
            if !generic_method && !TYPE_KINDS.contains(&owner.kind.as_str()) {
                continue;
            }
            let holder = visit.ancestors.len().checked_sub(HOLDER_DISTANCE).and_then(|i| visit.ancestors.get(i));
            if generic_method && overrides(holder) {
                continue;
            }
            for (name, id) in parameter_names(visit.node) {
                if occurrences(owner, &name) == 1 {
                    hits.push(Hit::with(id.span, name));
                }
            }
        }
        hits
    })
}

fn is_equals_method(method: &SyntaxNode) -> bool {
    method.child("identifier").is_some_and(|n| text(n) == "equals")
        && method.child("formalParameters").is_some_and(|p| all_descendants(p).iter().filter(|n| n.kind == "formalParameter").count() == 1)
}

const HASH: &str = "hashCode";

fn is_hash_call(node: &SyntaxNode) -> bool {
    node.kind == "methodCall" && node.child("identifier").is_some_and(|n| text(n) == HASH)
}

/// `if (hashCode() != other.hashCode()) return false;`: it only rejects what cannot be equal.
fn rejects_by_hash(statement: &SyntaxNode) -> bool {
    let [keyword, _, condition, _, then] = statement.children.as_slice() else {
        return false;
    };
    let written = text(then);
    let written = written.trim_start_matches('{').trim_end_matches('}');
    text(keyword) == "if" && written == "returnfalse;" && rejects_unequal(condition)
}

/// Whether each hash code of the condition is in a `!=`, alone or joined by `||` or `&&`.
fn rejects_unequal(condition: &SyntaxNode) -> bool {
    match condition.children.as_slice() {
        [_, operator, _] if text(operator) == "!=" => true,
        [left, operator, right] if matches!(text(operator).as_str(), "||" | "&&") => {
            rejects_unequal(left) && rejects_unequal(right)
        }
        _ => !has_hash(condition),
    }
}

fn has_hash(node: &SyntaxNode) -> bool {
    all_descendants(node).into_iter().any(is_hash_call)
}

/// Whether the method also compares values: an `equals`, `compare` or `compareTo` call, or `==`
/// between two sides that are not `null`, `this`, a parameter alone, a class or a hash code.
fn compares_values(method: &SyntaxNode) -> bool {
    let parameters: Vec<String> = parameter_names(method).into_iter().map(|(name, _)| name).collect();
    let is_value = |side: &SyntaxNode| {
        let written = text(side);
        !matches!(written.as_str(), "null" | "this")
            && !parameters.contains(&written)
            && !written.ends_with("getClass()")
            && !written.ends_with(".class")
            && !has_hash(side)
    };
    all_descendants(method).into_iter().any(|node| match node.children.as_slice() {
        [left, operator, right] if matches!(text(operator).as_str(), "==" | "!=") => {
            is_value(left) && is_value(right)
        }
        _ => {
            node.kind == "methodCall"
                && node.child("identifier").is_some_and(|n| {
                    matches!(text(n).as_str(), "equals" | "compare" | "compareTo" | "deepEquals")
                })
        }
    })
}

/// The first `hashCode` call of `equals` that decides the result.
fn hash_comparison(method: &SyntaxNode) -> Option<&SyntaxNode> {
    let compares = compares_values(method);
    let rejections: Vec<_> = all_descendants(method)
        .into_iter()
        .filter(|node| compares && rejects_by_hash(node))
        .map(|node| node.span)
        .collect();
    all_descendants(method)
        .into_iter()
        .filter(|node| is_hash_call(node))
        .find(|call| {
            !rejections.iter().any(|rejection| {
                call.span.start_offset() >= rejection.start_offset()
                    && call.span.end_offset() <= rejection.end_offset()
            })
        })
}

/// A call to `hashCode` inside an `equals` method, which compares hash codes instead of values.
pub fn equals_using_hash_code() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "methodDeclaration")
            .into_iter()
            .map(|v| v.node)
            .filter(|m| is_equals_method(m))
            .filter_map(hash_comparison)
            .map(|call| Hit::at(call.span))
            .collect()
    })
}

const BAD_NESTED: [&str; 9] = ["Builder", "Callback", "Class", "Enum", "Factory", "Id", "Key", "Provider", "Type"];
const BAD_STATIC: [&str; 6] = ["builder", "copyOf", "create", "newBuilder", "of", "valueOf"];

/// An import of a nested type or a static member whose name says too little without its owner.
pub fn bad_import() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "importDeclaration")
            .into_iter()
            .map(|v| v.node)
            .filter(|i| !has(i, "'*'") && !text(i).ends_with(".*;"))
            .filter_map(|i| {
                let path = i.child("qualifiedName")?;
                let names: Vec<String> = kids(path, "identifier").into_iter().map(text).collect();
                let [.., owner, last] = names.as_slice() else {
                    return None;
                };
                let nested_type = !has(i, "'static'")
                    && owner.chars().next().is_some_and(char::is_uppercase)
                    && BAD_NESTED.contains(&last.as_str());
                let member = has(i, "'static'") && BAD_STATIC.contains(&last.as_str());
                (nested_type || member).then(|| Hit::with(i.span, last.clone()))
            })
            .collect()
    })
}
