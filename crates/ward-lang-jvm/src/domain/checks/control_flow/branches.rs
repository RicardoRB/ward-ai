//! Java checks on `switch` groups and boolean expressions.
use crate::domain::tree_shapes::{BINARY_PARTS, TERNARY_PARTS};
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::scope::library_type;
use crate::domain::checks::jnodes::{kids, name};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};

const STATEMENT: &str = "statement";
const BLOCK_STATEMENT: &str = "blockStatement";
const LABEL: &str = "switchLabel";
const GROUP: &str = "switchBlockStatementGroup";
const LEAVING: [&str; 5] = ["'break'", "'continue'", "'return'", "'throw'", "'yield'"];
const EXPRESSION: &str = "expression";

struct Group<'a> {
    labels: Vec<&'a SyntaxNode>,
    statements: Vec<&'a SyntaxNode>,
}

fn groups(switch: &SyntaxNode) -> Vec<Group<'_>> {
    switch
        .children
        .iter()
        .filter_map(|child| match child.kind.as_str() {
            GROUP => Some(Group {
                labels: kids(child, LABEL),
                statements: kids(child, BLOCK_STATEMENT),
            }),
            LABEL => Some(Group {
                labels: vec![child],
                statements: Vec::new(),
            }),
            _ => None,
        })
        .collect()
}

fn first_leaf(node: &SyntaxNode) -> &SyntaxNode {
    node.children.first().map_or(node, first_leaf)
}

/// The branches of an `if` with an `else`, for a statement that is one or wraps one.
fn if_else_branches(statement: &SyntaxNode) -> Option<Vec<&SyntaxNode>> {
    let inner = if statement.kind == BLOCK_STATEMENT {
        *kids(statement, STATEMENT).first()?
    } else {
        statement
    };
    let has = |kind: &str| inner.children.iter().any(|child| child.kind == kind);
    (has("'if'") && has("'else'")).then(|| kids(inner, STATEMENT))
}

/// Whether the statement is a plain block that ends with a statement that leaves.
fn last_of_block_leaves(statement: &SyntaxNode, labels: &BTreeSet<String>) -> bool {
    statement.kind == STATEMENT
        && statement.children.len() == 1
        && kids(statement, "block")
            .into_iter()
            .flat_map(|block| kids(block, BLOCK_STATEMENT))
            .last()
            .is_some_and(|last| leaves_switch(last, labels))
}

/// The labels that statements inside this one declare.
fn declared_labels(statement: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(statement)
        .into_iter()
        .filter(|node| node.kind == STATEMENT)
        .filter_map(|node| match node.children.as_slice() {
            [label, colon, ..] if colon.kind == "':'" => Some(text(label)),
            _ => None,
        })
        .collect()
}

/// The statement behind the block-statement wrapper and the labels around it.
fn unwrapped(statement: &SyntaxNode) -> &SyntaxNode {
    let labelled = statement.children.get(1).is_some_and(|c| c.kind == "':'");
    match kids(statement, STATEMENT).first() {
        Some(inner) if statement.kind == BLOCK_STATEMENT || labelled => unwrapped(inner),
        _ => statement,
    }
}

/// The body of a `while`, `do` or `for` statement whose condition never ends it.
fn endless_body(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let endless = match statement.children.first()?.kind.as_str() {
        "'while'" | "'do'" => kids(statement, EXPRESSION)
            .first()
            .is_some_and(|condition| text(condition) == "true"),
        "'for'" => kids(statement, "forControl")
            .first()
            .is_some_and(|control| unconditional(control)),
        _ => false,
    };
    endless.then(|| kids(statement, STATEMENT).first().copied())?
}

/// A `for (init; condition; update)` with no condition or the condition `true`.
fn unconditional(control: &SyntaxNode) -> bool {
    let mut parts = control.children.iter().skip_while(|c| c.kind != "';'");
    parts.next().is_some()
        && parts
            .next()
            .is_some_and(|c| c.kind == "';'" || text(c) == "true")
}

