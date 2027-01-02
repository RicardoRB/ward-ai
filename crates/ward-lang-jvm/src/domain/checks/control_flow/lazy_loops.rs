//! Lazy initialization, loops whose condition cannot change, and private lambda fields.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::holder_modifiers;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, leaf_text, leaves, text, visits};

const ASSIGNMENTS: [&str; 14] = [
    "=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>=", "++", "--",
];
const EXITS: [&str; 3] = ["break", "return", "throw"];
const CALL_TOKENS: [&str; 2] = [".", "("];
const STEPS: [&str; 2] = ["++", "--"];
const SEPARATORS_BEFORE_UPDATE: usize = 2;
const DECLARATION_AND_ONE_USE: usize = 2;
/// The leaves that start an element of an array: `name`, `[` and the first of the index.
const ARRAY_NAME_BRACKET_AND_INDEX: usize = 3;

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

// ---- lazy-initialization ----

/// An `if (x == null) x = new T(...)`, with the name.
static LAZY_STORE: LazyLock<Builtin> =
    LazyLock::new(|| regex("^if\\((\\w+)==null\\)\\{?\\1=new[\\w.]+\\("));

fn lazy_name(statement: &SyntaxNode) -> Option<String> {
    if statement.children.first()?.kind != "'if'" {
        return None;
    }
    LAZY_STORE.captures(&text(statement))?.get(1).map(str::to_owned)
}

fn static_field(name: &str, ancestors: &[&SyntaxNode]) -> bool {
    for class in ancestors
        .iter()
        .rev()
        .filter(|a| a.kind == "classDeclaration")
    {
        let Some(body) = crate::domain::checks::members::body(class) else {
            continue;
        };
        let mut found = None;
        for member in crate::domain::checks::members::members(body) {
            let Some(declaration) =
                crate::domain::checks::members::declaration(member).filter(|d| d.kind == crate::domain::checks::members::FIELD)
            else {
                continue;
            };
            if crate::domain::checks::jnodes::field_names(declaration)
                .iter()
                .any(|n| n == name)
            {
                found = Some(holder_modifiers(member).iter().any(|m| m == "static"));
            }
        }
        if let Some(is_static) = found {
            return is_static;
        }
    }
    false
}

fn declared_here(name: &str, ancestors: &[&SyntaxNode]) -> bool {
    let Some(callable) = ancestors
        .iter()
        .find(|a| a.kind == "methodDeclaration" || a.kind == "constructorDeclaration")
    else {
        return false;
    };
    let mut declared = None;
    for node in all_descendants(callable)
        .into_iter()
        .filter(|n| n.kind == "formalParameter" || n.kind == "localVariableDeclaration")
    {
        let ty = node
            .children
            .iter()
            .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
            .map(text)
            .unwrap_or_default();
        for id in all_descendants(node)
            .into_iter()
            .filter(|n| n.kind == "variableDeclaratorId")
        {
            if text(id) == name {
                declared = Some(ty.clone());
            }
        }
    }
    declared.is_some_and(|ty| !ty.is_empty())
}

/// A class literal.
static CLASS_LITERAL: LazyLock<Builtin> = LazyLock::new(|| regex("^\\w+(\\.\\w+)*\\.class$"));

/// Whether the statement runs holding the lock of the class: it sits in a `static synchronized`
/// method, or in a `synchronized (T.class)` block.
fn holds_class_lock(ancestors: &[&SyntaxNode]) -> bool {
    let in_block = ancestors.iter().any(|a| {
        a.kind == "statement"
            && a.children.first().is_some_and(|c| c.kind == "'synchronized'")
            && a.children.get(2).is_some_and(|lock| CLASS_LITERAL.is_match(&text(lock)))
    });
    in_block
        || ancestors
            .iter()
            .rposition(|a| a.kind == "methodDeclaration")
            .and_then(|at| ancestors[..at].iter().rev().find(|a| a.kind == "classBodyDeclaration"))
            .is_some_and(|member| {
                let modifiers = holder_modifiers(member);
                ["static", "synchronized"]
                    .iter()
                    .all(|m| modifiers.iter().any(|x| x == m))
            })
}

