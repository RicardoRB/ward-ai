//! Java checks on parameters, local variables, parentheses and method counts.
use crate::domain::checks::library_names::from_packages;
use crate::domain::checks::jnodes::{holder_modifiers, kids};
use crate::domain::checks::jsyntax::{assignment_target, class_members, is_assignment, method_of};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use crate::domain::checks::written_names::writes;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::regex::Builtin;

const EXPRESSION: &str = "expression";
const BLOCK: &str = "block";
const IDENTIFIER: &str = "identifier";
const PARAMETER: &str = "formalParameter";
const PARAMETER_ID: &str = "variableDeclaratorId";
const WRAPPED: usize = 3;

fn parameter_name(parameter: &SyntaxNode) -> String {
    kids(parameter, PARAMETER_ID)
        .into_iter()
        .flat_map(|id| kids(id, IDENTIFIER))
        .map(text)
        .next()
        .unwrap_or_default()
}

fn identifiers_in_body(method: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(method)
        .into_iter()
        .filter(|n| n.kind == "methodBody")
        .flat_map(all_descendants)
        .filter(|n| n.kind == IDENTIFIER)
        .map(text)
        .collect()
}

/// Whether the body with these ancestors is that of a class with a supertype, which alone can make
/// it serializable. Serialization ignores the hooks of records and enums.
fn may_be_serializable(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.last().is_some_and(|class| {
        class.kind == "classDeclaration" && class.children.iter().any(|c| matches!(c.kind.as_str(), "'extends'" | "'implements'"))
    })
}

/// Whether the method is the private `readObject` or `writeObject` that serialization calls: the
/// JDK finds it by its one stream parameter, so the parameter stays whether or not it is used.
fn serialization_hook(root: &SyntaxNode, method: &SyntaxNode) -> bool {
    let stream = match method.child(IDENTIFIER).map(text).as_deref() {
        Some("readObject") => "ObjectInputStream",
        Some("writeObject") => "ObjectOutputStream",
        _ => return false,
    };
    let types: Vec<String> = kids(method, "formalParameters")
        .into_iter()
        .flat_map(all_descendants)
        .filter(|p| p.kind == PARAMETER)
        .filter_map(|p| p.child("typeType").map(text))
        .collect();
    method.child("typeTypeOrVoid").is_some_and(|result| text(result) == "void")
        && matches!(types.as_slice(), [only] if only.rsplit('.').next() == Some(stream) && from_packages(root, only, &["java.io"]))
}

fn unused_parameters(method: &SyntaxNode) -> Vec<Hit> {
    let named = identifiers_in_body(method);
    kids(method, "formalParameters")
        .into_iter()
        .flat_map(all_descendants)
        .filter(|p| p.kind == PARAMETER)
        .filter_map(|p| {
            let name = parameter_name(p);
            (!name.is_empty() && !named.contains(&name)).then(|| Hit::with(p.span, name))
        })
        .collect()
}

/// A parameter that the method body never names.
pub fn unused_formal_parameter(check_all: bool) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == "classBody")
            .into_iter()
            .flat_map(|v| {
                let serializable = may_be_serializable(&v.ancestors);
                class_members(v.node).into_iter().map(move |member| (member, serializable))
            })
            .filter(|(m, _)| check_all || holder_modifiers(m).iter().any(|w| w == "private"))
            .filter_map(|(member, serializable)| {
                let words = holder_modifiers(member);
                let hook = serializable && words.iter().any(|w| w == "private") && !words.iter().any(|w| w == "static");
                method_of(member).filter(|method| !(hook && serialization_hook(root, method)))
            })
            .flat_map(unused_parameters)
            .collect()
    })
}

fn is_final(declaration: &SyntaxNode) -> bool {
    kids(declaration, "variableModifier")
        .into_iter()
        .any(|m| leaves(m).iter().any(|l| leaf_text(l) == "final"))
}

fn owner_with_body<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    let node = ancestors
        .iter()
        .rfind(|n| !matches!(n.kind.as_str(), "formalParameters" | "formalParameterList"))?;
    let declares = node.kind == "methodDeclaration" || node.kind == "constructorDeclaration";
    (declares && all_descendants(node).iter().any(|n| n.kind == BLOCK)).then_some(*node)
}

fn assigned(name: &str, owner: &SyntaxNode) -> bool {
    all_descendants(owner)
        .iter()
        .any(|n| n.kind == EXPRESSION && writes(&text(n), name))
}

fn used(name: &str, owner: &SyntaxNode) -> bool {
    all_descendants(owner)
        .into_iter()
        .filter(|n| n.kind == BLOCK)
        .flat_map(all_descendants)
        .any(|n| n.kind == IDENTIFIER && text(n) == name)
}

