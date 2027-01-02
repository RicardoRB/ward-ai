//! Java checks on how the names of one class are used: methods that never touch the instance, fields
//! that only one method needs, locals assigned right after their declaration, and test methods called
//! as plain methods.
use crate::domain::checks::jnodes::{imported, kids, members_of, name};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use crate::domain::checks::symbol_facts::{extends, fields, identifier_texts, methods, modifier_texts, types};
use crate::domain::checks::inheritance::symbol_members::locals;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const SERIAL_HOOKS: [&str; 4] = ["readObject", "writeObject", "readResolve", "writeReplace"];
const IMMUTABLE_LIST: &str = "com.google.common.collect.ImmutableList";
const MEMBERSHIP: [&str; 3] = ["contains", "containsAll", "isEmpty"];

/// Walks `node`, handing each node with its parent to `visit`.
fn walk<'a>(node: &'a SyntaxNode, parent: Option<&'a SyntaxNode>, visit: &mut dyn FnMut(&'a SyntaxNode, Option<&'a SyntaxNode>)) {
    visit(node, parent);
    for child in &node.children {
        walk(child, Some(node), visit);
    }
}

/// How a name is written: `Some(true)` as a plain call, `Some(false)` as a plain variable.
fn plain_name_use<'a>(node: &'a SyntaxNode, parent: Option<&'a SyntaxNode>, grand: Option<&SyntaxNode>) -> Option<(String, bool)> {
    let parent = parent?;
    match (node.kind.as_str(), parent.kind.as_str()) {
        ("identifier", "primary") => Some((text(node), false)),
        ("identifier", "methodCall") if parent.children.first().is_some_and(|c| std::ptr::eq(c, node)) => {
            grand.is_some_and(|g| g.children.first().is_some_and(|c| std::ptr::eq(c, parent))).then(|| (text(node), true))
        }
        _ => None,
    }
}

fn collect_plain<'a>(node: &'a SyntaxNode, chain: &mut Vec<&'a SyntaxNode>, found: &mut Vec<(String, bool)>) {
    let parent = chain.last().copied();
    let grand = chain.len().checked_sub(2).map(|i| chain[i]);
    found.extend(plain_name_use(node, parent, grand));
    chain.push(node);
    for child in &node.children {
        collect_plain(child, chain, found);
    }
    chain.pop();
}

fn plain_uses(body: &SyntaxNode) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    collect_plain(body, &mut Vec::new(), &mut found);
    found
}

fn touches_instance(body: &SyntaxNode, instance: &BTreeSet<String>, statics: &BTreeSet<String>, open: bool) -> bool {
    let own = locals(body);
    let blocked = all_descendants(body).into_iter().any(|n| matches!(n.kind.as_str(), "'this'" | "'super'" | "classBody" | "localTypeDeclaration"));
    blocked
        || plain_uses(body).into_iter().any(|(used, call)| {
            if own.contains(&used) && !call {
                return false;
            }
            let type_like = used.chars().next().is_some_and(char::is_uppercase);
            instance.contains(&used) || (open && !statics.contains(&used) && !type_like)
        })
}

fn creates_inner(body: &SyntaxNode, inner: &BTreeSet<String>) -> bool {
    visits(body, &|k| k == "createdName").into_iter().any(|v| inner.contains(&text(v.node)))
}