/// Whether a `break` in the body of a loop goes to a statement inside the case: the loop itself,
/// or a labelled statement the case declares.
fn breaks_out(node: &SyntaxNode, outside_loops: bool, labels: &BTreeSet<String>) -> bool {
    if let [first, rest @ ..] = node.children.as_slice()
        && node.kind == STATEMENT
        && first.kind == "'break'"
    {
        return match rest.iter().find(|c| c.kind == "identifier") {
            Some(label) => labels.contains(&text(label)),
            None => outside_loops,
        };
    }
    let takes_break = node.kind == "switchExpression"
        || node.kind == STATEMENT
        && node.children.first().is_some_and(|c| {
            matches!(c.kind.as_str(), "'while'" | "'do'" | "'for'" | "'switch'")
        });
    node.children
        .iter()
        .any(|child| breaks_out(child, outside_loops && !takes_break, labels))
}

/// Whether the statement never lets the next case run. `labels` are those the case declares.
fn leaves_switch(statement: &SyntaxNode, labels: &BTreeSet<String>) -> bool {
    if let Some(body) = endless_body(unwrapped(statement)) {
        return !breaks_out(body, true, labels);
    }
    if LEAVING.contains(&first_leaf(statement).kind.as_str()) {
        return true;
    }
    if let Some(branches) = if_else_branches(statement) {
        return branches.len() == 2
            && branches
                .into_iter()
                .all(|branch| leaves_switch(branch, labels));
    }
    if last_of_block_leaves(statement, labels) {
        return true;
    }
    let inner: Vec<&SyntaxNode> = kids(statement, STATEMENT)
        .into_iter()
        .flat_map(|child| kids(child, "block"))
        .flat_map(|block| kids(block, BLOCK_STATEMENT))
        .collect();
    inner
        .last()
        .is_some_and(|last| leaves_switch(last, labels))
}

fn marked(source: &str, statement: &Span, label: &Span, mark: &Builtin) -> bool {
    let (from, to) = (statement.end_offset(), label.start_offset());
    from <= to && to <= source.chars().count() && {
        let between: String = source.chars().skip(from).take(to - from).collect();
        mark.is_match(&between)
    }
}

/// A case group that runs into the next one.
pub fn fall_through(check_last: bool) -> FindBoxed {
    let mark = Builtin::new("(?i)falls?[ -]?thr(?:u|ough)");
    Box::new(move |root, unit| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == STATEMENT) {
            if !visit.node.children.iter().any(|c| c.kind == "'switch'") {
                continue;
            }
            let all = groups(visit.node);
            for (index, group) in all.iter().enumerate() {
                let last = index + 1 == all.len();
                let Some(final_statement) = group.statements.last() else {
                    continue;
                };
                if last && !check_last {
                    continue;
                }
                let target = &all[if last { index } else { index + 1 }];
                let Some(label) = target.labels.first() else {
                    continue;
                };
                let meant = !last && marked(unit.text(), &final_statement.span, &label.span, &mark);
                if !leaves_switch(final_statement, &declared_labels(final_statement)) && !meant {
                    hits.push(Hit::at(label.span));
                }
            }
        }
        hits
    })
}

fn is_literal(operand: &SyntaxNode) -> bool {
    operand.kind == EXPRESSION && matches!(text(operand).as_str(), "true" | "false")
}

fn redundant(parts: &[SyntaxNode]) -> bool {
    let binary = parts.len() == BINARY_PARTS
        && matches!(parts[1].kind.as_str(), "'=='" | "'!='" | "'&&'" | "'||'")
        && (is_literal(&parts[0]) || is_literal(&parts[2]));
    let negation = parts.len() == 2 && parts[0].kind == "'!'" && is_literal(&parts[1]);
    let ternary = parts.len() == TERNARY_PARTS
        && parts[1].kind == "'?'"
        && is_literal(&parts[2])
        && is_literal(&parts[4]);
    binary || negation || ternary
}

/// A boolean expression with a boolean literal operand.
pub fn simplify_boolean() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|node| redundant(&node.children))
            .map(|node| Hit::at(node.span))
            .collect()
    })
}

const ACCESS: [&str; 3] = ["public", "protected", "private"];
const STATIC_VARIABLE: usize = 0;
const INSTANCE_VARIABLE: usize = 1;
const CONSTRUCTOR_GROUP: usize = 2;
const METHOD_GROUP: usize = 3;
const PACKAGE_RANK: usize = 2;
const PRIVATE_RANK: usize = 3;

struct Placed {
    group: usize,
    access: usize,
    start: Span,
}