/// A parameter that is read but never assigned and not declared `final`.
pub fn final_parameters() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == PARAMETER)
            .into_iter()
            .filter(|v| !is_final(v.node))
            .filter_map(|v| {
                let owner = owner_with_body(&v.ancestors)?;
                let name = all_descendants(v.node)
                    .into_iter()
                    .filter(|n| n.kind == PARAMETER_ID)
                    .flat_map(|id| kids(id, IDENTIFIER))
                    .map(text)
                    .next()
                    .unwrap_or_default();
                (!assigned(&name, owner) && used(&name, owner))
                    .then(|| Hit::with(v.node.span, name))
            })
            .collect()
    })
}

fn is_parenthesized(primary: &SyntaxNode) -> bool {
    primary.children.len() == WRAPPED && primary.children[0].kind == "'('"
}

fn is_atomic(expression: &SyntaxNode) -> bool {
    let parts = &expression.children;
    let second = |kind: &str| parts.get(1).is_some_and(|p| p.kind == kind);
    expression.kind == EXPRESSION
        && (parts.len() == 1
            || (parts.len() == WRAPPED && second("'.'"))
            || (parts.len() == WRAPPED + 1 && second("'['"))
            || (parts.len() == 2 && parts[0].kind == "'new'"))
}

fn is_return(owner: &SyntaxNode, wrapper: &SyntaxNode) -> bool {
    owner.kind == "statement"
        && owner.children.len() > 1
        && owner.children[0].kind == "'return'"
        && std::ptr::eq(&owner.children[1], wrapper)
}

fn is_assigned_value(owner: &SyntaxNode, wrapper: &SyntaxNode) -> bool {
    is_assignment(owner) && std::ptr::eq(&owner.children[2], wrapper)
}

fn is_whole_value(ancestors: &[&SyntaxNode]) -> bool {
    let [.., owner, wrapper] = ancestors else {
        return false;
    };
    is_return(owner, wrapper)
        || matches!(
            owner.kind.as_str(),
            "variableInitializer" | "expressionList"
        )
        || is_assigned_value(owner, wrapper)
}

/// Parentheses around a whole value or an atomic expression.
pub fn unnecessary_parentheses() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "primary")
            .into_iter()
            .filter(|v| is_parenthesized(v.node))
            .filter(|v| is_atomic(&v.node.children[1]) || is_whole_value(&v.ancestors))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

/// The limits of the methods one type may declare, in total and by visibility.
pub struct MethodLimits {
    /// All methods.
    pub total: usize,
    /// Private methods.
    pub private: usize,
    /// Package-private methods.
    pub package: usize,
    /// Protected methods.
    pub protected: usize,
    /// Public methods.
    pub public: usize,
}

const METHODS: [&str; 4] = [
    "methodDeclaration",
    "genericMethodDeclaration",
    "interfaceMethodDeclaration",
    "genericInterfaceMethodDeclaration",
];
const BODIES: [&str; 2] = ["classBody", "interfaceBody"];

fn declares_method(member: &SyntaxNode) -> bool {
    member.children.iter().any(|c| {
        METHODS.contains(&c.kind.as_str())
            || (!BODIES.contains(&c.kind.as_str()) && declares_method(c))
    })
}

fn visibility(member: &SyntaxNode, in_interface: bool) -> &'static str {
    let modifiers: String = kids(member, "modifier")
        .into_iter()
        .map(|m| format!(" {}", text(m)))
        .collect();
    if modifiers.contains("private") {
        "private"
    } else if modifiers.contains("protected") {
        "protected"
    } else if modifiers.contains("public") || in_interface {
        "public"
    } else {
        "package"
    }
}

/// A type that declares more methods than a limit allows.
pub fn method_count(limits: MethodLimits) -> FindBoxed {
    Box::new(move |root, _| {
        let mut found = Vec::new();
        for visit in visits(root, &|k| BODIES.contains(&k)) {
            let body = visit.node;
            let in_interface = body.kind == "interfaceBody";
            let seen: Vec<&str> = body
                .children
                .iter()
                .filter(|m| {
                    matches!(
                        m.kind.as_str(),
                        "classBodyDeclaration" | "interfaceBodyDeclaration"
                    ) && declares_method(m)
                })
                .map(|m| visibility(m, in_interface))
                .collect();
            let count = |wanted: &str| seen.iter().filter(|v| **v == wanted).count();
            let rows = [
                (seen.len(), limits.total),
                (count("private"), limits.private),
                (count("package"), limits.package),
                (count("protected"), limits.protected),
                (count("public"), limits.public),
            ];
            found.extend(rows.into_iter().filter(|(value, max)| value > max).map(
                |(value, max)| Hit::with_limit(body.span, value.to_string(), max.to_string()),
            ));
        }
        found
    })
}