/// A private method of a class that never reads the instance: it can be static.
pub fn method_can_be_static() -> FindBoxed {
    Box::new(|root, _| {
        let all = types(root);
        let inner: BTreeSet<String> = visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .filter(|v| v.ancestors.iter().any(|a| a.kind == "classBody") && !v.ancestors.last().is_some_and(|p| p.kind == "classBodyDeclaration" && modifier_texts(p).iter().any(|m| m == "static")))
            .map(|v| name(v.node))
            .collect();
        let mut hits = Vec::new();
        for (class, _) in all.iter().filter(|(c, _)| c.kind == "classDeclaration") {
            let own_name = name(class);
            if inner.contains(&own_name) {
                continue;
            }
            let all_methods = methods(class);
            let instance: BTreeSet<String> = fields(class).into_iter().filter(|(_, s, _)| !s).map(|(n, _, _)| n).chain(all_methods.iter().filter(|m| !m.has("static")).map(|m| m.name.clone())).collect();
            let statics: BTreeSet<String> = fields(class).into_iter().filter(|(_, s, _)| *s).map(|(n, _, _)| n).chain(all_methods.iter().filter(|m| m.has("static")).map(|m| m.name.clone())).collect();
            let open = extends(class).is_some() || class.children.iter().any(|c| c.kind == "'implements'");
            for method in all_methods.iter().filter(|m| m.has("private") && !m.has("static") && !m.annotated() && !SERIAL_HOOKS.contains(&m.name.as_str())) {
                let Some(body) = method.body else { continue };
                if !touches_instance(body, &instance, &statics, open) && !creates_inner(body, &inner) {
                    hits.push(Hit::at(method.identifier().span));
                }
            }
        }
        hits
    })
}

fn mentions(node: &SyntaxNode, field: &str) -> bool {
    identifier_texts(node).iter().any(|i| i == field)
}

fn assigns_first(body: &SyntaxNode, field: &str) -> bool {
    let Some(first) = all_statements(body).into_iter().find(|s| mentions(s, field)) else {
        return false;
    };
    let Some(expression) = first.child("expression") else { return false };
    let [target, equals, value] = expression.children.as_slice() else { return false };
    let plain = text(target) == field || text(target) == format!("this.{field}");
    plain && equals.kind == "'='" && !mentions(value, field)
}

fn all_statements(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    kids(body, "blockStatement").into_iter().filter_map(|b| b.child("statement").or_else(|| b.child("localVariableDeclaration"))).collect()
}

/// A private field that every method mentioning it assigns before anything else.
pub fn field_can_be_local() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classDeclaration") {
            let class = visit.node;
            if members_of(class).iter().any(|m| m.node.kind == "initializer") || class_annotated(visit.parent()) {
                continue;
            }
            for member in members_of(class).iter().filter(|m| m.node.kind == "fieldDeclaration") {
                let mods = modifier_texts(member.holder);
                let plain = mods.iter().any(|m| m == "private") && !mods.iter().any(|m| m == "static" || m == "final" || m.starts_with('@'));
                let declarators = all_descendants(member.node).into_iter().filter(|n| n.kind == "variableDeclarator").collect::<Vec<_>>();
                let [declarator] = declarators.as_slice() else { continue };
                if !plain || declarator.children.iter().any(|c| c.kind == "'='") {
                    continue;
                }
                let Some(id) = declarator.child("variableDeclaratorId") else { continue };
                let field = name(id);
                if only_local_use(class, member.holder, &field) {
                    hits.push(Hit::at(id.span));
                }
            }
        }
        hits
    })
}

fn class_annotated(holder: Option<&SyntaxNode>) -> bool {
    holder.is_some_and(|h| h.children.iter().any(|c| text(c).starts_with('@')))
}

fn only_local_use(class: &SyntaxNode, own: &SyntaxNode, field: &str) -> bool {
    let mut using = 0;
    for member in members_of(class) {
        if std::ptr::eq(member.holder, own) || !mentions(member.holder, field) {
            continue;
        }
        let body = member.node.child("methodBody").and_then(|b| b.child("block")).or_else(|| member.node.child("constructorBody"));
        let usable = matches!(member.node.kind.as_str(), "methodDeclaration" | "constructorDeclaration");
        let shadowed = body.is_some_and(|b| locals(b).contains(field)) || crate::domain::checks::symbol_facts::params(member.node).iter().any(|p| p.name == field);
        if !usable || shadowed || !body.is_some_and(|b| assigns_first(b, field)) {
            return false;
        }
        using += 1;
    }
    using > 0
}