fn placed(declaration: &SyntaxNode) -> Option<Placed> {
    if declaration.kind != "classBodyDeclaration" {
        return None;
    }
    let member = kids(declaration, "memberDeclaration").into_iter().next()?;
    let kind = member.children.first()?.kind.as_str();
    let first = leaves(declaration);
    let member_start = leaves(member).first()?.span.start_offset();
    let words: Vec<String> = first
        .iter()
        .take_while(|leaf| leaf.span.start_offset() < member_start)
        .map(|leaf| leaf_text(leaf).to_owned())
        .collect();
    let group = match kind {
        "fieldDeclaration" if words.iter().any(|w| w == "static") => STATIC_VARIABLE,
        "fieldDeclaration" => INSTANCE_VARIABLE,
        "constructorDeclaration" | "genericConstructorDeclaration" => CONSTRUCTOR_GROUP,
        "methodDeclaration" | "genericMethodDeclaration" => METHOD_GROUP,
        _ => return None,
    };
    let access = words
        .iter()
        .find(|w| ACCESS.contains(&w.as_str()))
        .map_or(PACKAGE_RANK, |w| match w.as_str() {
            "public" => 0,
            "protected" => 1,
            _ => PRIVATE_RANK,
        });
    Some(Placed {
        group,
        access,
        start: first.first()?.span,
    })
}

fn field_names_of(declaration: &SyntaxNode) -> Vec<String> {
    all_descendants(declaration)
        .into_iter()
        .filter(|node| node.kind == "variableDeclarator")
        .filter_map(|declarator| declarator.children.first().map(text))
        .collect()
}

/// Whether the field reads an earlier field of its group with stricter access, which it therefore
/// cannot precede.
fn reads_stricter(declaration: &SyntaxNode, member: &Placed, fields: &[(usize, String, usize)]) -> bool {
    // A lambda's parameter hides a field, and a class body runs after the fields are set.
    let mut bound = BTreeSet::new();
    let mut deferred = Vec::new();
    for node in all_descendants(declaration) {
        if node.kind == "lambdaParameters" {
            bound.extend(all_descendants(node).into_iter().filter(|n| matches!(n.kind.as_str(), "identifier" | "variableDeclaratorId")).map(text));
        }
        if node.kind == "classBody" {
            deferred.extend(all_descendants(node).into_iter().map(|n| n.span));
        }
    }
    all_descendants(declaration)
        .into_iter()
        .filter(|node| node.kind == "primary" && !deferred.contains(&node.span))
        .filter_map(|primary| primary.children.first().filter(|name| name.kind == "identifier").map(text))
        .filter(|read| !bound.contains(read))
        .any(|read| fields.iter().any(|(group, name, rank)| *group == member.group && *name == read && *rank > member.access))
}

/// A member declared before one of an earlier group, or with a looser access than the one before it.
pub fn declaration_order() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classBody") {
            let mut furthest = STATIC_VARIABLE;
            let mut last_access: [Option<usize>; 2] = [None, None];
            let mut fields: Vec<(usize, String, usize)> = Vec::new();
            for declaration in &visit.node.children {
                let Some(member) = placed(declaration) else { continue };
                let loose = member.group <= INSTANCE_VARIABLE
                    && last_access[member.group].is_some_and(|previous| member.access < previous)
                    && !reads_stricter(declaration, &member, &fields);
                if member.group <= INSTANCE_VARIABLE {
                    fields.extend(field_names_of(declaration).into_iter().map(|name| (member.group, name, member.access)));
                }
                if member.group < furthest || loose {
                    hits.push(Hit::at(member.start));
                }
                furthest = furthest.max(member.group);
                if member.group <= INSTANCE_VARIABLE {
                    last_access[member.group] = Some(member.access);
                }
            }
        }
        hits
    })
}

fn is_new_throw(node: &SyntaxNode) -> bool {
    let parts = &node.children;
    parts.len() > 1
        && parts[0].kind == "'throw'"
        && (text(&parts[1]).starts_with("new")
            || parts[1].children.iter().any(|c| c.kind == "creator"))
}

fn collect_throws<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == "catchClause" {
        return;
    }
    if is_new_throw(node) {
        found.push(node);
    }
    for child in &node.children {
        collect_throws(child, found);
    }
}

/// The `throw new ...` of `throws` that do not pass on the exception that `clause` caught, itself
/// or as its cause.
fn dropping<'a>(
    root: &SyntaxNode,
    clause: &SyntaxNode,
    caught: &str,
    throws: Vec<&'a SyntaxNode>,
) -> impl Iterator<Item = &'a SyntaxNode> {
    let causes = passed_causes(root, clause, caught);
    let caught = caught.to_owned();
    throws.into_iter().filter(move |throwing| {
        let preserves = all_descendants(throwing)
            .into_iter()
            .filter(|n| n.kind == "arguments")
            .flat_map(argument_texts)
            .any(|argument| argument == caught)
            || thrown_arguments(throwing).iter().any(|argument| causes.contains(argument));
        !preserves
    })
}

