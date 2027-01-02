//! Checks on statement counts, caught exceptions, qualifiers, EJB fields, casts and logging.
use crate::domain::tree_shapes::CAST_PARTS;
use super::dominance::{dominated, member_start, written_targets};
use crate::domain::checks::calls::call_match::call_arguments;
use super::jnodes::{annotation_simple_name, holder_modifiers, kid, kids, members_of, simple_name};
use crate::domain::checks::imports::import_declarations;
use super::jsyntax::{assignment_target, is_assignment};
use super::members;
use crate::domain::checks::fields::replaced_field::replaced_by_call;
use super::finder_checks::{FindBoxed, Hit, TypedFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::{first_descendant, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

// ---- ncss ----

const TYPES: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];
const COUNTED: [&str; 10] = [
    "statement",
    "localVariableDeclaration",
    "fieldDeclaration",
    "methodDeclaration",
    "constructorDeclaration",
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];

fn counts(node: &SyntaxNode) -> bool {
    let wraps_block =
        node.kind == "statement" && node.children.len() == 1 && node.children[0].kind == "block";
    COUNTED.contains(&node.kind.as_str()) && !wraps_block
}

fn count(node: &SyntaxNode, skips: &[&str]) -> usize {
    node.children
        .iter()
        .map(|child| {
            usize::from(counts(child))
                + if skips.contains(&child.kind.as_str()) {
                    0
                } else {
                    count(child, skips)
                }
        })
        .sum()
}

fn over(node: &SyntaxNode, value: usize, max: usize) -> Option<Hit> {
    (value > max).then(|| Hit::with_limit(node.span, value.to_string(), max.to_string()))
}

/// A method, type or file with more non-commenting source statements than allowed.
pub fn ncss(method_max: usize, class_max: usize, file_max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| {
            k == "methodDeclaration" || k == "constructorDeclaration"
        }) {
            hits.extend(over(
                visit.node,
                1 + count(visit.node, &["classBody", "classDeclaration"]),
                method_max,
            ));
        }
        for visit in visits(root, &|k| TYPES.contains(&k)) {
            hits.extend(over(visit.node, 1 + count(visit.node, &TYPES), class_max));
        }
        for visit in visits(root, &|k| k == "compilationunit") {
            hits.extend(over(visit.node, count(visit.node, &[]), file_max));
        }
        hits
    })
}

// ---- exception-flow ----

fn plain_name(qualified: &str) -> String {
    let trimmed = qualified.trim();
    trimmed.rsplit('.').next().unwrap_or(trimmed).to_owned()
}

/// Whether a catch clause throws, so it only cleans up and the exception goes on.
fn throws_again(clause: &SyntaxNode) -> bool {
    visits(clause, &|k| k == "statement").iter().any(|inner| {
        inner
            .node
            .children
            .first()
            .is_some_and(|first| text(first) == "throw")
    })
}

fn caught_types(try_statement: &SyntaxNode) -> BTreeSet<String> {
    kids(try_statement, "catchClause")
        .into_iter()
        .filter(|clause| !throws_again(clause))
        .flat_map(|clause| kids(clause, "catchType"))
        .flat_map(|catch_type| {
            text(catch_type)
                .split('|')
                .map(plain_name)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn thrown_type(throw: &SyntaxNode) -> String {
    first_descendant(throw, "createdName", &BTreeSet::new())
        .map(|name| plain_name(&text(name)))
        .unwrap_or_default()
}

/// A `throw new` inside a `try` whose `catch` takes the same type.
pub fn exception_flow() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "statement") {
            if !text(visit.node).starts_with("try") {
                continue;
            }
            let caught = caught_types(visit.node);
            let Some(block) = kid(visit.node, "block").filter(|_| !caught.is_empty()) else {
                continue;
            };
            hits.extend(
                visits(block, &|k| k == "statement")
                    .into_iter()
                    .filter(|inner| text(inner.node).starts_with("thrownew"))
                    .filter(|inner| caught.contains(&thrown_type(inner.node)))
                    .map(|inner| Hit::at(inner.node.span)),
            );
        }
        hits
    })
}

/// A `return` that assigns to a local variable or parameter of its method, not to a field.
pub fn dead_store_in_return() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "statement")
            .into_iter()
            .filter_map(|visit| {
                let [first, value, ..] = visit.node.children.as_slice() else {
                    return None;
                };
                let name = assigned_name(first, value)?;
                let owner = visit.ancestors.iter().rev().find(|a| {
                    matches!(
                        a.kind.as_str(),
                        "methodDeclaration" | "constructorDeclaration" | "lambdaExpression"
                    )
                })?;
                declares(owner, &name).then(|| Hit::at(visit.node.span))
            })
            .collect()
    })
}