/// A local variable declared without a value and assigned in the next statement.
pub fn initialize_inline() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for block in visits(root, &|k| k == "block") {
            let statements = kids(block.node, "blockStatement");
            for pair in statements.windows(2) {
                let Some(declaration) = pair[0].child("localVariableDeclaration") else { continue };
                let declarators: Vec<&SyntaxNode> = all_descendants(declaration).into_iter().filter(|n| n.kind == "variableDeclarator").collect();
                let [declarator] = declarators.as_slice() else { continue };
                if declarator.children.iter().any(|c| c.kind == "'='") {
                    continue;
                }
                let Some(id) = declarator.child("variableDeclaratorId") else { continue };
                if assigned_next(pair[1], &name(id)) {
                    hits.push(Hit::at(id.span));
                }
            }
        }
        hits
    })
}

fn assigned_next(statement: &SyntaxNode, variable: &str) -> bool {
    let Some(expression) = statement.child("statement").and_then(|s| s.child("expression")) else { return false };
    let [target, equals, value] = expression.children.as_slice() else { return false };
    text(target) == variable && equals.kind == "'='" && !mentions(value, variable)
}

/// A private static `ImmutableList` that is only asked whether it contains something.
pub fn immutable_set_for_contains() -> FindBoxed {
    Box::new(|root, _| {
        if !imported(root).contains(IMMUTABLE_LIST) {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for (class, _) in types(root).into_iter().filter(|(c, _)| c.kind == "classDeclaration") {
            for member in members_of(class).iter().filter(|m| m.node.kind == "fieldDeclaration") {
                let mods = modifier_texts(member.holder);
                let list = member.node.child("typeType").is_some_and(|t| text(t).starts_with("ImmutableList<"));
                let Some(id) = all_descendants(member.node).into_iter().find(|n| n.kind == "variableDeclaratorId") else { continue };
                if list && mods.iter().any(|m| m == "private") && mods.iter().any(|m| m == "static") && only_membership(class, &name(id), id) {
                    hits.push(Hit::at(id.span));
                }
            }
        }
        hits
    })
}

fn only_membership(class: &SyntaxNode, field: &str, declaration: &SyntaxNode) -> bool {
    let mut asked = 0;
    let mut other = 0;
    walk(class, None, &mut |node, parent| {
        if node.kind != "identifier" || text(node) != field || std::ptr::eq(node, declaration.children.first().unwrap_or(node)) {
            return;
        }
        if parent.is_some_and(|p| p.kind == "variableDeclaratorId") {
            return;
        }
        other += 1;
    });
    for expression in visits(class, &|k| k == "expression") {
        if let [receiver, dot, call] = expression.node.children.as_slice() {
            let member = call.child("identifier").map(text).unwrap_or_default();
            if text(receiver) == field && dot.kind == "'.'" && call.kind == "methodCall" && MEMBERSHIP.contains(&member.as_str()) {
                asked += 1;
            }
        }
    }
    asked > 0 && other == asked
}

/// A call, from inside its class, of a method that the class marks as a test.
pub fn j_unit_method_invoked() -> FindBoxed {
    Box::new(|root, _| {
        if !imported(root).iter().any(|i| i.starts_with("org.junit.")) {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for (class, _) in types(root).into_iter().filter(|(c, _)| c.kind == "classDeclaration") {
            let all = methods(class);
            let tests: BTreeSet<&str> = all
                .iter()
                .filter(|m| m.mods.iter().any(|a| a == "@Test" || a.starts_with("@Test(")))
                .map(|m| m.name.as_str())
                .filter(|n| all.iter().filter(|m| m.name == *n).count() == 1)
                .collect();
            for method in &all {
                let Some(body) = method.body else { continue };
                let called: BTreeSet<String> = plain_uses(body).into_iter().filter(|(_, call)| *call).map(|(used, _)| used).collect();
                hits.extend(
                    visits(body, &|k| k == "methodCall")
                        .into_iter()
                        .filter(|v| called.contains(&name(v.node)) && tests.contains(name(v.node).as_str()))
                        .map(|v| Hit::at(v.node.span)),
                );
            }
        }
        hits
    })
}