/// Whether the catch block throws a new exception without the caught one.
pub(super) fn drops_the_caught(root: &SyntaxNode, clause: &SyntaxNode) -> bool {
    let caught = kids(clause, "identifier").first().map(|n| text(n)).unwrap_or_default();
    let mut throws = Vec::new();
    for child in &clause.children {
        collect_throws(child, &mut throws);
    }
    dropping(root, clause, &caught, throws).next().is_some()
}

fn argument_texts(arguments: &SyntaxNode) -> Vec<String> {
    let mut texts = Vec::new();
    for child in &arguments.children {
        match child.kind.as_str() {
            EXPRESSION => texts.push(text(child)),
            "expressionList" => texts.extend(kids(child, EXPRESSION).into_iter().map(text)),
            _ => {}
        }
    }
    texts
}

/// The calls that give the exception that the caught one only wraps. Only the reflective and
/// privileged wrappers of the JDK have one, and every type of the clause must be one of them.
fn passed_causes(root: &SyntaxNode, clause: &SyntaxNode, caught: &str) -> Vec<String> {
    let types = clause.child("catchType").map(text).unwrap_or_default();
    let getters = |written: &str| {
        let simple = written.rsplit('.').next().unwrap_or(written);
        let (qualified, getters) = match simple {
            "InvocationTargetException" => (
                "java.lang.reflect.InvocationTargetException",
                &["getCause", "getTargetException"][..],
            ),
            "PrivilegedActionException" => (
                "java.security.PrivilegedActionException",
                &["getCause", "getException"][..],
            ),
            _ => return &[][..],
        };
        if written == qualified || written == simple && library_type(root, simple, qualified) {
            getters
        } else {
            &[][..]
        }
    };
    let names: Vec<&str> = types.split('|').collect();
    let [first, others @ ..] = names.as_slice() else {
        return Vec::new();
    };
    getters(first)
        .iter()
        .filter(|getter| others.iter().all(|other| getters(other).contains(*getter)))
        .map(|getter| format!("{caught}.{getter}()"))
        .collect()
}

/// The arguments of the constructor that a `throw new ...` calls.
fn thrown_arguments(throwing: &SyntaxNode) -> Vec<String> {
    throwing
        .children
        .iter()
        .find(|child| child.kind == EXPRESSION)
        .and_then(|created| created.child("creator"))
        .and_then(|creator| creator.child("classCreatorRest"))
        .and_then(|rest| rest.child("arguments"))
        .map(argument_texts)
        .unwrap_or_default()
}

/// A `throw new ...` in a `catch` clause that does not pass the caught exception on.
pub fn preserve_stack_trace() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "catchClause") {
            let caught = kids(visit.node, "identifier")
                .first()
                .map(|n| text(n))
                .unwrap_or_default();
            let mut throws = Vec::new();
            for child in &visit.node.children {
                collect_throws(child, &mut throws);
            }
            hits.extend(dropping(root, visit.node, &caught, throws).map(|throwing| Hit::at(throwing.span)));
        }
        hits
    })
}

fn pure(written: &str) -> bool {
    !written.contains('(') && !written.contains("new") && !written.contains("->")
}

/// Whether an expression in the statement can do more than compute a value: it indexes an array,
/// reads a member of a class other than its own, which may load that class, or casts a reference.
/// A member of the class itself or of a value that `own` names is only read.
fn may_act(statement: &SyntaxNode, own: &dyn Fn(&str) -> bool) -> bool {
    all_descendants(statement)
        .into_iter()
        .filter(|node| node.kind == EXPRESSION)
        .any(|node| match node.children.as_slice() {
            [_, open, ..] if open.kind == "'['" => true,
            [owner, dot, _] if dot.kind == "'.'" => !own(&chain_root(owner)),
            [open, .., _] if open.kind == "'('" => node.children.iter().any(|c| c.kind == "typeType" && !is_primitive_type(c)),
            _ => false,
        })
}

