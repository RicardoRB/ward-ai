//! Java checks on the members of a class and on the statements of a block.
use super::jnodes::{Member, field_names, kid, kids, members_of, name};
use super::members;
use super::statements::declares_modifier;
use super::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn escaped(name: &str) -> String {
    name.chars()
        .flat_map(|c| {
            if c.is_alphanumeric() || c == '_' {
                vec![c]
            } else {
                vec!['\\', c]
            }
        })
        .collect()
}

fn calls_constructor(statement: &SyntaxNode) -> bool {
    let written = text(statement);
    written.starts_with("super(") || written.starts_with("this(")
}

/// A local declared with a type before another kind of statement, or declared with an initializer.
pub fn local_declaration_order() -> FindBoxed {
    Box::new(|root, _| {
        let mut found = Vec::new();
        for visit in visits(root, &|k| k == "block") {
            let statements = kids(visit.node, "blockStatement");
            // Before Java 25 nothing may stand before `super(...)` or `this(...)`, so the
            // declarations start after it.
            let first_other = statements
                .iter()
                .enumerate()
                .position(|(at, s)| kid(s, "localVariableDeclaration").is_none() && !(at == 0 && calls_constructor(s)));
            for (index, statement) in statements.iter().enumerate() {
                let Some(declaration) = kid(statement, "localVariableDeclaration") else {
                    continue;
                };
                let other_seen = first_other.is_some_and(|other| other < index);
                let initialized = all_descendants(declaration).iter().any(|n| n.kind == "'='");
                if kid(declaration, "'var'").is_none() && (other_seen || initialized) {
                    found.push(Hit::at(declaration.span));
                }
            }
        }
        found
    })
}

fn lock_of(statement: &SyntaxNode) -> String {
    let written = statement
        .children
        .iter()
        .find(|c| c.kind == "parExpression" || c.kind == "expression")
        .map(text)
        .unwrap_or_default();
    let bare = written.strip_prefix('(').map_or(written.as_str(), |rest| {
        rest.strip_suffix(')').unwrap_or(rest)
    });
    bare.strip_prefix("this.").unwrap_or(bare).to_owned()
}

fn tests_lock(statement: &SyntaxNode, fields: &[String]) -> bool {
    let lock = lock_of(statement);
    let written = text(statement);
    let quoted = escaped(&lock);
    let tail = written
        .find('{')
        .map_or(written.as_str(), |at| &written[at..]);
    fields.contains(&lock)
        && pattern(&format!(
            "(?:\\b|this\\.){quoted}[!=]=null|null[!=]=(?:this\\.)?{quoted}\\b"
        ))
        .is_match(tail)
}

/// A `synchronized` block whose lock field is tested against null.
pub fn synchronized_null_check() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .flat_map(|visit| {
                let fields: Vec<String> = members_of(visit.node)
                    .iter()
                    .filter(|m| m.node.kind == members::FIELD)
                    .flat_map(|m| field_names(m.node))
                    .collect();
                all_descendants(visit.node)
                    .into_iter()
                    .filter(|n| {
                        n.kind == "statement"
                            && n.children.iter().any(|c| c.kind == "'synchronized'")
                    })
                    .filter(|n| tests_lock(n, &fields))
                    .map(|n| Hit::with(n.span, lock_of(n)))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

fn throws_in(node: &SyntaxNode) -> bool {
    node.children.iter().any(|child| {
        !matches!(child.kind.as_str(), "lambdaExpression" | "classBody")
            && (child.kind == "'throw'" || throws_in(child))
    })
}

fn has_final_finalize(class: &SyntaxNode) -> bool {
    members_of(class)
        .iter()
        .any(|m| m.holder.children.iter().any(|c| text(c) == "final") && name(m.node) == "finalize")
}

/// A constructor of an extensible class that throws.
pub fn constructor_throw() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .filter(|v| {
                !declares_modifier(&v.ancestors, "final")
                    && !declares_modifier(&v.ancestors, "private")
            })
            .filter(|v| !has_final_finalize(v.node))
            .flat_map(|v| {
                members_of(v.node)
                    .into_iter()
                    .filter(|m| !m.holder.children.iter().any(|c| text(c) == "private"))
                    .filter(|m| m.node.kind == members::CONSTRUCTOR && throws_in(m.node))
                    .map(|m| Hit::at(m.node.span))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

/// A field named like its class, whatever the case.
pub fn field_named_after_class() -> FindBoxed {
    members_named_after_class(
        |m| {
            if m.node.kind == members::FIELD {
                field_names(m.node)
            } else {
                Vec::new()
            }
        },
        |member, class_name| member.eq_ignore_ascii_case(class_name),
    )
}

/// A method named exactly like its class.
pub fn method_named_after_class() -> FindBoxed {
    members_named_after_class(
        |m| {
            if m.node.kind == members::METHOD {
                vec![name(m.node)]
            } else {
                Vec::new()
            }
        },
        |member, class_name| member == class_name,
    )
}

/// The members `select` names in each class, kept when `same` says the name is the class's.
fn members_named_after_class(
    select: fn(&Member<'_>) -> Vec<String>,
    same: fn(&str, &str) -> bool,
) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .flat_map(|v| {
                let class_name = name(v.node);
                members_of(v.node)
                    .into_iter()
                    .flat_map(|m| {
                        let names = select(&m);
                        names.into_iter().map(move |n| (m.node, n))
                    })
                    .filter(|(_, n)| same(n, &class_name))
                    .map(|(node, n)| Hit::with(node.span, n))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

/// An `add` of the loop variable inside a loop over `entrySet()`.
pub fn entry_set_reuse() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "statement")
            .into_iter()
            .map(|v| v.node)
            .filter(|n| n.children.first().is_some_and(|c| c.kind == "'for'"))
            .flat_map(|loop_node| {
                let inside = all_descendants(loop_node);
                let variable = inside
                    .iter()
                    .find(|n| n.kind == "variableDeclaratorId")
                    .map(|n| text(n));
                let over_entries = inside
                    .iter()
                    .any(|n| n.kind == "expression" && text(n).ends_with(".entrySet()"));
                let (Some(variable), true, Some(body)) =
                    (variable, over_entries, loop_node.children.last())
                else {
                    return Vec::new();
                };
                let add = pattern(&format!("^[\\w.]+\\.add\\({}\\)$", escaped(&variable)));
                all_descendants(body)
                    .into_iter()
                    .filter(|n| n.kind == "expression" && add.is_whole_match(&text(n)))
                    .map(|n| Hit::at(n.span))
                    .collect()
            })
            .collect()
    })
}