fn assigned_name(first: &SyntaxNode, value: &SyntaxNode) -> Option<String> {
    if first.kind != "'return'" || !is_assignment(value) {
        return None;
    }
    let target = assignment_target(value);
    target
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
        .then_some(target)
}

fn declares(owner: &SyntaxNode, name: &str) -> bool {
    all_descendants(owner)
        .into_iter()
        .any(|n| n.kind == "variableDeclaratorId" && text(n) == name)
}

// ---- pattern-compile-in-loop ----

fn is_loop(node: &SyntaxNode) -> bool {
    node.kind == "statement"
        && node
            .children
            .first()
            .is_some_and(|first| matches!(first.kind.as_str(), "'for'" | "'while'" | "'do'"))
}

/// The names a loop declares or assigns, so a value built from one changes on each pass.
fn changing_names(looped: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(looped)
        .into_iter()
        .filter_map(|n| {
            if n.kind == "variableDeclaratorId" {
                Some(text(n))
            } else {
                is_assignment(n).then(|| assignment_target(n))
            }
        })
        .collect()
}

/// A `Pattern.compile` in a loop whose argument the loop does not change, so one compile before
/// the loop would do.
pub fn pattern_compile_in_loop() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter_map(|visit| {
                let [receiver, dot, call] = visit.node.children.as_slice() else {
                    return None;
                };
                let named = call.children.first().is_some_and(|n| text(n) == "compile");
                let on_pattern = matches!(text(receiver).as_str(), "Pattern" | "java.util.regex.Pattern");
                if dot.kind != "'.'" || call.kind != "methodCall" || !named || !on_pattern {
                    return None;
                }
                let looped = visit.ancestors.iter().rev().find(|a| is_loop(a))?;
                let changing = changing_names(looped);
                let varies = all_descendants(call)
                    .into_iter()
                    .any(|n| n.kind == "identifier" && changing.contains(&text(n)));
                (!varies).then(|| Hit::at(visit.node.span))
            })
            .collect()
    })
}

// ---- qualifier-count ----

const DECLARATIONS: [&str; 4] = [
    "formalParameter",
    "localVariableDeclaration",
    "classBodyDeclaration",
    "typeDeclaration",
];

fn annotation_names(declaration: &SyntaxNode) -> Vec<String> {
    let mut texts = holder_modifiers(declaration);
    texts.extend(kids(declaration, "variableModifier").into_iter().map(text));
    texts.into_iter().filter(|t| t.starts_with('@')).collect()
}

fn qualifier_names(root: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::from(["Named".to_owned()]);
    for visit in visits(root, &|k| k == "annotationTypeDeclaration") {
        let qualifier = visit
            .ancestors
            .iter()
            .rev()
            .find(|a| DECLARATIONS.contains(&a.kind.as_str()))
            .is_some_and(|wrapper| {
                annotation_names(wrapper)
                    .iter()
                    .any(|t| annotation_simple_name(t) == "Qualifier")
            });
        if qualifier && let Some(id) = kid(visit.node, "identifier") {
            names.insert(text(id));
        }
    }
    names
}