/// `if (x == null) x = new T(...)` on a static field.
pub fn lazy_initialization() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "statement")
            .into_iter()
            .filter_map(|visit| {
                let name = lazy_name(visit.node)?;
                (!declared_here(&name, &visit.ancestors)
                    && !holds_class_lock(&visit.ancestors)
                    && static_field(&name, &visit.ancestors))
                    .then(|| Hit::at(visit.node.span))
            })
            .collect()
    })
}

// ---- loop-condition ----

struct LoopParts<'a> {
    condition: Option<&'a SyntaxNode>,
    update: Vec<&'a SyntaxNode>,
    body: &'a SyntaxNode,
}

fn first_expression(nodes: &[SyntaxNode]) -> Option<&SyntaxNode> {
    nodes.iter().find(|p| p.kind == "expression")
}

fn loop_parts(statement: &SyntaxNode) -> Option<LoopParts<'_>> {
    let parts = &statement.children;
    let body = parts.last().filter(|b| b.kind == "statement")?;
    match parts.first()?.kind.as_str() {
        "'while'" => Some(LoopParts {
            condition: first_expression(parts),
            update: Vec::new(),
            body,
        }),
        "'for'" => {
            let control = parts.iter().find(|p| p.kind == "forControl")?;
            let mut separators = 0;
            let mut update = Vec::new();
            for part in &control.children {
                if separators >= SEPARATORS_BEFORE_UPDATE {
                    update.push(part);
                }
                separators += usize::from(part.kind == "';'");
            }
            Some(LoopParts {
                condition: first_expression(&control.children),
                update,
                body,
            })
        }
        _ => None,
    }
}

fn changes(all: &[&SyntaxNode], index: usize) -> bool {
    let after = all
        .get(index + 1)
        .is_some_and(|l| ASSIGNMENTS.contains(&leaf_text(l)));
    let before = index > 0 && STEPS.contains(&leaf_text(all[index - 1]));
    after || before
}

fn unchanged(parts: &LoopParts<'_>, condition: &SyntaxNode, names: &BTreeSet<String>) -> bool {
    let mut all = leaves(parts.body);
    all.extend(leaves(condition));
    for part in &parts.update {
        all.extend(leaves(part));
    }
    for (index, leaf) in all.iter().enumerate() {
        let written = leaf_text(leaf);
        if EXITS.contains(&written) || (names.contains(written) && changes(&all, index)) {
            return false;
        }
    }
    true
}

/// Whether the body calls something that can write an element the condition reads: an array of
/// the condition that is not only this method's.
fn filled_by_a_call(parts: &LoopParts<'_>, condition: &[&SyntaxNode], method: &SyntaxNode) -> bool {
    leaves(parts.body).iter().any(|l| leaf_text(l) == "(")
        && condition.windows(ARRAY_NAME_BRACKET_AND_INDEX).any(|part| {
            let by_variable = part[2].kind == "IDENTIFIER";
            leaf_text(part[1]) == "[" && !held_only_here(method, leaf_text(part[0]), by_variable)
        })
}

/// Whether `method` only indexes or measures the array `name`, outside any lambda and local class,
/// and creates it, so that no other code holds it. An array that the method received may be held
/// elsewhere, but where a variable that never changes picks the element (`by_variable`), the
/// forgotten step of that variable is the likely reason, not a write from outside.
fn held_only_here(method: &SyntaxNode, name: &str, by_variable: bool) -> bool {
    let nodes = all_descendants(method);
    let declarations: Vec<&&SyntaxNode> = nodes
        .iter()
        .filter(|n| n.kind == "variableDeclaratorId" && leaves(n).first().is_some_and(|l| leaf_text(l) == name))
        .collect();
    let created = !declarations.is_empty()
        && declarations.iter().all(|id| {
            nodes
                .iter()
                .find(|n| n.kind == "variableDeclarator" && n.children.iter().any(|c| std::ptr::eq(c, **id)))
                .is_some_and(|declarator| creates_an_array(declarator))
        });
    (created || by_variable) && !passed_on(method, name, &declarations) && !captured(&nodes, name)
}