/// The first name of `a.b.c`.
fn chain_root(owner: &SyntaxNode) -> String {
    match owner.children.as_slice() {
        [left, dot, _] if dot.kind == "'.'" => chain_root(left),
        _ => text(owner),
    }
}

fn is_primitive_type(ty: &SyntaxNode) -> bool {
    matches!(text(ty).as_str(), "int" | "long" | "double" | "float" | "short" | "byte" | "char" | "boolean")
}

fn is_local_work(statement: &SyntaxNode, names: &BTreeSet<String>, own: &dyn Fn(&str) -> bool, update: &Builtin) -> bool {
    let written = text(statement);
    if written == "return;" {
        return true;
    }
    // Reading another class can load it, and indexing and casting are meant to throw.
    if may_act(statement, own) {
        return false;
    }
    if statement.child("localVariableDeclaration").is_some() {
        return pure(&written);
    }
    update
        .whole_captures(&written)
        .is_some_and(|found| names.contains(found.text(1)) && pure(found.text(2)))
}

/// The names whose members are only read, besides the method's and the class's own.
const OWNED: [&str; 9] = ["this", "Integer", "Long", "Short", "Byte", "Character", "Float", "Double", "Math"];

/// Whether the method is `void`, has a statement besides `return;` and only works on its own;
/// `members` is asked only about such a method.
fn is_useless<'m>(method: &SyntaxNode, members: impl FnOnce() -> &'m BTreeSet<String>, update: &Builtin) -> bool {
    let is_void = method.child("typeTypeOrVoid").is_some_and(|t| text(t) == "void");
    let statements: Vec<&SyntaxNode> = method.child("methodBody")
        .and_then(|body| body.child("block"))
        .map(|block| kids(block, BLOCK_STATEMENT))
        .unwrap_or_default();
    if !is_void || statements.iter().all(|s| text(s) == "return;") {
        return false;
    }
    let names: BTreeSet<String> = all_descendants(method)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect();
    let members = members();
    let own = |name: &str| names.contains(name) || members.contains(name) || OWNED.contains(&name);
    statements.iter().all(|s| is_local_work(s, &names, &own, update))
}

/// The names of a class and of its fields.
fn own_members(class: &SyntaxNode) -> BTreeSet<String> {
    let fields = class.child("classBody")
        .map(|body| kids(body, "classBodyDeclaration"))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|member| member.child("memberDeclaration").and_then(|m| m.child("fieldDeclaration")));
    let mut names = BTreeSet::from([name(class)]);
    names.extend(fields.flat_map(all_descendants).filter(|n| n.kind == "variableDeclaratorId").map(text));
    names
}

/// [`own_members`] of the class around a method, listed once for all its methods, by where it starts.
fn members_around<'m>(listed: &'m mut BTreeMap<usize, BTreeSet<String>>, ancestors: &[&SyntaxNode]) -> &'m BTreeSet<String> {
    let class = ancestors.iter().rev().find(|a| a.kind == "classDeclaration");
    let at = class.map_or(usize::MAX, |class| class.span.start_offset());
    listed.entry(at).or_insert_with(|| class.map(|class| own_members(class)).unwrap_or_default())
}

/// A void method that only works on its own parameters and locals.
pub fn useless_void_method() -> FindBoxed {
    let update = Builtin::new("^(\\w+)(?:\\+\\+|--|(?:[-+*/%&|^]|<<|>>>?)?=(?!=)(.*))?;$");
    Box::new(move |root, _| {
        let mut listed = BTreeMap::new();
        visits(root, &|k| k == "methodDeclaration")
            .into_iter()
            .filter(|visit| {
                let up = &visit.ancestors;
                let overrides = up.len() > 1
                    && up[up.len() - 2]
                        .children
                        .iter()
                        .any(|c| text(c).starts_with("@Override"));
                !overrides && is_useless(visit.node, || members_around(&mut listed, up), &update)
            })
            .map(|visit| Hit::with(visit.node.span, name(visit.node)))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::checks::numbers::non_negative::tests::node;

    #[test]
    fn the_members_of_a_class_are_listed_once() {
        let mut class = node("classDeclaration", "", vec![node("identifier", "A", Vec::new())]);
        let mut listed = BTreeMap::new();
        let first: BTreeSet<String> = ["A".to_owned()].into();
        assert_eq!(members_around(&mut listed, &[&class]), &first);
        class.children = Vec::new().into();
        assert_eq!(members_around(&mut listed, &[&class]), &first);
    }
}