/// A declaration with two or more qualifier annotations.
pub fn qualifier_count() -> FindBoxed {
    Box::new(|root, _| {
        let qualifiers = qualifier_names(root);
        visits(root, &|k| DECLARATIONS.contains(&k))
            .into_iter()
            .filter(|visit| {
                let distinct: BTreeSet<String> = annotation_names(visit.node)
                    .iter()
                    .map(|t| annotation_simple_name(t).to_owned())
                    .filter(|n| qualifiers.contains(n))
                    .collect();
                distinct.len() >= 2
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

// ---- static-ejb-field ----

const EJB_ANNOTATIONS: [&str; 4] = ["@Stateless", "@Stateful", "@Singleton", "@MessageDriven"];
const EJB_INTERFACES: [&str; 5] = [
    "SessionBean",
    "EJBHome",
    "EJBLocalObject",
    "EJBLocalHome",
    "EJBObject",
];

/// Whether the annotation `bare` (without `@` and arguments) names a dependency-injection
/// annotation, written qualified or imported from an `inject` package.
fn is_injection_annotation(root: &SyntaxNode, bare: &str) -> bool {
    let in_inject = |package: &str| package.rsplit('.').next() == Some("inject");
    match bare.rsplit_once('.') {
        Some((package, _)) => in_inject(package),
        None => import_declarations::declarations(root).iter().any(|import| {
            !import.is_static
                && if import.star {
                    in_inject(&import.name)
                } else {
                    import.name.rsplit('.').next() == Some(bare) && in_inject(import.parent())
                }
        }),
    }
}

fn is_ejb(root: &SyntaxNode, class: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let annotated = ancestors
        .iter()
        .rev()
        .find(|a| a.kind == "classBodyDeclaration" || a.kind == "typeDeclaration")
        .is_some_and(|wrapper| {
            holder_modifiers(wrapper).iter().any(|a| {
                let bare = &a.split('(').next().unwrap_or(a)[1.min(a.len())..];
                EJB_ANNOTATIONS.contains(&format!("@{}", simple_name(bare)).as_str())
                    && !is_injection_annotation(root, bare)
            })
        });
    annotated
        || kids(class, "typeList")
            .into_iter()
            .flat_map(all_descendants)
            .filter(|n| n.kind == "identifier")
            .any(|n| EJB_INTERFACES.contains(&text(n).as_str()))
}

/// A static non-final field of an EJB.
pub fn static_ejb_field() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "classDeclaration") {
            if !is_ejb(root, visit.node, &visit.ancestors) {
                continue;
            }
            hits.extend(
                members_of(visit.node)
                    .into_iter()
                    .filter(|m| m.node.kind == members::FIELD)
                    .filter(|m| {
                        let modifiers = holder_modifiers(m.holder);
                        modifiers.iter().any(|x| x == "static")
                            && !modifiers.iter().any(|x| x == "final")
                    })
                    .map(|m| Hit::at(m.node.span)),
            );
        }
        hits
    })
}

// ---- cast-types ----

/// What `cast-types` reads.
#[must_use]
pub fn cast_need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Type])
}

/// Whether an `instanceof` of the same value and the type of the cast dominates the cast, and
/// nothing in the member, nor a method it calls in between, assigns the value.
fn narrowed(ancestors: &[&SyntaxNode], cast: &SyntaxNode) -> bool {
    let [_, ty, _, value] = cast.children.as_slice() else {
        return false;
    };
    let raw = |written: &str| simple_name(written.split('<').next().unwrap_or_default()).to_owned();
    let target = raw(&text(ty));
    let subject = text(value);
    let assigned = member_start(ancestors).is_some_and(|at| {
        written_targets(ancestors[at]).iter().any(|(written, _)| text(written) == subject)
    });
    let named = match value.children.as_slice() {
        [primary] => primary.kind == "primary" && kid(primary, "identifier").is_some(),
        [owner, _, member] => text(owner) == "this" && member.kind == "identifier",
        _ => false,
    };
    named
        && !assigned
        && dominated(ancestors, cast, &|condition, truth| {
            truth
                && matches!(condition.children.as_slice(), [tested, word, checked, ..]
                    if text(word) == "instanceof" && text(tested) == subject && raw(&text(checked)) == target)
                && !replaced_by_call(ancestors, cast, &subject, condition.span.end_offset())
        })
}

/// A cast between two listed types.
pub fn cast_types(from: BTreeSet<String>, to: BTreeSet<String>) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|visit| {
                let parts = &visit.node.children;
                parts.len() == CAST_PARTS
                    && parts[1].kind == "typeType"
                    && to.contains(simple_name(
                        text(&parts[1]).split('<').next().unwrap_or_default(),
                    ))
                    && types
                        .type_of(&parts[3].span)
                        .is_some_and(|ty| ty.array_depth == 0 && from.contains(&ty.name))
            })
            // Asked of the listed casts alone: it reads the member around the node.
            .filter(|visit| !narrowed(&visit.ancestors, visit.node))
            .map(|visit| visit.node.span)
            .collect()
    })
}

// ---- use-correct-exception-logging ----

/// What `use-correct-exception-logging` reads.
#[must_use]
pub fn logging_need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call])
}

/// A `Log` call that is handed only the caught exception.
pub fn use_correct_exception_logging() -> TypedFind {
    Box::new(|root, types| {
        let mut spans = Vec::new();
        for clause in visits(root, &|k| k == "catchClause") {
            let Some(caught) = kids(clause.node, "identifier").last().map(|id| text(id)) else {
                continue;
            };
            for call in visits(clause.node, &|k| k == "expression") {
                let arguments = call_arguments(call.node);
                let logs = arguments.len() == 1
                    && text(arguments[0]) == caught
                    && types.call_target(&call.node.span).is_some_and(|target| {
                        target
                            .declaring_type
                            .as_ref()
                            .is_some_and(|t| t.name == "org.apache.commons.logging.Log")
                            && target.parameters.len() == 1
                            && target.parameters[0].name == "java.lang.Object"
                    });
                if logs {
                    spans.push(call.node.span);
                }
            }
        }
        spans
    })
}