/// Whether the declarator starts with `new T[..]` or `{..}`.
fn creates_an_array(declarator: &SyntaxNode) -> bool {
    declarator
        .children
        .iter()
        .find(|c| c.kind == "variableInitializer")
        .is_some_and(|initializer| {
            let written = leaves(initializer);
            written.first().is_some_and(|l| matches!(leaf_text(l), "new" | "{"))
                && written.last().is_some_and(|l| matches!(leaf_text(l), "]" | "}"))
        })
}

/// Whether `name` is written anywhere but where it is declared, before `[` or before `.length`.
fn passed_on(method: &SyntaxNode, name: &str, declarations: &[&&SyntaxNode]) -> bool {
    let all = leaves(method);
    all.iter().enumerate().any(|(index, leaf)| {
        let declared = declarations.iter().any(|id| leaves(id).first().is_some_and(|l| l.span == leaf.span));
        let next = |offset: usize| all.get(index + offset).map(|l| leaf_text(l));
        leaf_text(leaf) == name && !declared && next(1) != Some("[") && !(next(1) == Some(".") && next(2) == Some("length"))
    })
}

fn captured(nodes: &[&SyntaxNode], name: &str) -> bool {
    nodes
        .iter()
        .filter(|n| n.kind == "lambdaExpression" || n.kind == "classBody")
        .any(|n| leaves(n).iter().any(|l| leaf_text(l) == name))
}

fn stuck(parts: &LoopParts<'_>, locals: &BTreeSet<String>, method: &SyntaxNode) -> bool {
    let Some(condition) = parts.condition else {
        return false;
    };
    let read = leaves(condition);
    let names: BTreeSet<String> = read
        .iter()
        .filter(|l| l.kind == "IDENTIFIER")
        .map(|l| leaf_text(l).to_owned())
        .collect();
    !names.is_empty()
        && names.is_subset(locals)
        && !filled_by_a_call(parts, &read, method)
        && !read.iter().any(|l| CALL_TOKENS.contains(&leaf_text(l)))
        && unchanged(parts, condition, &names)
}

fn enclosing_method<'a>(visit: &Visit<'a>) -> Option<&'a SyntaxNode> {
    visit
        .ancestors
        .iter()
        .find(|a| a.kind == "methodDeclaration" || a.kind == "constructorDeclaration")
        .copied()
}

fn locals(method: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(method)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect()
}

/// A loop whose condition reads only locals that nothing in the loop changes, with no exit.
pub fn loop_condition() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "statement")
            .into_iter()
            .filter(|visit| {
                enclosing_method(visit).is_some_and(|method| {
                    let names = locals(method);
                    !names.is_empty()
                        && loop_parts(visit.node).is_some_and(|parts| stuck(&parts, &names, method))
                })
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

// ---- private-lambda-field ----

/// The start of a lambda, or a method reference.
static FUNCTION_VALUE: LazyLock<Builtin> =
    LazyLock::new(|| regex("^(?:\\w+|\\([^()]*\\))->|^[\\w.<>]+::\\w+$"));

fn holds_lambda(declarator: &SyntaxNode) -> bool {
    let written = text(declarator);
    written
        .split_once('=')
        .is_some_and(|(_, value)| FUNCTION_VALUE.is_match(value))
}

/// A private field that holds a lambda or method reference and is read at most once.
pub fn private_lambda_field() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "fieldDeclaration") {
            let private = visit
                .ancestors
                .iter()
                .rev()
                .find(|a| a.kind == "classBodyDeclaration")
                .is_some_and(|member| holder_modifiers(member).iter().any(|m| m == "private"));
            let declarators: Vec<&SyntaxNode> = all_descendants(visit.node)
                .into_iter()
                .filter(|n| n.kind == "variableDeclarator")
                .collect();
            if !private || declarators.len() != 1 || !holds_lambda(declarators[0]) {
                continue;
            }
            let name = all_descendants(declarators[0])
                .into_iter()
                .find(|n| n.kind == "identifier")
                .map(text)
                .unwrap_or_default();
            let uses = visits(root, &|k| k == "identifier")
                .into_iter()
                .filter(|v| text(v.node) == name)
                .count();
            if uses <= DECLARATION_AND_ONE_USE {
                hits.push(Hit::at(visit.node.span));
            }
        }
        hits
    })
}
