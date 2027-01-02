//! `run` of a `Thread` subclass and updates of volatile fields.
use crate::domain::checks::node_readers::extended;
use crate::domain::checks::shadowing::{declared_types, redefines};
use crate::domain::checks::jnodes::holder_modifiers;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_descendant, text, visits};
use ward_analysis_engine::domain::regex::Builtin;

const EXPRESSION: &str = "expression";

const CLASS: &str = "classDeclaration";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

const NAME_SKIPPED: [&str; 5] = [
    "typeTypeOrVoid",
    "typeType",
    "typeParameters",
    "formalParameters",
    "annotation",
];

fn is_run_without_parameters(method: &SyntaxNode) -> bool {
    let skip: BTreeSet<String> = NAME_SKIPPED.iter().map(|s| (*s).to_owned()).collect();
    let name = first_descendant(method, "identifier", &skip);
    all_descendants(method)
        .iter()
        .all(|n| n.kind != "formalParameter")
        && name.is_some_and(|n| text(n) == "run")
}

/// A `run` method declared in a subclass of `Thread`.
pub fn overriding_thread_run() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == members::METHOD)
            .into_iter()
            .filter(|v| {
                is_run_without_parameters(v.node)
                    && v.ancestors
                        .iter()
                        .rfind(|n| n.kind == CLASS)
                        .and_then(|owner| extended(owner))
                        .is_some_and(|name| matches!(name.as_str(), "Thread" | "java.lang.Thread"))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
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

fn volatile_names(root: &SyntaxNode) -> BTreeSet<String> {
    visits(root, &|k| k == "classBody")
        .into_iter()
        .flat_map(|v| {
            v.node
                .children
                .iter()
                .filter(|m| m.kind == members::MEMBER)
                .collect::<Vec<_>>()
        })
        .filter(|m| {
            m.children
                .iter()
                .any(|c| c.kind == "modifier" && text(c) == "volatile")
        })
        .flat_map(all_descendants)
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect()
}

/// An increment, decrement or compound assignment of a volatile field.
pub fn volatile_increment() -> FindBoxed {
    Box::new(|root, _| {
        let names = volatile_names(root);
        if names.is_empty() {
            return Vec::new();
        }
        let alternatives = names
            .iter()
            .map(|n| escaped(n))
            .collect::<Vec<_>>()
            .join("|");
        let update = pattern(&format!(
            "^(?:(?:this\\.)?(?:{alternatives})(?:\\+\\+|--|[-+*/]=)|(?:\\+\\+|--)(?:this\\.)?(?:{alternatives}))$"
        ));
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .filter(|v| update.is_whole_match(&text(v.node)) && !under_lock(&v.ancestors))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

/// Whether an enclosing block calls `lock()` on something before the statement and releases it
/// after. A read lock is shared, so it guards no update.
fn between_lock_calls(ancestors: &[&SyntaxNode]) -> bool {
    ancestors.windows(2).any(|pair| {
        let [block, statement] = pair else { return false };
        if block.kind != "block" {
            return false;
        }
        let siblings: Vec<String> = block.children.iter().map(written_unqualified).collect();
        let Some(at) = block.children.iter().position(|child| std::ptr::eq(child, *statement)) else {
            return false;
        };
        siblings[..at].iter().enumerate().any(|(taken, earlier)| {
            let Some(key) = earlier.strip_suffix(".lock();").or_else(|| earlier.strip_suffix(".lockInterruptibly();")) else {
                return false;
            };
            let release = format!("{key}.unlock();");
            guards(ancestors, key)
                && !released_on_the_way(ancestors, block, &release)
                && !siblings[taken..at].contains(&release)
                && siblings[at..].iter().any(|later| *later == release || releases_in_finally(later, &release))
        })
    })
}

/// Whether the lock taken as `key` excludes other threads: no read lock, which is shared, and no
/// lock that the method itself creates.
fn guards(ancestors: &[&SyntaxNode], key: &str) -> bool {
    let shared = |written: &str| written.to_ascii_lowercase().contains("read");
    let method = ancestors.iter().rev().find(|a| a.kind == "methodDeclaration");
    let local = method.is_some_and(|method| {
        all_descendants(method)
            .iter()
            .any(|n| n.kind == "localVariableDeclaration" && all_descendants(n).iter().any(|id| id.kind == "variableDeclaratorId" && text(id) == key))
    });
    let stored = ancestors.first().is_some_and(|root| {
        all_descendants(root)
            .iter()
            .any(|n| n.kind == "variableDeclarator" && n.children.first().is_some_and(|id| text(id) == key) && n.children.last().is_some_and(|value| shared(&text(value))))
    });
    !shared(key) && !local && !stored && ancestors.first().is_some_and(|root| is_lock(root, key))
}

/// Whether `key` is a lock of `java.util.concurrent.locks`: the write lock of a pair, or a variable
/// declared as a lock.
fn is_lock(root: &SyntaxNode, key: &str) -> bool {
    let types = declared_types(root, key);
    key.ends_with(".writeLock()")
        || !types.is_empty()
        && types
            .iter()
            .all(|ty| matches!(ty.as_str(), "Lock" | "ReentrantLock" | "WriteLock") && !redefines(root, ty, &["java.util.concurrent.locks", "java.util.concurrent.locks.ReentrantReadWriteLock"]))
}

/// Whether a statement before the code, in a block below `block`, releases the lock again.
fn released_on_the_way(ancestors: &[&SyntaxNode], block: &SyntaxNode, release: &str) -> bool {
    ancestors
        .windows(2)
        .skip_while(|pair| !std::ptr::eq(pair[0], block))
        .skip(1)
        .filter(|pair| pair[0].kind == "block")
        .any(|pair| {
            pair[0]
                .children
                .iter()
                .take_while(|child| !std::ptr::eq(*child, pair[1]))
                .any(|child| written_unqualified(child) == release)
        })
}

fn written_unqualified(node: &SyntaxNode) -> String {
    let written = text(node);
    written.strip_prefix("this.").map(str::to_owned).unwrap_or(written)
}

fn releases_in_finally(written: &str, release: &str) -> bool {
    written.starts_with("try") && written.rfind("finally").is_some_and(|at| written[at..].contains(release))
}

/// Whether the code runs in a `synchronized` method or block, which makes the update atomic.
fn under_lock(ancestors: &[&SyntaxNode]) -> bool {
    let in_block = ancestors.iter().any(|a| {
        a.kind == "statement" && a.children.first().is_some_and(|c| c.kind == "'synchronized'")
    });
    in_block
        || between_lock_calls(ancestors)
        || ancestors
            .iter()
            .rposition(|a| a.kind == "methodDeclaration")
            .and_then(|at| ancestors[..at].iter().rev().find(|a| a.kind == "classBodyDeclaration"))
            .is_some_and(|member| holder_modifiers(member).iter().any(|m| m == "synchronized"))
}