fn init_never(later: &[&SyntaxNode], name: &str) -> bool {
    later.iter().all(|s| !reassigns(s, name))
}

fn assigns(node: &SyntaxNode, name: &str) -> bool {
    is_assignment(node) && assignment_target(node) == name
}

fn increments(node: &SyntaxNode, name: &str) -> bool {
    let [first, second] = node.children.as_slice() else {
        return false;
    };
    let step = |n: &SyntaxNode| matches!(n.kind.as_str(), "'++'" | "'--'");
    (step(first) && text(second) == name) || (step(second) && text(first) == name)
}

fn changes(node: &SyntaxNode, name: &str) -> bool {
    node.kind == EXPRESSION && (assigns(node, name) || increments(node, name))
}

fn reassigns(statement: &SyntaxNode, name: &str) -> bool {
    all_descendants(statement)
        .into_iter()
        .any(|n| changes(n, name))
}

fn assigned_once(later: &[&SyntaxNode], name: &str) -> bool {
    let assigning: Vec<&&SyntaxNode> = later.iter().filter(|s| reassigns(s, name)).collect();
    let [only] = assigning.as_slice() else {
        return false;
    };
    // A value written inside a loop is written again on each round, so the variable cannot be final.
    let in_loop = all_descendants(only).into_iter().any(|n| {
        n.kind == "statement"
            && n.children
                .first()
                .is_some_and(|c| matches!(c.kind.as_str(), "'do'" | "'while'" | "'for'"))
                && reassigns(n, name)
    });
    !in_loop
        && all_descendants(only)
            .iter()
            .filter(|n| changes(n, name))
            .count()
            == 1
            && all_descendants(only)
            .into_iter()
            .find(|n| n.kind == EXPRESSION)
            .is_some_and(|n| assigns(n, name))
}

fn declarators(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if child.kind == "variableDeclarator" {
            found.push(child);
        } else if !matches!(child.kind.as_str(), BLOCK | "classBody") {
            found.extend(declarators(child));
        }
    }
    found
}

fn first_leaf(node: &SyntaxNode) -> Option<&SyntaxNode> {
    leaves(node).into_iter().next()
}

static NAME: LazyLock<Builtin> = LazyLock::new(|| Builtin::new("[A-Za-z_$][\\w$]*"));

fn is_name(written: &str) -> bool {
    NAME.is_whole_match(written)
}

fn never_final_locals<'a>(
    statements: &[&'a SyntaxNode],
    index: usize,
    declaration: &'a SyntaxNode,
) -> Vec<Hit> {
    let later = &statements[index + 1..];
    declarators(declaration)
        .into_iter()
        .filter_map(|declarator| {
            let initialized = declarator.child("variableInitializer").is_some();
            let leaf = first_leaf(declarator)?;
            let written = leaf_text(leaf).to_owned();
            let stays = if initialized {
                init_never(later, &written)
            } else {
                assigned_once(later, &written)
            };
            (is_name(&written) && stays).then(|| Hit::with(leaf.span, written))
        })
        .collect()
}

fn block_locals(block: &SyntaxNode) -> Vec<Hit> {
    let statements = kids(block, "blockStatement");
    let mut found = Vec::new();
    for (index, statement) in statements.iter().enumerate() {
        for declaration in kids(statement, "localVariableDeclaration")
            .into_iter()
            .filter(|d| !is_final(d))
        {
            found.extend(never_final_locals(&statements, index, declaration));
        }
    }
    found
}

fn enhanced_loops(root: &SyntaxNode) -> Vec<Hit> {
    visits(root, &|k| k == "enhancedForControl")
        .into_iter()
        .filter_map(|visit| {
            let control = visit.node;
            let loop_node = visit
                .ancestors
                .iter()
                .rfind(|a| a.kind == "statement")
                .copied()
                .unwrap_or(control);
            let leaf = first_leaf(control.child(PARAMETER_ID)?)?;
            let written = leaf_text(leaf).to_owned();
            let skipped = is_final(control) || !is_name(&written) || reassigns(loop_node, &written);
            (!skipped).then(|| Hit::with(leaf.span, written))
        })
        .collect()
}

/// A local variable that is never reassigned and not declared `final`. The unnamed variable `_` has
/// no name to reassign, so `final` says nothing about it.
pub fn final_local_variable() -> FindBoxed {
    Box::new(|root, _| {
        let mut found: Vec<Hit> = visits(root, &|k| k == BLOCK)
            .into_iter()
            .flat_map(|v| block_locals(v.node))
            .collect();
        found.extend(enhanced_loops(root));
        found.retain(|hit| hit.value != "_");
        found
    })
}
